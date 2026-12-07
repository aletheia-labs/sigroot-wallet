use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

use crate::input::decimal;

pub(crate) const OUT: &str = "--out";
pub(crate) const MNEMONIC_FILE: &str = "--mnemonic-file";
pub(crate) const TX: &str = "--tx";
pub(crate) const POLICY: &str = "--policy";
const INDEX: &str = "--index";
const NO_CONFIRM: &str = "--no-confirm";

/// Largest non-hardened BIP-32 index.
const MAX_INDEX: u32 = 0x7fff_ffff;

/// What the user asked the program to do.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Command {
	Help,
	Version,
	EthNew { out: PathBuf },
	EthAddress { account: Account },
	EthSign(SignOptions),
}

/// Where the key comes from.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Account {
	pub(crate) mnemonic_file: PathBuf,
	pub(crate) index: u32,
}

/// Options of `eth sign`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct SignOptions {
	pub(crate) account: Account,
	pub(crate) tx: PathBuf,
	pub(crate) policy: PathBuf,
	pub(crate) confirm: bool,
}

/// Reason the arguments are not valid. Never holds an argument's value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UsageError {
	/// Unknown or surplus argument at a position counted from 1.
	Unexpected(usize),
	MissingCommand,
	MissingOption(&'static str),
	MissingValue(&'static str),
	Repeated(&'static str),
	InvalidIndex,
}

impl fmt::Display for UsageError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::Unexpected(position) => write!(f, "unexpected argument at position {position}"),
			Self::MissingCommand => f.write_str("missing command after eth"),
			Self::MissingOption(option) => write!(f, "missing option {option}"),
			Self::MissingValue(option) => write!(f, "missing value of {option}"),
			Self::Repeated(option) => write!(f, "repeated option {option}"),
			Self::InvalidIndex => {
				write!(f, "{INDEX} must be a decimal number from 0 to {MAX_INDEX}")
			},
		}
	}
}

/// Parses the arguments that follow the program name. No arguments mean [`Command::Help`].
pub(crate) fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Command, UsageError> {
	let mut args = args.into_iter().zip(1..);
	let Some((first, position)) = args.next() else {
		return Ok(Command::Help);
	};
	let command = match first.to_str() {
		Some("-h" | "--help") => Command::Help,
		Some("-V" | "--version") => Command::Version,
		Some("eth") => return parse_eth(args),
		_ => return Err(UsageError::Unexpected(position)),
	};
	match args.next() {
		Some((_, position)) => Err(UsageError::Unexpected(position)),
		None => Ok(command),
	}
}

fn parse_eth(mut args: impl Iterator<Item = (OsString, usize)>) -> Result<Command, UsageError> {
	let (command, position) = args.next().ok_or(UsageError::MissingCommand)?;
	match command.to_str() {
		Some("new") => {
			let mut options = Options::parse(args, &[OUT])?;
			Ok(Command::EthNew { out: options.path(OUT)? })
		},
		Some("address") => {
			let mut options = Options::parse(args, &[MNEMONIC_FILE, INDEX])?;
			Ok(Command::EthAddress { account: options.account()? })
		},
		Some("sign") => {
			let allowed = [MNEMONIC_FILE, TX, POLICY, INDEX, NO_CONFIRM];
			let mut options = Options::parse(args, &allowed)?;
			Ok(Command::EthSign(SignOptions {
				account: options.account()?,
				tx: options.path(TX)?,
				policy: options.path(POLICY)?,
				confirm: options.take(NO_CONFIRM).is_none(),
			}))
		},
		_ => Err(UsageError::Unexpected(position)),
	}
}

