//! Commands of the wallet registry.

use std::env;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

use sigroot_eth::OsEntropy;
use sigroot_eth::hd::{self, Mnemonic};
use sigroot_keystore::{Name, Registry};

use crate::args::{Profile, Source, UnlockOptions};
use crate::consent::confirmed;
use crate::error::Error;
use crate::secret::{read_mnemonic, read_password, write_mnemonic};
use crate::{btc, eth};

/// Default wallet directory, relative to the home directory.
const DEFAULT_DIR: &str = ".sigroot/wallets";

const BACKUP_REMINDER: &str = "\
The wallet file is the only copy of the new mnemonic. Back it up with 'sigroot wallet export':
if you lose the file or the password, you lose the funds.
";

/// Reads a mnemonic from a file or from a wallet.
pub(crate) fn read_source(source: &Source) -> Result<Mnemonic, Error> {
	match source {
		Source::File(path) => read_mnemonic(path),
		Source::Wallet(options) => load(options),
	}
}

/// Saves a new 24-word mnemonic as a wallet.
pub(crate) fn create(options: &UnlockOptions, stderr: &mut impl Write) -> Result<(), Error> {
	let mnemonic = hd::generate_mnemonic(&mut OsEntropy).map_err(Error::Crypto)?;
	save(options, &mnemonic)?;
	stderr.write_all(BACKUP_REMINDER.as_bytes()).map_err(Error::Prompt)
}

/// Saves an existing mnemonic as a wallet.
pub(crate) fn import(options: &UnlockOptions, mnemonic_file: &Path) -> Result<(), Error> {
	save(options, &read_mnemonic(mnemonic_file)?)
}

/// Prints the names of all wallets and reports every file that is not a valid wallet.
pub(crate) fn list(
	dir: Option<&Path>,
	stdout: &mut impl Write,
	stderr: &mut impl Write,
) -> Result<(), Error> {
	let listing = Registry::open(directory(dir)?)?.list()?;
	for name in &listing.names {
		writeln!(stdout, "{name}").map_err(Error::Output)?;
	}
	stdout.flush().map_err(Error::Output)?;
	for (file_name, error) in &listing.problems {
		// Quoted and escaped, because a file name can hold control characters.
		writeln!(stderr, "{file_name:?}: {error}").map_err(Error::Prompt)?;
	}
	if listing.problems.is_empty() { Ok(()) } else { Err(Error::WalletFiles) }
}

/// Returns the first address of every wallet profile.
pub(crate) fn show(options: &UnlockOptions) -> Result<String, Error> {
	let mnemonic = load(options)?;
	let (profile, address) = eth::first_address(&mnemonic)?;
	let mut text = format!("{profile} {address}\n");
	for profile in Profile::ALL {
		let address = btc::first_address(&mnemonic, profile)?;
		text.push_str(&format!("{} {address}\n", profile.name()));
	}
	Ok(text)
}

/// Writes the mnemonic of a wallet to a new file.
pub(crate) fn export(options: &UnlockOptions, out: &Path) -> Result<(), Error> {
	write_mnemonic(out, &load(options)?)
}

/// Deletes a wallet after the user types its name.
pub(crate) fn delete(
	name: &Name,
	dir: Option<&Path>,
	stdin: &mut impl BufRead,
	stderr: &mut impl Write,
) -> Result<(), Error> {
	let registry = Registry::open(directory(dir)?)?;
	registry.find(name)?;
	writeln!(
		stderr,
		"Without another copy of the mnemonic, the funds of this wallet will be lost.\nType the name of the wallet to delete it, anything else to cancel:"
	)
	.and_then(|()| stderr.flush())
	.map_err(Error::Prompt)?;
	if !confirmed(name.as_str(), stdin)? {
		return Err(Error::NotDeleted);
	}
	Ok(registry.delete(name)?)
}

fn save(options: &UnlockOptions, mnemonic: &Mnemonic) -> Result<(), Error> {
	let password = read_password(&options.password_file)?;
	let registry = Registry::open_or_create(directory(options.dir.as_deref())?)?;
	Ok(registry.create(&options.name, &password, mnemonic, &mut OsEntropy)?)
}

fn load(options: &UnlockOptions) -> Result<Mnemonic, Error> {
	let registry = Registry::open(directory(options.dir.as_deref())?)?;
	let password = read_password(&options.password_file)?;
	Ok(registry.load(&options.name, &password)?)
}

fn directory(dir: Option<&Path>) -> Result<PathBuf, Error> {
	if let Some(dir) = dir {
		return Ok(dir.to_owned());
	}
	let home = env::var_os("HOME").filter(|home| !home.is_empty()).ok_or(Error::NoHome)?;
	Ok(Path::new(&home).join(DEFAULT_DIR))
}
