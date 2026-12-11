//! Runs the wallet registry commands of the built `sigroot` binary on public test data.

mod common;

use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use common::{Dir, Run};

const MNEMONIC: &str =
	"abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const PASSWORD: &str = "hunter2 hunter2";
/// The Bitcoin addresses are published in BIP-84 and BIP-86.
const ADDRESSES: &str = "\
eth-bip44-v1 0x9858EfFD232B4033E47d90003D41EC34EcaEda94
btc-bip84-v1 bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu
btc-bip86-v1 bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr
";

impl Dir {
	fn wallet(&self, args: &[&str], stdin: &str) -> io::Result<Run> {
		let run = self.run(&[&["wallet"], args].concat(), stdin)?;
		for text in [&run.stdout, &run.stderr] {
			assert!(!text.contains("hunter2"), "password in {text:?}");
		}
		Ok(run)
	}

	/// Runs a command that needs the password.
	fn unlock(&self, command: &str, name: &str, extra: &[&str]) -> io::Result<Run> {
		self.wallet(&[&[command, name, "--password-file", "password"], extra].concat(), "")
	}

	fn import(&self, name: &str) -> io::Result<Run> {
		self.unlock("import", name, &["--mnemonic-file", "mnemonic"])
	}

	/// Path of a file in the default wallet directory.
	fn file(&self, name: &str) -> PathBuf {
		self.0.join(".sigroot/wallets").join(name)
	}

	fn mode(&self, path: &str) -> io::Result<u32> {
		Ok(fs::metadata(self.0.join(path))?.permissions().mode() & 0o777)
	}
}

fn dir(test: &str) -> io::Result<Dir> {
	let dir = Dir::new(test, MNEMONIC, "", "")?;
	dir.write("password", PASSWORD)?;
	Ok(dir)
}

/// Directory with the test mnemonic in the wallet `main`.
fn dir_with_wallet(test: &str) -> io::Result<Dir> {
	let dir = dir(test)?;
	let run = dir.import("main")?;
	run.assert_ok("");
	assert_eq!(run.stderr, "");
	Ok(dir)
}

#[test]
fn round_trip() -> io::Result<()> {
	let dir = dir("wallet_round_trip")?;
	let created = dir.unlock("create", "first", &[])?;
	created.assert_ok("");
	assert!(created.stderr.contains("Back it up"));
	let shown = dir.unlock("show", "first", &[])?;
	assert_eq!(shown.code, Some(0), "{}", shown.stderr);
	assert_eq!(shown.stdout.lines().count(), 3);

	dir.unlock("export", "first", &["--out", "exported"])?.assert_ok("");
	let exported = fs::read_to_string(dir.0.join("exported"))?;
	assert_eq!(exported.split(' ').count(), 24);
	let args = ["--mnemonic-file", "exported"];
	dir.unlock("import", "second", &args)?.assert_ok("");
	dir.unlock("show", "second", &[])?.assert_ok(&shown.stdout);
	dir.wallet(&["list"], "")?.assert_ok("first\nsecond\n");

	// Every new wallet has its own mnemonic.
	dir.unlock("create", "third", &[])?.assert_ok("");
	assert_ne!(dir.unlock("show", "third", &[])?.stdout, shown.stdout);

	for (path, mode) in [
		(".sigroot", 0o700),
		(".sigroot/wallets", 0o700),
		(".sigroot/wallets/first.wallet", 0o600),
		(".sigroot/wallets/second.wallet", 0o600),
		("exported", 0o600),
	] {
		assert_eq!(dir.mode(path)?, mode, "{path}");
	}
	Ok(())
}

