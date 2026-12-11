//! Tests the wallet file format and the wallet directory on public test data.

use std::error::Error as StdError;
use std::fs::{self, DirBuilder, Permissions};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use sigroot_keystore::{Entropy, Error, Mnemonic, Name, Registry, open, seal};

type TestResult = Result<(), Box<dyn StdError>>;

const WORDS: &str =
	"abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const PASSWORD: &[u8] = b"correct horse battery staple";

/// Wallet file specified in the README, calculated with OpenSSL (Argon2id) and a separate
/// implementation of RFC 8439.
const VECTOR: &str = "\
	534947524f4f545701000102030405060708090a0b0c0d0e0f10111213141516\
	1718191a1b9d6d5edb549ee0b6c98e13cd6d707af254f30758bb7de25b825f51\
	945c872793053a8732217730fdee10bfae64e78c6a74f8a6cb373184e146df38\
	38025beabddd7657641b60fa708d0b7486fb10985e26a7ed6885ce89c51d04b8\
	0cc91b81343a4c60de53f1cb5202310a81b6a801ed569e7a34ef92ab74c483d1\
	2be71155ae2cdab3af5368c01dbfb94afb785c0b946ee11a8a2404ec14f134e6\
	d0e896c7d42fc5b7a45107e5eaeb4356206f7303c7b6558bbb9d1e2a30297ad1\
	3fb49e6ccd66b3b28e32bc6b81073337d47daeed5403a1cd65d34c32f2e3a793\
	ebb3df5c1816513d9894bd6e974a0d8a8c562addcde1d928fda3d062c44e583b\
	8a631dff6bc3f7c197cb824e2cb96d161bf11477a1";

/// Not random: returns the bytes 0, 1, 2, and so on.
struct Counter(u8);

impl Entropy for Counter {
	fn fill(&mut self, dest: &mut [u8]) -> Result<(), sigroot_core::Error> {
		for byte in dest {
			*byte = self.0;
			self.0 = self.0.wrapping_add(1);
		}
		Ok(())
	}
}

struct NoEntropy;

impl Entropy for NoEntropy {
	fn fill(&mut self, _: &mut [u8]) -> Result<(), sigroot_core::Error> {
		Err(sigroot_core::Error::Entropy)
	}
}

fn vector() -> Result<Vec<u8>, Box<dyn StdError>> {
	let name = Name::parse("test")?;
	Ok(seal(&name, PASSWORD, &Mnemonic::parse(WORDS)?, &mut Counter(0))?)
}

fn words(mnemonic: &Mnemonic) -> String {
	mnemonic.words().collect::<Vec<_>>().join(" ")
}

/// Returns a path that does not exist, separate for each test.
fn new_path(test: &str) -> Result<PathBuf, std::io::Error> {
	let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
	if path.exists() {
		fs::remove_dir_all(&path)?;
	}
	Ok(path)
}

fn file_names(path: &Path) -> Result<Vec<String>, std::io::Error> {
	let mut names = fs::read_dir(path)?
		.map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
		.collect::<Result<Vec<_>, std::io::Error>>()?;
	names.sort();
	Ok(names)
}

#[test]
fn matches_format_vector() -> TestResult {
	let file = vector()?;
	let hex: String = file.iter().map(|byte| format!("{byte:02x}")).collect();
	assert_eq!(hex, VECTOR);
	assert_eq!(words(&open(&Name::parse("test")?, PASSWORD, &file)?), WORDS);
	Ok(())
}

#[test]
fn length_does_not_depend_on_mnemonic() -> TestResult {
	let name = Name::parse("test")?;
	let long = format!("{}art", "abandon ".repeat(23));
	let file = seal(&name, PASSWORD, &Mnemonic::parse(&long)?, &mut Counter(0))?;
	assert_eq!(file.len(), vector()?.len());
	assert_eq!(words(&open(&name, PASSWORD, &file)?), long);
	Ok(())
}

#[test]
fn rejects_modified_file() -> TestResult {
	let file = vector()?;
	let name = Name::parse("test")?;
	// The first byte of each field.
	for (field, position, header_error) in [
		("marker", 0, Some("not a wallet file")),
		("version", 8, Some("unsupported version")),
		("salt", 9, None),
		("nonce", 25, None),
		("ciphertext", 37, None),
		("tag", 293, None),
	] {
		let mut modified = file.clone();
		*modified.get_mut(position).ok_or(field)? ^= 1;
		let error = open(&name, PASSWORD, &modified).err().ok_or(field)?;
		match header_error {
			Some(message) => assert!(error.to_string().contains(message), "{field}: {error}"),
			None => assert!(matches!(error, Error::Decrypt), "{field}: {error}"),
		}
	}
	let shorter = file.get(..308).ok_or("too short")?;
	assert!(matches!(open(&name, PASSWORD, shorter), Err(Error::Length)));
	let longer = [file.as_slice(), &[0]].concat();
	assert!(matches!(open(&name, PASSWORD, &longer), Err(Error::Length)));
	assert!(matches!(open(&name, PASSWORD, &[]), Err(Error::NotWallet)));

	assert!(matches!(open(&Name::parse("test2")?, PASSWORD, &file), Err(Error::Decrypt)));
	assert!(matches!(open(&name, b"wrong", &file), Err(Error::Decrypt)));
	Ok(())
}

