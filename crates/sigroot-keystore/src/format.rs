//! Wallet file format, version 1. The README specifies it.

use argon2::{Algorithm, Argon2, Block, Params};
use chacha20poly1305::aead::{AeadInOut, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Tag};
use sigroot_core::Entropy;
use sigroot_hd::{Mnemonic, WordCount};
use zeroize::Zeroizing;

use crate::{Error, Name};

/// Maximum password length in bytes.
pub const MAX_PASSWORD_LEN: usize = 1024;

const MARKER: &[u8; 8] = b"SIGROOTW";
const VERSION: u8 = 1;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
/// Fixed, so that the length does not reveal the number of words. The longest mnemonic has 215
/// bytes.
const TEXT_LEN: usize = 256;
const TAG_LEN: usize = 16;

/// Length of a wallet file.
pub(crate) const FILE_LEN: usize = 309;

const MEMORY_KIB: u32 = 64 * 1024;
const PASSES: u32 = 3;
const LANES: u32 = 1;
const KEY_LEN: usize = 32;

/// Encrypts a mnemonic of 12 or 24 words and returns the contents of a wallet file.
///
/// The file can be opened only under the same `name`. Every call takes a new salt and nonce from
/// `entropy`.
///
/// # Errors
///
/// Returns [`Error::WordCount`] for another number of words, [`Error::PasswordLength`] for a
/// password of unsupported length, [`Error::Memory`] if 64 MiB cannot be allocated, and
/// [`Error::Crypto`] if the entropy source fails.
pub fn seal(
	name: &Name,
	password: &[u8],
	mnemonic: &Mnemonic,
	entropy: &mut impl Entropy,
) -> Result<Vec<u8>, Error> {
	encrypt(name, password, padded_text(mnemonic)?, entropy)
}

fn encrypt(
	name: &Name,
	password: &[u8],
	mut text: Zeroizing<Vec<u8>>,
	entropy: &mut impl Entropy,
) -> Result<Vec<u8>, Error> {
	let mut salt = [0; SALT_LEN];
	let mut nonce = [0; NONCE_LEN];
	entropy.fill(&mut salt).map_err(Error::Crypto)?;
	entropy.fill(&mut nonce).map_err(Error::Crypto)?;
	let tag = cipher(password, &salt)?
		.encrypt_inout_detached(&nonce.into(), &associated_data(name), text.as_mut_slice().into())
		.map_err(|_| Error::Crypto(sigroot_core::Error::LimitExceeded))?;
	Ok([MARKER.as_slice(), &[VERSION], &salt, &nonce, &text, &tag].concat())
}

/// Decrypts the contents of a wallet file that was sealed under `name`.
///
/// # Errors
///
/// Returns the errors of reading the header: [`Error::NotWallet`], [`Error::Version`], and
/// [`Error::Length`]. Returns [`Error::Decrypt`] for a wrong password, a modified file, or another
/// name, [`Error::Content`] if the file holds no valid mnemonic, [`Error::PasswordLength`] for a
/// password of unsupported length, and [`Error::Memory`] if 64 MiB cannot be allocated.
pub fn open(name: &Name, password: &[u8], file: &[u8]) -> Result<Mnemonic, Error> {
	let sealed = Sealed::parse(file)?;
	let mut text = Zeroizing::new(sealed.text.to_vec());
	cipher(password, sealed.salt)?
		.decrypt_inout_detached(
			sealed.nonce.into(),
			&associated_data(name),
			text.as_mut_slice().into(),
			&Tag::from(*sealed.tag),
		)
		.map_err(|_| Error::Decrypt)?;

	let words = text.split(|byte| *byte == 0).next().unwrap_or_default();
	let words = std::str::from_utf8(words).map_err(|_| Error::Content)?;
	let mnemonic = Mnemonic::parse(words).map_err(|_| Error::Content)?;
	// A mnemonic has only one valid form: single spaces and nothing but zeros at the end.
	match padded_text(&mnemonic) {
		Ok(expected) if *expected == *text => Ok(mnemonic),
		_ => Err(Error::Content),
	}
}

/// Fields of a wallet file after the marker and the version.
pub(crate) struct Sealed<'a> {
	salt: &'a [u8; SALT_LEN],
	nonce: &'a [u8; NONCE_LEN],
	text: &'a [u8; TEXT_LEN],
	tag: &'a [u8; TAG_LEN],
}