#[test]
fn shows_published_addresses() -> io::Result<()> {
	let dir = dir_with_wallet("wallet_shows_published_addresses")?;
	dir.unlock("show", "main", &[])?.assert_ok(ADDRESSES);

	// One line break at the end is not part of the password; anything else is.
	dir.write("password", &format!("{PASSWORD}\n"))?;
	dir.unlock("show", "main", &[])?.assert_ok(ADDRESSES);
	for password in [format!("{PASSWORD}\n\n"), format!("{PASSWORD} "), format!(" {PASSWORD}")] {
		dir.write("password", &password)?;
		dir.unlock("show", "main", &[])?.assert_fails(1, "wrong password");
	}
	let args = ["show", "main", "--password-file", "/dev/stdin"];
	dir.wallet(&args, PASSWORD)?.assert_ok(ADDRESSES);
	Ok(())
}

#[test]
fn signs_like_with_mnemonic_file() -> io::Result<()> {
	let dir = dir_with_wallet("wallet_signs_like_with_mnemonic_file")?;
	dir.write(
		"eth-tx",
		"chain = 1\nnonce = 0\nto = 0x3535353535353535353535353535353535353535\nvalue-wei = 1\nmax-fee-per-gas-wei = 1\nmax-priority-fee-per-gas-wei = 1\ngas-limit = 21000\n",
	)?;
	dir.write(
		"eth-policy",
		"chain = 1\nrecipient = 0x3535353535353535353535353535353535353535\nmax-value-wei = 1\nmax-fee-wei = 21000\n",
	)?;
	dir.write(
		"btc-tx",
		"input = 000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f:0 60000 receive/0\noutput = bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 50000\nchange = 0 9000\n",
	)?;
	dir.write(
		"btc-policy",
		"recipient = bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4\nmax-amount-sat = 50000\nmax-fee-sat = 1000\nmax-inputs = 1\nmax-outputs = 2\nmax-change-index = 0\n",
	)?;
	let eth = ["eth", "sign", "--tx", "eth-tx", "--policy", "eth-policy"];
	let btc = ["btc", "sign", "--tx", "btc-tx", "--policy", "btc-policy", "--profile"];
	for command in [
		eth.to_vec(),
		[&btc[..], &["btc-bip84-v1"]].concat(),
		[&btc[..], &["btc-bip86-v1"]].concat(),
		vec!["eth", "address", "--index", "3"],
		vec!["btc", "address", "--change", "--profile", "btc-bip86-v1"],
	] {
		let expected =
			dir.run(&[&command[..], &["--mnemonic-file", "mnemonic"]].concat(), "yes\n")?;
		assert_eq!(expected.code, Some(0), "{}", expected.stderr);
		let wallet = ["--wallet", "main", "--password-file", "password"];
		let run = dir.run(&[&command[..], &wallet].concat(), "yes\n")?;
		run.assert_ok(&expected.stdout);
		assert_eq!(run.stderr, expected.stderr);
	}

	// The transaction is checked before the wallet is opened.
	dir.write(
		"eth-policy",
		"chain = 1\nrecipient = any\nmax-value-wei = 0\nmax-fee-wei = 21000\n",
	)?;
	let wallet = ["--wallet", "none", "--password-file", "none"];
	dir.run(&[&eth[..], &wallet].concat(), "yes\n")?.assert_fails(3, "value not allowed");
	Ok(())
}

#[test]
fn rejects_wrong_password_and_modified_file() -> io::Result<()> {
	let dir = dir_with_wallet("wallet_rejects_wrong_password_and_modified_file")?;
	let message = "wrong password, or the wallet file was modified or renamed";
	let address = ["eth", "address", "--wallet", "main", "--password-file", "password"];
	let fails = || -> io::Result<()> {
		dir.unlock("show", "main", &[])?.assert_fails(1, message);
		dir.unlock("export", "main", &["--out", "exported"])?.assert_fails(1, message);
		assert!(!dir.0.join("exported").exists());
		dir.run(&address, "")?.assert_fails(1, message);
		Ok(())
	};
	dir.write("password", "wrong")?;
	fails()?;

	dir.write("password", PASSWORD)?;
	let original = fs::read(dir.file("main.wallet"))?;
	let mut modified = original.clone();
	if let Some(byte) = modified.get_mut(100) {
		*byte ^= 1;
	}
	fs::write(dir.file("main.wallet"), modified)?;
	fails()?;

	fs::write(dir.file("main.wallet"), original)?;
	dir.run(&address, "")?.assert_ok("0x9858EfFD232B4033E47d90003D41EC34EcaEda94\n");
	fs::rename(dir.file("main.wallet"), dir.file("other.wallet"))?;
	dir.unlock("show", "other", &[])?.assert_fails(1, message);
	dir.unlock("show", "main", &[])?.assert_fails(1, "no wallet with this name");
	Ok(())
}

