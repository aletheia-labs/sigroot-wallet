use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;

use sigroot_btc::hd::{Bip84Account, Bip86Account};

use crate::input::decimal;

pub(crate) const OUT: &str = "--out";
pub(crate) const MNEMONIC_FILE: &str = "--mnemonic-file";
pub(crate) const TX: &str = "--tx";
pub(crate) const POLICY: &str = "--policy";
const INDEX: &str = "--index";
const PROFILE: &str = "--profile";
const CHANGE: &str = "--change";
const NO_CONFIRM: &str = "--no-confirm";

/// Options without a value.
const FLAGS: [&str; 2] = [CHANGE, NO_CONFIRM];

/// Largest non-hardened BIP-32 index.
pub(crate) const MAX_INDEX: u32 = 0x7fff_ffff;

/// What the user asked the program to do.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Command {
	Help,
	Version,
	New { out: PathBuf },
	EthAddress { account: Account },
	EthSign(EthSignOptions),
	BtcAddress(BtcAddressOptions),
	BtcSign(BtcSignOptions),
}

/// Where an Ethereum key comes from.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Account {
	pub(crate) mnemonic_file: PathBuf,
	pub(crate) index: u32,
}

/// Options of `eth sign`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct EthSignOptions {
	pub(crate) account: Account,
	pub(crate) tx: PathBuf,
	pub(crate) policy: PathBuf,
	pub(crate) confirm: bool,
}

/// Bitcoin wallet profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Profile {
	Bip84,
	Bip86,
}

impl Profile {
	const ALL: [Self; 2] = [Self::Bip84, Self::Bip86];

	pub(crate) fn name(self) -> &'static str {
		match self {
			Self::Bip84 => Bip84Account::PROFILE,
			Self::Bip86 => Bip86Account::PROFILE,
		}
	}
}

/// Options of `btc address`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct BtcAddressOptions {
	pub(crate) mnemonic_file: PathBuf,
	pub(crate) profile: Profile,
	pub(crate) change: bool,
	pub(crate) index: u32,
}

/// Options of `btc sign`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct BtcSignOptions {
	pub(crate) mnemonic_file: PathBuf,
	pub(crate) profile: Profile,
	pub(crate) tx: PathBuf,
	pub(crate) policy: PathBuf,
	pub(crate) confirm: bool,
}

