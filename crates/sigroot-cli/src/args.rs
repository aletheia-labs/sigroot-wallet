use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::PathBuf;

use sigroot_btc::hd::{Bip84Account, Bip86Account};
use sigroot_keystore::Name;

use crate::input::decimal;

pub(crate) const OUT: &str = "--out";
pub(crate) const MNEMONIC_FILE: &str = "--mnemonic-file";
pub(crate) const PASSWORD_FILE: &str = "--password-file";
const WALLET: &str = "--wallet";
const WALLET_DIR: &str = "--wallet-dir";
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
	WalletCreate(UnlockOptions),
	WalletImport { wallet: UnlockOptions, mnemonic_file: PathBuf },
	WalletList { dir: Option<PathBuf> },
	WalletShow(UnlockOptions),
	WalletExport { wallet: UnlockOptions, out: PathBuf },
	WalletDelete { name: Name, dir: Option<PathBuf> },
}

/// A wallet of the registry and its password.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct UnlockOptions {
	pub(crate) name: Name,
	/// `None` means the default directory.
	pub(crate) dir: Option<PathBuf>,
	pub(crate) password_file: PathBuf,
}

/// Where a mnemonic comes from.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Source {
	File(PathBuf),
	Wallet(UnlockOptions),
}

/// Where an Ethereum key comes from.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Account {
	pub(crate) source: Source,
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
	pub(crate) const ALL: [Self; 2] = [Self::Bip84, Self::Bip86];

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
	pub(crate) source: Source,
	pub(crate) profile: Profile,
	pub(crate) change: bool,
	pub(crate) index: u32,
}

/// Options of `btc sign`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct BtcSignOptions {
	pub(crate) source: Source,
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
	/// No command after the name of a chain, or after `wallet`.
	MissingCommand(&'static str),
	MissingOption(&'static str),
	/// Neither a mnemonic file nor a wallet.
	MissingSource,
	MissingName,
	InvalidName,
	/// Options that exclude each other.
	Conflict(&'static str, &'static str),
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
			Self::MissingSource => write!(f, "missing option {MNEMONIC_FILE} or {WALLET}"),
			Self::MissingName => f.write_str("missing wallet name"),
			Self::InvalidName => sigroot_keystore::Error::Name.fmt(f),
			Self::Conflict(first, second) => {
				write!(f, "{first} cannot be combined with {second}")
			},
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
		Some("wallet") => return parse_wallet(args),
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
			let mut options = Options::parse_with_source(args, &[INDEX])?;
			Ok(Command::EthAddress { account: options.account()? })
		},
		Some("sign") => {
			let allowed = [TX, POLICY, INDEX, NO_CONFIRM];
			let mut options = Options::parse_with_source(args, &allowed)?;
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
			let mut options = Options::parse_with_source(args, &[PROFILE, CHANGE, INDEX])?;
			Ok(Command::BtcAddress(BtcAddressOptions {
				source: options.source()?,
				profile: options.profile()?,
				change: options.take(CHANGE).is_some(),
				index: options.index()?,
			}))
		},
		Some("sign") => {
			let allowed = [PROFILE, TX, POLICY, NO_CONFIRM];
			let mut options = Options::parse_with_source(args, &allowed)?;
			Ok(Command::BtcSign(BtcSignOptions {
				source: options.source()?,
				profile: options.profile()?,
				tx: options.path(TX)?,
				policy: options.path(POLICY)?,
				confirm: options.take(NO_CONFIRM).is_none(),
			}))
		},
		_ => Err(UsageError::Unexpected(position)),
	}
}