/// Options found on the command line, each at most once.
struct Options(Vec<(&'static str, OsString)>);

impl Options {
	fn parse(
		mut args: impl Iterator<Item = (OsString, usize)>,
		allowed: &[&'static str],
	) -> Result<Self, UsageError> {
		let mut found: Vec<(&'static str, OsString)> = Vec::new();
		while let Some((arg, position)) = args.next() {
			let option = allowed
				.iter()
				.copied()
				.find(|option| arg == *option)
				.ok_or(UsageError::Unexpected(position))?;
			if found.iter().any(|(name, _)| *name == option) {
				return Err(UsageError::Repeated(option));
			}
			let value = if option == NO_CONFIRM {
				OsString::new()
			} else {
				// A value that looks like an option means that the real value was left out.
				args.next()
					.map(|(value, _)| value)
					.filter(|value| !value.as_encoded_bytes().starts_with(b"--"))
					.ok_or(UsageError::MissingValue(option))?
			};
			found.push((option, value));
		}
		Ok(Self(found))
	}

	fn take(&mut self, option: &str) -> Option<OsString> {
		let position = self.0.iter().position(|(name, _)| *name == option)?;
		Some(self.0.swap_remove(position).1)
	}

	fn path(&mut self, option: &'static str) -> Result<PathBuf, UsageError> {
		self.take(option).map(PathBuf::from).ok_or(UsageError::MissingOption(option))
	}

	fn account(&mut self) -> Result<Account, UsageError> {
		let mnemonic_file = self.path(MNEMONIC_FILE)?;
		let index = match self.take(INDEX) {
			None => 0,
			Some(value) => value
				.to_str()
				.and_then(decimal)
				.filter(|index| *index <= MAX_INDEX)
				.ok_or(UsageError::InvalidIndex)?,
		};
		Ok(Account { mnemonic_file, index })
	}
}

#[cfg(test)]
mod tests {
	use std::os::unix::ffi::OsStringExt;

	use super::*;

	fn parse_str(args: &str) -> Result<Command, UsageError> {
		parse(args.split_whitespace().map(OsString::from))
	}

	fn account(index: u32) -> Account {
		Account { mnemonic_file: "m".into(), index }
	}

	#[test]
	fn parses_commands() {
		for args in ["", "-h", "--help"] {
			assert_eq!(parse_str(args), Ok(Command::Help));
		}
		for args in ["-V", "--version"] {
			assert_eq!(parse_str(args), Ok(Command::Version));
		}
		assert_eq!(parse_str("eth new --out f"), Ok(Command::EthNew { out: "f".into() }));
		assert_eq!(
			parse_str("eth address --mnemonic-file m"),
			Ok(Command::EthAddress { account: account(0) })
		);
		assert_eq!(
			parse_str("eth address --index 2147483647 --mnemonic-file m"),
			Ok(Command::EthAddress { account: account(MAX_INDEX) })
		);
		for (flag, confirm) in [("", true), ("--no-confirm", false)] {
			assert_eq!(
				parse_str(&format!("eth sign {flag} --tx t --policy p --mnemonic-file m")),
				Ok(Command::EthSign(SignOptions {
					account: account(0),
					tx: "t".into(),
					policy: "p".into(),
					confirm,
				}))
			);
		}
	}

	#[test]
	fn rejects_invalid_arguments() {
		for (args, error) in [
			("-v", UsageError::Unexpected(1)),
			("x --help", UsageError::Unexpected(1)),
			("--help=x", UsageError::Unexpected(1)),
			("--help --version", UsageError::Unexpected(2)),
			("eth", UsageError::MissingCommand),
			("eth x", UsageError::Unexpected(2)),
			("eth new", UsageError::MissingOption(OUT)),
			("eth new --out", UsageError::MissingValue(OUT)),
			("eth new --out --index", UsageError::MissingValue(OUT)),
			("eth new --out=f", UsageError::Unexpected(3)),
			("eth new --out f g", UsageError::Unexpected(5)),
			("eth new --out f --out g", UsageError::Repeated(OUT)),
			("eth new --out f --index 0", UsageError::Unexpected(5)),
			("eth address --index 0", UsageError::MissingOption(MNEMONIC_FILE)),
			("eth address --mnemonic-file m --no-confirm", UsageError::Unexpected(5)),
			("eth sign --mnemonic-file m --policy p", UsageError::MissingOption(TX)),
			("eth sign --mnemonic-file m --tx t", UsageError::MissingOption(POLICY)),
		] {
			assert_eq!(parse_str(args), Err(error), "{args}");
		}
		for index in ["-1", "+1", "0x1", "x", "2147483648", "4294967296"] {
			let args = format!("eth address --mnemonic-file m --index {index}");
			assert_eq!(parse_str(&args), Err(UsageError::InvalidIndex), "{index}");
		}
	}

	#[test]
	fn rejects_non_utf8_argument() {
		let arg = OsString::from_vec(vec![b'-', b'h', 0xff]);
		assert_eq!(parse([arg]), Err(UsageError::Unexpected(1)));
	}
}
