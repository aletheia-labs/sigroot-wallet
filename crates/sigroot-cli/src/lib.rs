//! Commands of the `sigroot` offline command-line wallet.

#[cfg(not(unix))]
compile_error!("sigroot-cli supports only Linux and macOS");

mod amount;
mod args;
mod btc;
mod consent;
mod error;
mod eth;
mod fields;
mod hex;
mod input;
mod secret;
mod wallet;

use std::ffi::OsString;
use std::io::{BufRead, Write};

use args::Command;
use error::Error;

/// Exit code of a successful run.
pub const EXIT_SUCCESS: u8 = 0;
/// Exit code for a failure of a file, a format, a mnemonic, a wallet, cryptography, or output.
pub const EXIT_FAILURE: u8 = 1;
/// Exit code when the arguments are not valid.
pub const EXIT_USAGE: u8 = 2;
/// Exit code when the policy refuses the transaction.
pub const EXIT_POLICY: u8 = 3;
/// Exit code when the user does not confirm signing or deleting.
pub const EXIT_CANCELLED: u8 = 4;

const HELP: &str = "\
sigroot: offline command-line wallet
Status: pre-alpha. Not audited, not for use with real assets.

Usage:
  sigroot new           --out FILE
  sigroot wallet create NAME --password-file FILE
  sigroot wallet import NAME --password-file FILE --mnemonic-file FILE
  sigroot wallet list
  sigroot wallet show   NAME --password-file FILE
  sigroot wallet export NAME --password-file FILE --out FILE
  sigroot wallet delete NAME
  sigroot eth address   SOURCE [--index N]
  sigroot eth sign      SOURCE --tx FILE --policy FILE [--index N] [--no-confirm]
  sigroot btc address   SOURCE --profile PROFILE [--change] [--index N]
  sigroot btc sign      SOURCE --profile PROFILE --tx FILE --policy FILE [--no-confirm]
  sigroot --help | --version

SOURCE is one of:
  --mnemonic-file FILE
  --wallet NAME --password-file FILE

Commands:
  new            Write a new 24-word mnemonic to a new file
  wallet create  Save a new 24-word mnemonic as an encrypted wallet, without showing it
  wallet import  Save an existing mnemonic as an encrypted wallet
  wallet list    Print the names of all wallets
  wallet show    Print the first address of every profile
  wallet export  Write the mnemonic of a wallet to a new file
  wallet delete  Delete a wallet after you type its name
  eth address    Print an Ethereum address
  eth sign       Sign an EIP-1559 transfer allowed by the policy and print it
  btc address    Print a Bitcoin mainnet address
  btc sign       Sign a Bitcoin mainnet transaction allowed by the policy and print it

Options:
  --out FILE            File to create for the mnemonic; must not exist
  --mnemonic-file FILE  File with 12 or 24 words, accessible only to its owner
  --wallet NAME         Wallet to use
  --password-file FILE  File with the password of the wallet, accessible only to its owner
  --wallet-dir DIR      Directory of wallets, $HOME/.sigroot/wallets by default
  --profile PROFILE     btc-bip84-v1 (P2WPKH) or btc-bip86-v1 (Taproot)
  --tx FILE             Transaction to sign
  --policy FILE         Limits the transaction must satisfy
  --change              Use the change branch instead of the receiving branch
  --index N             Address index, 0 by default
  --no-confirm          Do not ask before signing; the policy must list recipients
  -h, --help            Print this help
  -V, --version         Print the version

The BIP-39 passphrase is always empty. File formats are described in the README.
";

/// Runs the program on the arguments that follow its name and returns the exit code.
///
/// Results go to `stdout`; everything else goes to `stderr`. Confirmation is read from `stdin`.
pub fn run(
	args: impl IntoIterator<Item = OsString>,
	stdin: &mut impl BufRead,
	stdout: &mut impl Write,
	stderr: &mut impl Write,
) -> u8 {
	let Err(error) = execute(args, stdin, stdout, stderr) else {
		return EXIT_SUCCESS;
	};
	if report(&error, stderr).is_ok() { error.exit_code() } else { EXIT_FAILURE }
}

fn execute(
	args: impl IntoIterator<Item = OsString>,
	stdin: &mut impl BufRead,
	stdout: &mut impl Write,
	stderr: &mut impl Write,
) -> Result<(), Error> {
	let output = match args::parse(args)? {
		Command::Help => HELP.to_owned(),
		Command::Version => format!("sigroot {}\n", env!("CARGO_PKG_VERSION")),
		Command::New { out } => {
			secret::create_mnemonic(&out)?;
			String::new()
		},
		Command::EthAddress { account } => eth::address(&account)?,
		Command::EthSign(options) => eth::sign(&options, stdin, stderr)?,
		Command::BtcAddress(options) => btc::address(&options)?,
		Command::BtcSign(options) => btc::sign(&options, stdin, stderr)?,
		Command::WalletCreate(options) => return wallet::create(&options, stderr),
		Command::WalletImport { wallet, mnemonic_file } => {
			return wallet::import(&wallet, &mnemonic_file);
		},
		Command::WalletList { dir } => return wallet::list(dir.as_deref(), stdout, stderr),
		Command::WalletShow(options) => wallet::show(&options)?,
		Command::WalletExport { wallet, out } => return wallet::export(&wallet, &out),
		Command::WalletDelete { name, dir } => {
			return wallet::delete(&name, dir.as_deref(), stdin, stderr);
		},
	};
	stdout.write_all(output.as_bytes()).and_then(|()| stdout.flush()).map_err(Error::Output)
}

fn report(error: &Error, stderr: &mut impl Write) -> std::io::Result<()> {
	writeln!(stderr, "error: {error}")?;
	if matches!(error, Error::Usage(_)) {
		writeln!(stderr, "Run 'sigroot --help' for usage.")?;
	}
	stderr.flush()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn write_failure_sets_exit_code() {
		// An empty slice accepts no bytes, so every write to it fails.
		let mut stderr = Vec::new();
		let args = [OsString::from("--help")];
		let code = run(args, &mut [].as_slice(), &mut [].as_mut_slice(), &mut stderr);
		assert_eq!(code, EXIT_FAILURE);
		assert!(stderr.starts_with(b"error: cannot write to standard output"));

		let mut stdout = Vec::new();
		let args = [OsString::from("x")];
		let code = run(args, &mut [].as_slice(), &mut stdout, &mut [].as_mut_slice());
		assert_eq!(code, EXIT_FAILURE);
		assert!(stdout.is_empty());
	}
}