#[test]
fn rejects_unsupported_input() -> TestResult {
	let name = Name::parse("test")?;
	let mnemonic = Mnemonic::parse(WORDS)?;
	for password in [vec![], vec![b'x'; 1025]] {
		let result = seal(&name, &password, &mnemonic, &mut Counter(0));
		assert!(matches!(result, Err(Error::PasswordLength)));
		assert!(matches!(open(&name, &password, &vector()?), Err(Error::PasswordLength)));
	}
	seal(&name, &[0xff; 1024], &mnemonic, &mut Counter(0))?;

	let fifteen = Mnemonic::parse(&format!("{}address", "abandon ".repeat(14)))?;
	let result = seal(&name, PASSWORD, &fifteen, &mut Counter(0));
	assert!(matches!(result, Err(Error::WordCount)));
	let result = seal(&name, PASSWORD, &mnemonic, &mut NoEntropy);
	assert!(matches!(result, Err(Error::Crypto(sigroot_core::Error::Entropy))));
	Ok(())
}

#[test]
fn saves_without_overwriting() -> TestResult {
	let path = new_path("saves_without_overwriting")?;
	let dir = path.join("a/b");
	let registry = Registry::open_or_create(&dir)?;
	for created in [&path, &path.join("a"), &dir] {
		assert_eq!(fs::metadata(created)?.permissions().mode() & 0o777, 0o700);
	}
	let name = Name::parse("test")?;
	let mnemonic = Mnemonic::parse(WORDS)?;
	registry.create(&name, PASSWORD, &mnemonic, &mut Counter(0))?;
	assert_eq!(file_names(&dir)?, ["test.wallet"]);
	let file = dir.join("test.wallet");
	assert_eq!(fs::read(&file)?, vector()?);
	assert_eq!(fs::metadata(&file)?.permissions().mode() & 0o777, 0o600);
	assert_eq!(words(&registry.load(&name, PASSWORD)?), WORDS);

	// The name is taken.
	let result = registry.create(&name, PASSWORD, &mnemonic, &mut Counter(1));
	assert!(matches!(result, Err(Error::Exists)));
	assert_eq!(file_names(&dir)?, ["test.wallet"]);
	assert_eq!(fs::read(&file)?, vector()?);

	// An earlier write was interrupted.
	fs::write(dir.join("other.tmp"), "partial")?;
	let other = Name::parse("other")?;
	let result = registry.create(&other, PASSWORD, &mnemonic, &mut Counter(0));
	assert!(matches!(result, Err(Error::Leftover)));
	assert_eq!(file_names(&dir)?, ["other.tmp", "test.wallet"]);
	assert_eq!(fs::read(dir.join("other.tmp"))?, b"partial");
	Ok(())
}

#[test]
fn rejects_unsafe_files() -> TestResult {
	let path = new_path("rejects_unsafe_files")?;
	assert!(matches!(Registry::open(&path), Err(Error::NoDirectory)));
	DirBuilder::new().mode(0o700).create(&path)?;
	let registry = Registry::open(&path)?;
	let name = Name::parse("test")?;
	let file = path.join("test.wallet");
	assert!(matches!(registry.load(&name, PASSWORD), Err(Error::NotFound)));
	assert!(matches!(registry.find(&name), Err(Error::NotFound)));
	assert!(matches!(registry.delete(&name), Err(Error::NotFound)));

	fs::write(&file, vector()?)?;
	fs::set_permissions(&file, Permissions::from_mode(0o640))?;
	assert!(matches!(registry.load(&name, PASSWORD), Err(Error::FilePermissions)));
	fs::set_permissions(&file, Permissions::from_mode(0o600))?;
	registry.load(&name, PASSWORD)?;

	symlink(&file, path.join("link.wallet"))?;
	assert!(matches!(registry.load(&Name::parse("link")?, PASSWORD), Err(Error::NotFile)));

	assert!(matches!(Registry::open(&file), Err(Error::NotDirectory)));
	fs::set_permissions(&path, Permissions::from_mode(0o750))?;
	assert!(matches!(Registry::open(&path), Err(Error::DirectoryPermissions)));
	assert!(matches!(Registry::open_or_create(&path), Err(Error::DirectoryPermissions)));
	Ok(())
}
