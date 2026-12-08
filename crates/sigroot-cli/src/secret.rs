//! Reading and writing mnemonic files.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

use sigroot_eth::OsEntropy;
use sigroot_eth::hd::{self, Mnemonic};
use zeroize::Zeroizing;

use crate::args::{MNEMONIC_FILE, OUT};
use crate::error::Error;
use crate::input::read_text;

/// Size of the read buffer. The longest mnemonic takes 215 bytes; the rest is for whitespace.
const BUFFER_LEN: usize = 512;

/// Reads a mnemonic from a file that only its owner can access, or from a pipe or terminal.
pub(crate) fn read_mnemonic(path: &Path) -> Result<Mnemonic, Error> {
	let file_error = |source| Error::File { option: MNEMONIC_FILE, source };
	let mut file = File::open(path).map_err(file_error)?;
	let metadata = file.metadata().map_err(file_error)?;
	if metadata.is_file() && metadata.permissions().mode() & 0o077 != 0 {
		return Err(Error::Permissions { option: MNEMONIC_FILE });
	}
	let mut buf = Zeroizing::new([0; BUFFER_LEN]);
	let phrase = read_text(&mut file, buf.as_mut_slice(), MNEMONIC_FILE)?;
	Mnemonic::parse(phrase).map_err(Error::Mnemonic)
}

/// Generates a 24-word mnemonic and writes it to a new file.
pub(crate) fn create_mnemonic(path: &Path) -> Result<(), Error> {
	let mnemonic = hd::generate_mnemonic(&mut OsEntropy).map_err(Error::Crypto)?;
	write_mnemonic(path, &mnemonic)
}

/// Writes a mnemonic to a new file that only its owner can access.
fn write_mnemonic(path: &Path, mnemonic: &Mnemonic) -> Result<(), Error> {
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
