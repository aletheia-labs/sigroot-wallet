use std::{fmt, io};

use crate::MAX_PASSWORD_LEN;

/// Reason an operation on a wallet failed. Never holds a secret, a wallet name, or a path.
#[non_exhaustive]
#[derive(Debug)]
pub enum Error {
	/// The wallet name breaks the rules of [`Name`](crate::Name).
	Name,
	/// The password is empty or longer than [`MAX_PASSWORD_LEN`] bytes.
	PasswordLength,
	/// The mnemonic does not have 12 or 24 words.
	WordCount,
	/// The memory for deriving the key could not be allocated.
	Memory,
	/// The entropy source or a cryptographic operation failed.
	Crypto(sigroot_core::Error),
	/// The data does not start with the marker of a wallet file.
	NotWallet,
	/// The format version is not supported.
	Version,
	/// The data has a wrong length.
	Length,
	/// The password is wrong, or the file was modified or renamed. These cannot be told apart.
	Decrypt,
	/// The data was decrypted, but does not hold a mnemonic in the required form.
	Content,
	/// The wallet directory does not exist.
	NoDirectory,
	/// The wallet directory is not a directory.
	NotDirectory,
	/// Group or others can access the wallet directory.
	DirectoryPermissions,
	/// The wallet is not a regular file.
	NotFile,
	/// Group or others can access the wallet file.
	FilePermissions,
	/// A wallet with this name exists.
	Exists,
	/// There is no wallet with this name.
	NotFound,
	/// The temporary file of an interrupted write exists.
	Leftover,
	/// The file does not belong in the wallet directory.
	Foreign,
	/// The wallet is saved, but may not survive a power failure.
	Unconfirmed(io::Error),
	/// A file system operation failed.
	Io(io::Error),
}

impl fmt::Display for Error {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(match self {
			Self::Name => {
				"a wallet name has 1 to 32 characters from a-z, 0-9, _ and -, and starts with a letter or a digit"
			},
			Self::PasswordLength => {
				return write!(f, "the password must have 1 to {MAX_PASSWORD_LEN} bytes");
			},
			Self::WordCount => "the mnemonic must have 12 or 24 words",
			Self::Memory => "not enough memory to derive the key",
			Self::Crypto(error) => return error.fmt(f),
			Self::NotWallet => "not a wallet file",
			Self::Version => "unsupported version of the wallet file",
			Self::Length => "wrong length of the wallet file",
			Self::Decrypt => "wrong password, or the wallet file was modified or renamed",
			Self::Content => "the wallet file does not hold a valid mnemonic",
			Self::NoDirectory => "the wallet directory does not exist",
			Self::NotDirectory => "the wallet directory is not a directory",
			Self::DirectoryPermissions => {
				"the wallet directory is accessible to group or others; run chmod 700 on it"
			},
			Self::NotFile => "not a regular file",
			Self::FilePermissions => {
				"the wallet file is accessible to group or others; run chmod 600 on it"
			},
			Self::Exists => "a wallet with this name already exists",
			Self::NotFound => "no wallet with this name",
			Self::Leftover => {
				"temporary file of an interrupted write: the wallet's name with .tmp, in the wallet directory; check it and remove it yourself"
			},
			Self::Foreign => "does not belong in the wallet directory",
			Self::Unconfirmed(error) => {
				return write!(
					f,
					"the wallet is saved, but it is not confirmed that it would survive a power failure: {error}"
				);
			},
			Self::Io(error) => return error.fmt(f),
		})
	}
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
	fn from(error: io::Error) -> Self {
		Self::Io(error)
	}
}
