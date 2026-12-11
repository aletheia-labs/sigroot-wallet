use std::{fmt, io};

use sigroot_btc::SignError;

use crate::args::UsageError;
use crate::fields::FieldError;
use crate::{EXIT_CANCELLED, EXIT_FAILURE, EXIT_POLICY, EXIT_USAGE};

/// Reason a command failed.
///
/// Files are named by their option and never by path, and no variant holds file contents or
/// argument values: a secret supplied in the wrong place must not be repeated.
#[derive(Debug)]
pub(crate) enum Error {
	Usage(UsageError),
	File {
		option: &'static str,
		source: io::Error,
	},
	TooLong {
		option: &'static str,
	},
	NotText {
		option: &'static str,
	},
	Permissions {
		option: &'static str,
	},
	Field {
		option: &'static str,
		source: FieldError,
	},
	Mnemonic(sigroot_eth::Error),
	Crypto(sigroot_eth::Error),
	Input(io::Error),
	Output(io::Error),
	Prompt(io::Error),
	/// Bitcoin amounts that do not add up.
	Amounts,
	EthPolicy(sigroot_eth::Violation),
	BtcPolicy(sigroot_btc::Violation),
	OpenPolicy,
	Cancelled,
	Wallet(sigroot_keystore::Error),
	/// Files in the wallet directory that are not valid wallets; each was reported before.
	WalletFiles,
	/// No default wallet directory.
	NoHome,
	NotDeleted,
}

impl Error {
	pub(crate) fn exit_code(&self) -> u8 {
		match self {
			Self::Usage(_) => EXIT_USAGE,
			Self::EthPolicy(_) | Self::BtcPolicy(_) | Self::OpenPolicy => EXIT_POLICY,
			Self::Cancelled | Self::NotDeleted => EXIT_CANCELLED,
			_ => EXIT_FAILURE,
		}
	}
}

impl fmt::Display for Error {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::Usage(error) => error.fmt(f),
			Self::File { option, source } => write!(f, "{option} file: {source}"),
			Self::TooLong { option } => write!(f, "{option} file: too long"),
			Self::NotText { option } => write!(f, "{option} file: not UTF-8 text"),
			Self::Permissions { option } => {
				write!(f, "{option} file: accessible to group or others; run chmod 600 on it")
			},
			Self::Field { option, source } => write!(f, "{option} file: {source}"),
			Self::Mnemonic(sigroot_eth::Error::InvalidLength | sigroot_eth::Error::Unsupported) => {
				f.write_str("mnemonic: must have 12 or 24 words")
			},
			Self::Mnemonic(sigroot_eth::Error::InvalidEncoding) => {
				f.write_str("mnemonic: a word is not in the English BIP-39 list")
			},
			Self::Mnemonic(error) => write!(f, "mnemonic: {error}"),
			Self::Crypto(error) => error.fmt(f),
			Self::Input(error) => write!(f, "cannot read standard input: {error}"),
			Self::Output(error) => write!(f, "cannot write to standard output: {error}"),
			Self::Prompt(error) => write!(f, "cannot write to standard error: {error}"),
			Self::Amounts => f.write_str(
				"--tx file: the outputs exceed the inputs, or a sum exceeds 21 million BTC",
			),
			Self::EthPolicy(violation) => write!(f, "refused by policy: {violation}"),
			Self::BtcPolicy(violation) => write!(f, "refused by policy: {violation}"),
			Self::OpenPolicy => {
				f.write_str("refused by policy: --no-confirm requires a list of recipients")
			},
			Self::Cancelled => f.write_str("cancelled, nothing was signed"),
			Self::Wallet(error) => write!(f, "wallet: {error}"),
			Self::WalletFiles => f.write_str("the wallet directory has files that are not usable"),
			Self::NoHome => f.write_str("HOME is not set; use --wallet-dir"),
			Self::NotDeleted => f.write_str("cancelled, nothing was deleted"),
		}
	}
}

impl From<UsageError> for Error {
	fn from(error: UsageError) -> Self {
		Self::Usage(error)
	}
}

impl From<sigroot_keystore::Error> for Error {
	fn from(error: sigroot_keystore::Error) -> Self {
		Self::Wallet(error)
	}
}

impl From<SignError> for Error {
	fn from(error: SignError) -> Self {
		match error {
			SignError::Policy(violation) => Self::BtcPolicy(violation),
			SignError::Failed(error) => Self::Crypto(error),
			_ => Self::Crypto(sigroot_btc::Error::Unsupported),
		}
	}
}