#[test]
fn rejects_invalid_names() -> io::Result<()> {
	let dir = dir("wallet_rejects_invalid_names")?;
	let long = "a".repeat(33);
	for name in ["Main", "a.b", "../a", "a/b", "", &long, "-a", "hunter2 "] {
		for command in ["create", "show"] {
			dir.unlock(command, name, &[])?.assert_fails(2, "a wallet name has");
		}
		dir.import(name)?.assert_fails(2, "a wallet name has");
		dir.wallet(&["delete", name], "")?.assert_fails(2, "a wallet name has");
	}
	assert!(!dir.0.join(".sigroot").exists());
	Ok(())
}

#[test]
fn does_not_overwrite() -> io::Result<()> {
	let dir = dir_with_wallet("wallet_does_not_overwrite")?;
	let original = fs::read(dir.file("main.wallet"))?;
	dir.unlock("create", "main", &[])?.assert_fails(1, "already exists");
	dir.import("main")?.assert_fails(1, "already exists");
	assert_eq!(fs::read(dir.file("main.wallet"))?, original);
	dir.wallet(&["list"], "")?.assert_ok("main\n");

	dir.write("exported", "x")?;
	dir.unlock("export", "main", &["--out", "exported"])?.assert_fails(1, "--out file: ");
	assert_eq!(fs::read(dir.0.join("exported"))?, b"x");
	Ok(())
}

#[test]
fn rejects_invalid_secrets() -> io::Result<()> {
	let dir = dir("wallet_rejects_invalid_secrets")?;
	for mode in [0o640, 0o604] {
		fs::set_permissions(dir.0.join("password"), Permissions::from_mode(mode))?;
		dir.unlock("create", "main", &[])?
			.assert_fails(1, "--password-file file: accessible to group or others");
	}
	for (password, message) in [
		(String::new(), "must have 1 to 1024 bytes"),
		("\n".to_owned(), "must have 1 to 1024 bytes"),
		("x".repeat(1025), "must have 1 to 1024 bytes"),
		("x".repeat(1026), "--password-file file: too long"),
	] {
		fs::remove_file(dir.0.join("password"))?;
		dir.write("password", &password)?;
		dir.unlock("create", "main", &[])?.assert_fails(1, message);
	}
	dir.write("password", &format!("{}\n", "x".repeat(1024)))?;
	dir.import("main")?.assert_ok("");

	dir.write("mnemonic", &format!("{}address", "abandon ".repeat(14)))?;
	dir.import("other")?.assert_fails(1, "must have 12 or 24 words");
	dir.wallet(&["list"], "")?.assert_ok("main\n");
	Ok(())
}