impl<'a> Sealed<'a> {
	/// Splits a wallet file into fields. This checks everything that can be checked without the
	/// password.
	///
	/// The length comes last, because it can differ in another version.
	pub(crate) fn parse(file: &'a [u8]) -> Result<Self, Error> {
		let rest = file.strip_prefix(MARKER).ok_or(Error::NotWallet)?;
		let (version, rest) = rest.split_first().ok_or(Error::Length)?;
		if *version != VERSION {
			return Err(Error::Version);
		}
		let (salt, rest) = rest.split_first_chunk().ok_or(Error::Length)?;
		let (nonce, rest) = rest.split_first_chunk().ok_or(Error::Length)?;
		let (text, rest) = rest.split_first_chunk().ok_or(Error::Length)?;
		let tag = rest.try_into().map_err(|_| Error::Length)?;
		Ok(Self { salt, nonce, text, tag })
	}
}

/// Returns the words separated by single spaces and padded with zeros.
fn padded_text(mnemonic: &Mnemonic) -> Result<Zeroizing<Vec<u8>>, Error> {
	if !matches!(mnemonic.word_count(), WordCount::W12 | WordCount::W24) {
		return Err(Error::WordCount);
	}
	// The capacity is never exceeded, so no copy is left behind by a reallocation.
	let mut text = Zeroizing::new(Vec::with_capacity(TEXT_LEN));
	for word in mnemonic.words() {
		if !text.is_empty() {
			text.push(b' ');
		}
		text.extend_from_slice(word.as_bytes());
	}
	text.resize(TEXT_LEN, 0);
	Ok(text)
}

fn associated_data(name: &Name) -> Vec<u8> {
	[MARKER.as_slice(), &[VERSION], name.as_str().as_bytes()].concat()
}

/// Derives the key from the password.
fn cipher(password: &[u8], salt: &[u8; SALT_LEN]) -> Result<ChaCha20Poly1305, Error> {
	if password.is_empty() || password.len() > MAX_PASSWORD_LEN {
		return Err(Error::PasswordLength);
	}
	let invalid = |_| Error::Crypto(sigroot_core::Error::InvalidLength);
	let params = Params::new(MEMORY_KIB, PASSES, LANES, Some(KEY_LEN)).map_err(invalid)?;

	// `Argon2::hash_password_into` would allocate this memory itself and not clear it.
	let mut memory = Zeroizing::new(Vec::new());
	memory.try_reserve_exact(params.block_count()).map_err(|_| Error::Memory)?;
	memory.resize(params.block_count(), Block::new());

	let mut key = Zeroizing::new([0; KEY_LEN]);
	Argon2::new(Algorithm::Argon2id, argon2::Version::V0x13, params)
		.hash_password_into_with_memory(password, salt, key.as_mut_slice(), memory.as_mut_slice())
		.map_err(invalid)?;
	let key: &[u8; KEY_LEN] = &key;
	Ok(ChaCha20Poly1305::new(key.into()))
}

#[cfg(test)]
mod tests {
	use super::*;

	struct Zeros;

	impl Entropy for Zeros {
		fn fill(&mut self, dest: &mut [u8]) -> Result<(), sigroot_core::Error> {
			dest.fill(0);
			Ok(())
		}
	}

	#[test]
	fn rejects_other_forms_of_content() -> Result<(), Error> {
		let name = Name::parse("test")?;
		let words = format!("{}about", "abandon ".repeat(11));
		for text in [
			format!("{words}\n"),
			format!(" {words}"),
			words.replacen(' ', "  ", 1),
			format!("{words}\0x"),
			words.replace("about", "abandon"),
			// Valid, but 15 words are not supported.
			format!("{}address", "abandon ".repeat(14)),
			String::new(),
		] {
			let mut padded = Zeroizing::new(text.clone().into_bytes());
			padded.resize(TEXT_LEN, 0);
			let file = encrypt(&name, b"password", padded, &mut Zeros)?;
			let result = open(&name, b"password", &file);
			assert!(matches!(result, Err(Error::Content)), "{text:?}");
		}
		Ok(())
	}
}