/// Reason the arguments are not valid. Never holds an argument's value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UsageError {
	/// Unknown or surplus argument at a position counted from 1.
	Unexpected(usize),
	/// No command after the name of a chain.
	MissingCommand(&'static str),
	MissingOption(&'static str),
	MissingValue(&'static str),
	Repeated(&'static str),
	InvalidIndex,
	InvalidProfile,
}

impl fmt::Display for UsageError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::Unexpected(position) => write!(f, "unexpected argument at position {position}"),
			Self::MissingCommand(chain) => write!(f, "missing command after {chain}"),
			Self::MissingOption(option) => write!(f, "missing option {option}"),
			Self::MissingValue(option) => write!(f, "missing value of {option}"),
			Self::Repeated(option) => write!(f, "repeated option {option}"),
			Self::InvalidIndex => {
				write!(f, "{INDEX} must be a decimal number from 0 to {MAX_INDEX}")
			},
			Self::InvalidProfile => {
				let [first, second] = Profile::ALL.map(Profile::name);
				write!(f, "{PROFILE} must be {first} or {second}")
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
		Some("new") => {
			let mut options = Options::parse(args, &[OUT])?;
			return Ok(Command::New { out: options.path(OUT)? });
		},
		Some("eth") => return parse_eth(args),
		Some("btc") => return parse_btc(args),
		_ => return Err(UsageError::Unexpected(position)),
	};
	match args.next() {
		Some((_, position)) => Err(UsageError::Unexpected(position)),
		None => Ok(command),
	}
}

fn parse_eth(mut args: impl Iterator<Item = (OsString, usize)>) -> Result<Command, UsageError> {
	let (command, position) = args.next().ok_or(UsageError::MissingCommand("eth"))?;
	match command.to_str() {
		Some("address") => {
			let mut options = Options::parse(args, &[MNEMONIC_FILE, INDEX])?;
			Ok(Command::EthAddress { account: options.account()? })
		},
		Some("sign") => {
			let allowed = [MNEMONIC_FILE, TX, POLICY, INDEX, NO_CONFIRM];
			let mut options = Options::parse(args, &allowed)?;
			Ok(Command::EthSign(EthSignOptions {
				account: options.account()?,
				tx: options.path(TX)?,
				policy: options.path(POLICY)?,
				confirm: options.take(NO_CONFIRM).is_none(),
			}))
		},
		_ => Err(UsageError::Unexpected(position)),
	}
}

fn parse_btc(mut args: impl Iterator<Item = (OsString, usize)>) -> Result<Command, UsageError> {
	let (command, position) = args.next().ok_or(UsageError::MissingCommand("btc"))?;
	match command.to_str() {
		Some("address") => {
			let mut options = Options::parse(args, &[MNEMONIC_FILE, PROFILE, CHANGE, INDEX])?;
			Ok(Command::BtcAddress(BtcAddressOptions {
				mnemonic_file: options.path(MNEMONIC_FILE)?,
				profile: options.profile()?,
				change: options.take(CHANGE).is_some(),
				index: options.index()?,
			}))
		},
		Some("sign") => {
			let allowed = [MNEMONIC_FILE, PROFILE, TX, POLICY, NO_CONFIRM];
			let mut options = Options::parse(args, &allowed)?;
			Ok(Command::BtcSign(BtcSignOptions {
				mnemonic_file: options.path(MNEMONIC_FILE)?,
				profile: options.profile()?,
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
			let value = if FLAGS.contains(&option) {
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
		Ok(Account { mnemonic_file: self.path(MNEMONIC_FILE)?, index: self.index()? })
	}

	fn index(&mut self) -> Result<u32, UsageError> {
		match self.take(INDEX) {
			None => Ok(0),
			Some(value) => value
				.to_str()
				.and_then(decimal)
				.filter(|index| *index <= MAX_INDEX)
				.ok_or(UsageError::InvalidIndex),
		}
	}

	fn profile(&mut self) -> Result<Profile, UsageError> {
		let value = self.take(PROFILE).ok_or(UsageError::MissingOption(PROFILE))?;
		let mut profiles = Profile::ALL.into_iter();
		profiles.find(|profile| value == profile.name()).ok_or(UsageError::InvalidProfile)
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
		assert_eq!(parse_str("new --out f"), Ok(Command::New { out: "f".into() }));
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
				Ok(Command::EthSign(EthSignOptions {
					account: account(0),
					tx: "t".into(),
					policy: "p".into(),
					confirm,
				}))
			);
		}
	}

	#[test]
	fn parses_btc_commands() {
		for (name, profile) in [("btc-bip84-v1", Profile::Bip84), ("btc-bip86-v1", Profile::Bip86)]
		{
			let options = |change, index| {
				let mnemonic_file = "m".into();
				Ok(Command::BtcAddress(BtcAddressOptions { mnemonic_file, profile, change, index }))
			};
			let address = format!("btc address --profile {name} --mnemonic-file m");
			assert_eq!(parse_str(&address), options(false, 0));
			assert_eq!(parse_str(&format!("{address} --change --index 7")), options(true, 7));
			for (flag, confirm) in [("", true), ("--no-confirm", false)] {
				let sign = format!("btc sign {flag} --tx t --policy p --mnemonic-file m");
				assert_eq!(
					parse_str(&format!("{sign} --profile {name}")),
					Ok(Command::BtcSign(BtcSignOptions {
						mnemonic_file: "m".into(),
						profile,
						tx: "t".into(),
						policy: "p".into(),
						confirm,
					}))
				);
			}
		}
	}

	#[test]
	fn rejects_invalid_arguments() {
		for (args, error) in [
			("-v", UsageError::Unexpected(1)),
			("x --help", UsageError::Unexpected(1)),
			("--help=x", UsageError::Unexpected(1)),
			("--help --version", UsageError::Unexpected(2)),
			("eth", UsageError::MissingCommand("eth")),
			("eth x", UsageError::Unexpected(2)),
			("eth new --out f", UsageError::Unexpected(2)),
			("new", UsageError::MissingOption(OUT)),
			("new --out", UsageError::MissingValue(OUT)),
			("new --out --index", UsageError::MissingValue(OUT)),
			("new --out=f", UsageError::Unexpected(2)),
			("new --out f g", UsageError::Unexpected(4)),
			("new --out f --out g", UsageError::Repeated(OUT)),
			("new --out f --index 0", UsageError::Unexpected(4)),
			("btc", UsageError::MissingCommand("btc")),
			("btc x", UsageError::Unexpected(2)),
			("btc address --mnemonic-file m", UsageError::MissingOption(PROFILE)),
			("btc address --mnemonic-file m --profile bip84", UsageError::InvalidProfile),
			("btc address --mnemonic-file m --profile BTC-BIP84-V1", UsageError::InvalidProfile),
			("btc address --change --change", UsageError::Repeated(CHANGE)),
			("btc sign --index 0", UsageError::Unexpected(3)),
			("btc sign --change", UsageError::Unexpected(3)),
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