fn parse_wallet(mut args: impl Iterator<Item = (OsString, usize)>) -> Result<Command, UsageError> {
	let (command, position) = args.next().ok_or(UsageError::MissingCommand("wallet"))?;
	match command.to_str() {
		Some("create") => {
			let (name, mut options) = parse_named(args, &[PASSWORD_FILE, WALLET_DIR])?;
			Ok(Command::WalletCreate(options.unlock(name)?))
		},
		Some("import") => {
			let allowed = [PASSWORD_FILE, WALLET_DIR, MNEMONIC_FILE];
			let (name, mut options) = parse_named(args, &allowed)?;
			Ok(Command::WalletImport {
				wallet: options.unlock(name)?,
				mnemonic_file: options.path(MNEMONIC_FILE)?,
			})
		},
		Some("list") => {
			let mut options = Options::parse(args, &[WALLET_DIR])?;
			Ok(Command::WalletList { dir: options.wallet_dir() })
		},
		Some("show") => {
			let (name, mut options) = parse_named(args, &[PASSWORD_FILE, WALLET_DIR])?;
			Ok(Command::WalletShow(options.unlock(name)?))
		},
		Some("export") => {
			let (name, mut options) = parse_named(args, &[PASSWORD_FILE, WALLET_DIR, OUT])?;
			Ok(Command::WalletExport { wallet: options.unlock(name)?, out: options.path(OUT)? })
		},
		Some("delete") => {
			let (name, mut options) = parse_named(args, &[WALLET_DIR])?;
			Ok(Command::WalletDelete { name, dir: options.wallet_dir() })
		},
		_ => Err(UsageError::Unexpected(position)),
	}
}

