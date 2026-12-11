use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use sigroot_core::Entropy;
use sigroot_hd::Mnemonic;

use crate::format::{FILE_LEN, Sealed};
use crate::{Error, Name, open, seal};

const WALLET: &str = "wallet";
const TEMPORARY: &str = "tmp";

/// Directory of wallet files that only its owner can access.
///
/// The wallet `name` is the file `name.wallet`. While it is being written, it is `name.tmp`.
#[derive(Debug)]
pub struct Registry(PathBuf);

/// Contents of a wallet directory, in alphabetical order.
#[derive(Debug)]
pub struct Listing {
	/// Wallets whose files are valid as far as can be checked without the password.
	pub names: Vec<Name>,
	/// File names of everything else, and what is wrong with each.
	pub problems: Vec<(OsString, Error)>,
}

impl Registry {
	/// Uses an existing directory.
	///
	/// # Errors
	///
	/// Returns [`Error::NoDirectory`] if it does not exist, [`Error::NotDirectory`],
	/// [`Error::DirectoryPermissions`] if group or others can access it, and [`Error::Io`].
	pub fn open(path: impl Into<PathBuf>) -> Result<Self, Error> {
		let path = path.into();
		let metadata = fs::metadata(&path).map_err(|error| match error.kind() {
			ErrorKind::NotFound => Error::NoDirectory,
			_ => Error::Io(error),
		})?;
		if !metadata.is_dir() {
			return Err(Error::NotDirectory);
		}
		if is_shared(&metadata) {
			return Err(Error::DirectoryPermissions);
		}
		Ok(Self(path))
	}

	/// Uses a directory, after creating it and its parents if they do not exist.
	///
	/// # Errors
	///
	/// Returns the errors of [`Registry::open`], and [`Error::Io`] if a directory cannot be
	/// created.
	pub fn open_or_create(path: impl Into<PathBuf>) -> Result<Self, Error> {
		let path = path.into();
		create_dir(&path)?;
		Self::open(path)
	}

	/// Encrypts a mnemonic and saves it as a new wallet.
	///
	/// On success, the wallet and its name are on the disk and not only in a cache.
	///
	/// # Errors
	///
	/// Returns the errors of [`seal`], [`Error::Exists`] if the name is taken,
	/// [`Error::Leftover`] if an earlier write was interrupted, and [`Error::Io`]. In all these
	/// cases nothing is saved. After [`Error::Unconfirmed`] the wallet is saved.
	pub fn create(
		&self,
		name: &Name,
		password: &[u8],
		mnemonic: &Mnemonic,
		entropy: &mut impl Entropy,
	) -> Result<(), Error> {
		self.save(name, &seal(name, password, mnemonic, entropy)?)
	}

	/// Reads and decrypts a wallet.
	///
	/// # Errors
	///
	/// Returns the errors of [`open`], [`Error::NotFound`], [`Error::NotFile`],
	/// [`Error::FilePermissions`] if group or others can access the file, and [`Error::Io`].
	pub fn load(&self, name: &Name, password: &[u8]) -> Result<Mnemonic, Error> {
		open(name, password, &read(&self.path(name, WALLET))?)
	}

	/// Checks every file in the directory, without passwords.
	///
	/// # Errors
	///
	/// Returns [`Error::Io`] if the directory cannot be read. Problems with single files are part
	/// of the result.
	pub fn list(&self) -> Result<Listing, Error> {
		let mut listing = Listing { names: Vec::new(), problems: Vec::new() };
		for entry in fs::read_dir(&self.0)? {
			let entry = entry?;
			let file_name = entry.file_name();
			match check(&entry.path(), &file_name) {
				Ok(name) => listing.names.push(name),
				Err(error) => listing.problems.push((file_name, error)),
			}
		}
		listing.names.sort();
		listing.problems.sort_by(|(a, _), (b, _)| a.cmp(b));
		Ok(listing)
	}

	/// Checks that a wallet with this name exists, whether or not it is valid.
	///
	/// # Errors
	///
	/// Returns [`Error::NotFound`] or [`Error::Io`].
	pub fn find(&self, name: &Name) -> Result<(), Error> {
		fs::symlink_metadata(self.path(name, WALLET)).map(|_| ()).map_err(not_found)
	}