#[test]
fn lists_problems() -> io::Result<()> {
	let dir = dir("wallet_lists_problems")?;
	dir.wallet(&["list"], "")?.assert_fails(1, "the wallet directory does not exist");
	dir.import("main")?.assert_ok("");
	dir.import("backup")?.assert_ok("");
	let valid = fs::read(dir.file("main.wallet"))?;
	let mut version = valid.clone();
	if let Some(byte) = version.get_mut(8) {
		*byte = 2;
	}
	for (name, content) in [
		("notes.txt", valid.as_slice()),
		("Main2.wallet", &valid),
		("short.wallet", valid.get(..308).unwrap_or_default()),
		("long.wallet", &[valid.as_slice(), &[0]].concat()),
		("text.wallet", b"text"),
		("version.wallet", &version),
		("shared.wallet", &valid),
		("new.tmp", &valid),
		("line\nbreak", b""),
	] {
		fs::write(dir.file(name), content)?;
		let mode = if name == "shared.wallet" { 0o644 } else { 0o600 };
		fs::set_permissions(dir.file(name), Permissions::from_mode(mode))?;
	}
	let run = dir.wallet(&["list"], "")?;
	assert_eq!(run.code, Some(1));
	assert_eq!(run.stdout, "backup\nmain\n");
	for problem in [
		"\"notes.txt\": does not belong",
		"\"Main2.wallet\": does not belong",
		"\"short.wallet\": wrong length",
		"\"long.wallet\": wrong length",
		"\"text.wallet\": not a wallet file",
		"\"version.wallet\": unsupported version",
		"\"shared.wallet\": the wallet file is accessible",
		"\"new.tmp\": temporary file",
		"\"line\\nbreak\": does not belong",
	] {
		assert!(run.stderr.contains(problem), "missing {problem:?} in {}", run.stderr);
	}
	dir.unlock("create", "new", &[])?.assert_fails(1, "temporary file");
	assert_eq!(fs::read(dir.file("new.tmp"))?, valid);

	fs::set_permissions(dir.file(""), Permissions::from_mode(0o755))?;
	dir.wallet(&["list"], "")?.assert_fails(1, "run chmod 700");
	dir.unlock("show", "main", &[])?.assert_fails(1, "run chmod 700");
	dir.unlock("create", "other", &[])?.assert_fails(1, "run chmod 700");
	Ok(())
}

#[test]
fn deletes_only_after_the_name_is_typed() -> io::Result<()> {
	let dir = dir_with_wallet("wallet_deletes_only_after_the_name_is_typed")?;
	dir.import("other")?.assert_ok("");
	for answer in ["", "\n", "yes\n", "other\n", "main2\n", "mai\n", " main\n", "\nmain\n"] {
		dir.wallet(&["delete", "main"], answer)?.assert_fails(4, "nothing was deleted");
	}
	dir.wallet(&["list"], "")?.assert_ok("main\nother\n");
	dir.wallet(&["delete", "main"], "main\n")?.assert_ok("");
	dir.wallet(&["list"], "")?.assert_ok("other\n");
	dir.wallet(&["delete", "main"], "main\n")?.assert_fails(1, "no wallet with this name");
	Ok(())
}

#[test]
fn uses_given_directory() -> io::Result<()> {
	let dir = dir("wallet_uses_given_directory")?;
	let wallets = ["--wallet-dir", "my/wallets"];
	let import = [&["--mnemonic-file", "mnemonic"], &wallets[..]].concat();
	dir.unlock("import", "main", &import)?.assert_ok("");
	assert!(dir.0.join("my/wallets/main.wallet").exists());
	assert!(!dir.0.join(".sigroot").exists());
	dir.wallet(&[&["list"], &wallets[..]].concat(), "")?.assert_ok("main\n");
	dir.unlock("show", "main", &wallets)?.assert_ok(ADDRESSES);
	let address = ["eth", "address", "--wallet", "main", "--password-file", "password"];
	dir.run(&[&address[..], &wallets].concat(), "")?
		.assert_ok("0x9858EfFD232B4033E47d90003D41EC34EcaEda94\n");
	dir.run(&address, "")?.assert_fails(1, "the wallet directory does not exist");
	dir.wallet(&[&["delete", "main"], &wallets[..]].concat(), "main")?.assert_ok("");
	Ok(())
}

#[test]
fn requires_one_source() -> io::Result<()> {
	let dir = dir_with_wallet("wallet_requires_one_source")?;
	let address = ["eth", "address", "--wallet", "main"];
	dir.run(&address, "")?.assert_fails(2, "missing option --password-file");
	let both = ["--password-file", "password", "--mnemonic-file", "mnemonic"];
	dir.run(&[&address[..], &both].concat(), "")?
		.assert_fails(2, "--mnemonic-file cannot be combined with --wallet");
	dir.run(&["eth", "address"], "")?.assert_fails(2, "missing option --mnemonic-file or --wallet");
	Ok(())
}