/// Parses a wallet name followed by options.
fn parse_named(
	mut args: impl Iterator<Item = (OsString, usize)>,
	allowed: &[&'static str],
) -> Result<(Name, Options), UsageError> {
	let (name, _) = args.next().ok_or(UsageError::MissingName)?;
	Ok((parse_name(&name)?, Options::parse(args, allowed)?))
}

fn parse_name(name: &OsStr) -> Result<Name, UsageError> {
	name.to_str().and_then(|name| Name::parse(name).ok()).ok_or(UsageError::InvalidName)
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

	/// Also allows the options that say where the mnemonic comes from.
	fn parse_with_source(
		args: impl Iterator<Item = (OsString, usize)>,
		allowed: &[&'static str],
	) -> Result<Self, UsageError> {
		Self::parse(args, &[&[MNEMONIC_FILE, WALLET, PASSWORD_FILE, WALLET_DIR], allowed].concat())
	}

	/// Returns the source of the mnemonic, which must be given in exactly one way.
	fn source(&mut self) -> Result<Source, UsageError> {
		let mut of_wallet = [WALLET, PASSWORD_FILE, WALLET_DIR].into_iter();
		let of_wallet = of_wallet.find(|option| self.0.iter().any(|(name, _)| name == option));
		match (self.take(MNEMONIC_FILE), of_wallet) {
			(Some(_), Some(option)) => Err(UsageError::Conflict(MNEMONIC_FILE, option)),
			(Some(path), None) => Ok(Source::File(path.into())),
			(None, None) => Err(UsageError::MissingSource),
			(None, Some(_)) => {
				let name = self.take(WALLET).ok_or(UsageError::MissingOption(WALLET))?;
				self.unlock(parse_name(&name)?).map(Source::Wallet)
			},
		}
	}

	fn unlock(&mut self, name: Name) -> Result<UnlockOptions, UsageError> {
		let password_file = self.path(PASSWORD_FILE)?;
		Ok(UnlockOptions { name, dir: self.wallet_dir(), password_file })
	}

	fn wallet_dir(&mut self) -> Option<PathBuf> {
		self.take(WALLET_DIR).map(PathBuf::from)
	}

	fn take(&mut self, option: &str) -> Option<OsString> {
		let position = self.0.iter().position(|(name, _)| *name == option)?;
		Some(self.0.swap_remove(position).1)
	}

	fn path(&mut self, option: &'static str) -> Result<PathBuf, UsageError> {
		self.take(option).map(PathBuf::from).ok_or(UsageError::MissingOption(option))
	}

	fn account(&mut self) -> Result<Account, UsageError> {
		Ok(Account { source: self.source()?, index: self.index()? })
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
		Account { source: Source::File("m".into()), index }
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
				let source = Source::File("m".into());
				Ok(Command::BtcAddress(BtcAddressOptions { source, profile, change, index }))
			};
			let address = format!("btc address --profile {name} --mnemonic-file m");
			assert_eq!(parse_str(&address), options(false, 0));
			assert_eq!(parse_str(&format!("{address} --change --index 7")), options(true, 7));
			for (flag, confirm) in [("", true), ("--no-confirm", false)] {
				let sign = format!("btc sign {flag} --tx t --policy p --mnemonic-file m");
				assert_eq!(
					parse_str(&format!("{sign} --profile {name}")),
					Ok(Command::BtcSign(BtcSignOptions {
						source: Source::File("m".into()),
						profile,
						tx: "t".into(),
						policy: "p".into(),
						confirm,
					}))
				);
			}
		}
	}

	fn unlock(dir: Option<&str>) -> Result<UnlockOptions, UsageError> {
		let name = parse_name("w".as_ref())?;
		Ok(UnlockOptions { name, dir: dir.map(PathBuf::from), password_file: "p".into() })
	}

	#[test]
	fn parses_wallet_commands() -> Result<(), UsageError> {
		let dir = Some(PathBuf::from("d"));
		for (args, command) in [
			("wallet create w --password-file p", Command::WalletCreate(unlock(None)?)),
			(
				"wallet import w --wallet-dir d --mnemonic-file m --password-file p",
				Command::WalletImport { wallet: unlock(Some("d"))?, mnemonic_file: "m".into() },
			),
			("wallet list", Command::WalletList { dir: None }),
			("wallet list --wallet-dir d", Command::WalletList { dir: dir.clone() }),
			("wallet show w --password-file p", Command::WalletShow(unlock(None)?)),
			(
				"wallet export w --password-file p --out o",
				Command::WalletExport { wallet: unlock(None)?, out: "o".into() },
			),
			(
				"wallet delete w --wallet-dir d",
				Command::WalletDelete { name: parse_name("w".as_ref())?, dir },
			),
			(
				"eth address --wallet w --password-file p --wallet-dir d --index 1",
				Command::EthAddress {
					account: Account { source: Source::Wallet(unlock(Some("d"))?), index: 1 },
				},
			),
		] {
			assert_eq!(parse_str(args)?, command, "{args}");
		}
		Ok(())
	}

	#[test]
	fn rejects_invalid_wallet_arguments() {
		for (args, error) in [
			("wallet", UsageError::MissingCommand("wallet")),
			("wallet x", UsageError::Unexpected(2)),
			("wallet list w", UsageError::Unexpected(3)),
			("wallet create", UsageError::MissingName),
			("wallet create --password-file p", UsageError::InvalidName),
			("wallet create w", UsageError::MissingOption(PASSWORD_FILE)),
			("wallet create w --password-file p --out o", UsageError::Unexpected(6)),
			("wallet import w --password-file p", UsageError::MissingOption(MNEMONIC_FILE)),
			("wallet export w --password-file p", UsageError::MissingOption(OUT)),
			("wallet delete w --password-file p", UsageError::Unexpected(4)),
			("eth address --wallet w", UsageError::MissingOption(PASSWORD_FILE)),
			("eth address --password-file p", UsageError::MissingOption(WALLET)),
			("eth address --wallet W --password-file p", UsageError::InvalidName),
			(
				"eth address --wallet w --password-file p --mnemonic-file m",
				UsageError::Conflict(MNEMONIC_FILE, WALLET),
			),
			(
				"eth address --mnemonic-file m --wallet-dir d",
				UsageError::Conflict(MNEMONIC_FILE, WALLET_DIR),
			),
		] {
			assert_eq!(parse_str(args), Err(error), "{args}");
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
			("eth address --index 0", UsageError::MissingSource),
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