	/// Removes the file of a wallet, whether or not it is valid. This does not erase the data
	/// from the disk.
	///
	/// # Errors
	///
	/// Returns [`Error::NotFound`] or [`Error::Io`].
	pub fn delete(&self, name: &Name) -> Result<(), Error> {
		fs::remove_file(self.path(name, WALLET)).map_err(not_found)
	}

	fn path(&self, name: &Name, extension: &str) -> PathBuf {
		self.0.join(format!("{name}.{extension}"))
	}

	/// Writes a temporary file and links it under its final name, which never holds a part of a
	/// wallet. Unlike renaming, linking does not replace an existing file.
	fn save(&self, name: &Name, content: &[u8]) -> Result<(), Error> {
		let mut temporary = Temporary::create(self.path(name, TEMPORARY))?;
		temporary.file.write_all(content)?;
		temporary.file.sync_all()?;
		fs::hard_link(&temporary.path, self.path(name, WALLET)).map_err(|error| {
			if error.kind() == ErrorKind::AlreadyExists { Error::Exists } else { Error::Io(error) }
		})?;
		// The wallet stays even if this fails, because it can be the only copy of the mnemonic.
		sync_dir(&self.0).map_err(Error::Unconfirmed)
	}
}

/// New file that is removed on drop.
struct Temporary {
	path: PathBuf,
	file: File,
}

impl Temporary {
	fn create(path: PathBuf) -> Result<Self, Error> {
		match OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path) {
			Ok(file) => Ok(Self { path, file }),
			Err(error) if error.kind() == ErrorKind::AlreadyExists => Err(Error::Leftover),
			Err(error) => Err(Error::Io(error)),
		}
	}
}

impl Drop for Temporary {
	fn drop(&mut self) {
		// If this fails, the file blocks nothing but its own name, and `Registry::list` reports it.
		let _ = fs::remove_file(&self.path);
	}
}

/// Checks one file of the directory and returns the name of its wallet.
fn check(path: &Path, file_name: &OsStr) -> Result<Name, Error> {
	let (name, extension) =
		file_name.to_str().and_then(|name| name.rsplit_once('.')).ok_or(Error::Foreign)?;
	let name = Name::parse(name).map_err(|_| Error::Foreign)?;
	match extension {
		WALLET => {},
		TEMPORARY => return Err(Error::Leftover),
		_ => return Err(Error::Foreign),
	}
	Sealed::parse(&read(path)?)?;
	Ok(name)
}

/// Reads a wallet file. A file that is too long is cut, but not to a valid length.
fn read(path: &Path) -> Result<Vec<u8>, Error> {
	// Checked before opening, because opening a named pipe would block.
	let metadata = fs::symlink_metadata(path).map_err(not_found)?;
	if !metadata.is_file() {
		return Err(Error::NotFile);
	}
	if is_shared(&metadata) {
		return Err(Error::FilePermissions);
	}
	let limit = u64::try_from(FILE_LEN).unwrap_or(u64::MAX).saturating_add(1);
	let mut content = Vec::new();
	File::open(path).map_err(not_found)?.take(limit).read_to_end(&mut content)?;
	Ok(content)
}

fn is_shared(metadata: &fs::Metadata) -> bool {
	metadata.permissions().mode() & 0o077 != 0
}

fn not_found(error: io::Error) -> Error {
	if error.kind() == ErrorKind::NotFound { Error::NotFound } else { Error::Io(error) }
}

/// Creates a directory and its missing parents. Each new name is synchronized to the disk, since
/// a wallet is lost together with the directory that holds it.
fn create_dir(path: &Path) -> io::Result<()> {
	let create = || DirBuilder::new().mode(0o700).create(path);
	let parent = match path.parent() {
		Some(parent) if parent.as_os_str().is_empty() => Path::new("."),
		Some(parent) => parent,
		// The root directory, or an empty path, which is reported when the directory is opened.
		None => return Ok(()),
	};
	let created = match create() {
		Err(error) if error.kind() == ErrorKind::NotFound => {
			create_dir(parent)?;
			create()
		},
		result => result,
	};
	match created {
		Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(()),
		Err(error) => Err(error),
		Ok(()) => sync_dir(parent),
	}
}

fn sync_dir(path: &Path) -> io::Result<()> {
	File::open(path)?.sync_all()
}
