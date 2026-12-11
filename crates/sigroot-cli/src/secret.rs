//! Reading and writing files with secrets.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

use sigroot_eth::OsEntropy;
use sigroot_eth::hd::{self, Mnemonic};
use sigroot_keystore::MAX_PASSWORD_LEN;
use zeroize::Zeroizing;

use crate::args::{MNEMONIC_FILE, OUT, PASSWORD_FILE};
use crate::error::Error;
use crate::input::{read_bytes, read_text};

/// Size of the read buffer. The longest mnemonic takes 215 bytes; the rest is for whitespace.
const MNEMONIC_BUFFER_LEN: usize = 512;
/// Room for the longest password, a line break, and the byte that always stays free.
const PASSWORD_BUFFER_LEN: usize = MAX_PASSWORD_LEN + 2;

/// Reads a mnemonic from a file that only its owner can access, or from a pipe or terminal.
pub(crate) fn read_mnemonic(path: &Path) -> Result<Mnemonic, Error> {
	let mut file = open_secret(path, MNEMONIC_FILE)?;
	let mut buf = Zeroizing::new([0; MNEMONIC_BUFFER_LEN]);
	let phrase = read_text(&mut file, buf.as_mut_slice(), MNEMONIC_FILE)?;
	Mnemonic::parse(phrase).map_err(Error::Mnemonic)
}

/// Reads a password from a file that only its owner can access, or from a pipe or terminal.
///
/// One line break at the end is not part of the password. The length is checked when the password
/// is used.
pub(crate) fn read_password(path: &Path) -> Result<Zeroizing<Vec<u8>>, Error> {
	let mut file = open_secret(path, PASSWORD_FILE)?;
	let mut password = Zeroizing::new(vec![0; PASSWORD_BUFFER_LEN]);
	let len = read_bytes(&mut file, &mut password, PASSWORD_FILE)?;
	// Dropping the vector also clears the bytes cut off here.
	password.truncate(len);
	if password.ends_with(b"\n") {
		password.pop();
	}
	Ok(password)
}

fn open_secret(path: &Path, option: &'static str) -> Result<File, Error> {
	let file_error = |source| Error::File { option, source };
	let file = File::open(path).map_err(file_error)?;
	let metadata = file.metadata().map_err(file_error)?;
	if metadata.is_file() && metadata.permissions().mode() & 0o077 != 0 {
		return Err(Error::Permissions { option });
	}
	Ok(file)
}

/// Generates a 24-word mnemonic and writes it to a new file.
pub(crate) fn create_mnemonic(path: &Path) -> Result<(), Error> {
	let mnemonic = hd::generate_mnemonic(&mut OsEntropy).map_err(Error::Crypto)?;
	write_mnemonic(path, &mnemonic)
}

/// Writes a mnemonic to a new file that only its owner can access.
pub(crate) fn write_mnemonic(path: &Path, mnemonic: &Mnemonic) -> Result<(), Error> {
	let file_error = |source| Error::File { option: OUT, source };
	let mut file = OpenOptions::new()
		.write(true)
		.create_new(true)
		.mode(0o600)
		.open(path)
		.map_err(file_error)?;
	write_words(&mut file, mnemonic).map_err(|error| {
		// The file was created above and is incomplete. The write error matters more than a
		// failure to remove it.
		let _ = fs::remove_file(path);
		file_error(error)
	})
}

/// Writes words straight to the file, so that no buffer ever holds the whole phrase.
fn write_words(file: &mut File, mnemonic: &Mnemonic) -> io::Result<()> {
	for (i, word) in mnemonic.words().enumerate() {
		if i > 0 {
			file.write_all(b" ")?;
		}
		file.write_all(word.as_bytes())?;
	}
	file.write_all(b"\n")?;
	file.sync_all()
}
