//! Runs the Ethereum commands of the built `sigroot` binary on public test data.

use std::fs::{self, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const MNEMONIC: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art";
const ADDRESS: &str = "0xF278cF59F82eDcf871d630F28EcC8056f25C1cdb\n";
const TX: &str = "\
chain = 1
nonce = 0
to = 0x3535353535353535353535353535353535353535
value-wei = 1000000000000000000
max-fee-per-gas-wei = 20000000000
max-priority-fee-per-gas-wei = 1000000000
gas-limit = 21000
";
const POLICY: &str = "\
chain = 1
recipient = 0x3535353535353535353535353535353535353535
max-value-wei = 2000000000000000000
max-fee-wei = 500000000000000
";
/// Output of the `offline_signer` example of sigroot at the pinned commit, for the same fields.
const SIGNED: &str = "0x02f8730180843b9aca008504a817c800825208943535353535353535353535353535353535353535880de0b6b3a764000080c001a01d6f45d00b3ef0c3aa402959b99d9d9e85014867612587f50b83b9fbcc899061a011b4a457caf778d37491a9c68d2ada56920503eb4ef8a654947daccac2cac1e4\n";

struct Run {
	code: Option<i32>,
	stdout: String,
	stderr: String,
}

impl Run {
	#[track_caller]
	fn assert_ok(&self, stdout: &str) {
		assert_eq!(self.code, Some(0), "{}", self.stderr);
		assert_eq!(self.stdout, stdout);
	}

	#[track_caller]
	fn assert_fails(&self, code: i32, message: &str) {
		assert_eq!(self.code, Some(code), "{}", self.stderr);
		assert_eq!(self.stdout, "");
		assert!(self.stderr.contains(message), "expected {message:?} in {:?}", self.stderr);
	}
}

/// Directory with input files, separate for each test.
struct Dir(PathBuf);

impl Dir {
	fn new(test: &str) -> io::Result<Self> {
		let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
		if path.exists() {
			fs::remove_dir_all(&path)?;
		}
		fs::create_dir_all(&path)?;
		let dir = Self(path);
		dir.write("mnemonic", MNEMONIC)?;
		dir.write("tx", TX)?;
		dir.write("policy", POLICY)?;
		Ok(dir)
	}

	fn write(&self, name: &str, content: &str) -> io::Result<()> {
		let path = self.0.join(name);
		fs::write(&path, content)?;
		fs::set_permissions(path, Permissions::from_mode(0o600))
	}

	/// Runs the binary in this directory and checks that no test mnemonic word is printed.
	fn run(&self, args: &[&str], stdin: &str) -> io::Result<Run> {
		let mut child = Command::new(env!("CARGO_BIN_EXE_sigroot"))
			.args(args)
			.current_dir(&self.0)
			.stdin(Stdio::piped())
			.stdout(Stdio::piped())
			.stderr(Stdio::piped())
			.spawn()?;
		if let Some(mut pipe) = child.stdin.take() {
			match pipe.write_all(stdin.as_bytes()) {
				// The program may exit without reading its input.
				Err(error) if error.kind() != io::ErrorKind::BrokenPipe => return Err(error),
				_ => {},
			}
		}
		let output = child.wait_with_output()?;
		let run = Run {
			code: output.status.code(),
			stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
			stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
		};
		for text in [&run.stdout, &run.stderr] {
			let mut words = text.split(|c: char| !c.is_ascii_alphanumeric());
			assert!(!words.any(|word| ["abandon", "art"].contains(&word)), "secret in {text:?}");
		}
		Ok(run)
	}

	fn sign(&self, extra: &[&str], stdin: &str) -> io::Result<Run> {
		let mut args =
			vec!["eth", "sign", "--mnemonic-file", "mnemonic", "--tx", "tx", "--policy", "policy"];
		args.extend(extra);
		self.run(&args, stdin)
	}

	fn address(&self, extra: &[&str]) -> io::Result<Run> {
		let mut args = vec!["eth", "address", "--mnemonic-file", "mnemonic"];
		args.extend(extra);
		self.run(&args, "")
	}
}

#[test]
fn signs_with_consent() -> io::Result<()> {
	let dir = Dir::new("signs_with_consent")?;
	for answer in ["yes\n", "yes"] {
		let run = dir.sign(&[], answer)?;
		run.assert_ok(SIGNED);
		for expected in [
			"chain:   1\n",
			"nonce:   0\n",
			"from:    0xF278cF59F82eDcf871d630F28EcC8056f25C1cdb\n",
			"to:      0x3535353535353535353535353535353535353535\n",
			"value:   1 ETH (1000000000000000000 wei)\n",
			"max fee: 0.00042 ETH (420000000000000 wei)\n",
			"Type 'yes'",
		] {
			assert!(run.stderr.contains(expected), "missing {expected:?}");
		}
	}
	dir.write("policy", &POLICY.replace("0x3535353535353535353535353535353535353535", "any"))?;
	dir.sign(&[], "yes\n")?.assert_ok(SIGNED);
	Ok(())
}

#[test]
fn signs_without_confirmation() -> io::Result<()> {
	let dir = Dir::new("signs_without_confirmation")?;
	let run = dir.sign(&["--no-confirm"], "")?;
	run.assert_ok(SIGNED);
	assert!(!run.stderr.contains("Type 'yes'"));

	let args = ["eth", "sign", "--mnemonic-file", "/dev/stdin", "--tx", "tx", "--policy", "policy"];
	dir.run(&args, MNEMONIC)?.assert_fails(4, "cancelled");
	let args = [&args[..], &["--no-confirm"]].concat();
	dir.run(&args, MNEMONIC)?.assert_ok(SIGNED);
	Ok(())
}

#[test]
fn cancels_without_consent() -> io::Result<()> {
	let dir = Dir::new("cancels_without_consent")?;
	for answer in ["no\n", "\n", "", "y\n", "YES\n", " yes\n", "yes \n", "yesyes\n", "no\nyes\n"] {
		dir.sign(&[], answer)?.assert_fails(4, "cancelled");
	}
	Ok(())
}

#[test]
fn policy_refuses() -> io::Result<()> {
	let dir = Dir::new("policy_refuses")?;
	for (from, to, message) in [
		("chain = 1", "chain = 5", "chain id not allowed"),
		("0x3535353535353535353535353535353535353535", ADDRESS.trim(), "recipient not allowed"),
		("= 2000000000000000000", "= 999999999999999999", "value not allowed"),
		("= 500000000000000", "= 419999999999999", "fee above limit"),
	] {
		dir.write("policy", &POLICY.replace(from, to))?;
		dir.sign(&[], "yes\n")?.assert_fails(3, message);
		dir.sign(&["--no-confirm"], "")?.assert_fails(3, message);
	}
	dir.write("policy", &POLICY.replace("0x3535353535353535353535353535353535353535", "any"))?;
	dir.sign(&["--no-confirm"], "")?.assert_fails(3, "requires a list of recipients");

	// A fee that overflows is above every limit.
	dir.write("policy", POLICY)?;
	dir.write("tx", &TX.replace("= 20000000000\n", &format!("= {}\n", u128::MAX)))?;
	dir.sign(&["--no-confirm"], "")?.assert_fails(3, "fee above limit");
	Ok(())
}

#[test]
fn policy_accepts_listed_recipients_and_exact_limits() -> io::Result<()> {
	let dir = Dir::new("policy_accepts_listed_recipients_and_exact_limits")?;
	let policy = POLICY
		.replace("= 2000000000000000000", "= 1000000000000000000")
		.replace("= 500000000000000", "= 420000000000000");
	dir.write("policy", &format!("recipient = {ADDRESS}{policy}"))?;
	dir.sign(&["--no-confirm"], "")?.assert_ok(SIGNED);
	Ok(())
}

#[test]
fn rejects_malformed_transaction() -> io::Result<()> {
	let dir = Dir::new("rejects_malformed_transaction")?;
	for (from, to, message) in [
		("nonce = 0\n", "", "missing key 'nonce'"),
		("nonce = 0\n", "nonce = 0\nnonce = 0\n", "line 3: repeated key 'nonce'"),
		("nonce = 0\n", "nonce = 0\ndata = 0x\n", "line 3: unknown key"),
		("nonce = 0\n", "nonce = 0\n\n", "line 3: expected 'key = value'"),
		("nonce = 0\n", "nonce = \n", "line 2: 'nonce'"),
		("nonce = 0\n", "nonce = 0 x\n", "line 2: 'nonce'"),
		("nonce = 0\n", "nonce = 18446744073709551616\n", "line 2: 'nonce'"),
		("chain = 1\n", "chain = 0\n", "line 1: 'chain'"),
		("= 1000000000000000000\n", "= 1.5\n", "line 4: 'value-wei'"),
		(
			"= 1000000000000000000\n",
			"= 340282366920938463463374607431768211456\n",
			"line 4: 'value-wei'",
		),
		("= 0x35", "= 0x", "line 3: 'to': invalid encoding"),
		(
			"0x3535353535353535353535353535353535353535",
			"0xf278cf59f82edcf871d630f28ecc8056f25c1cdb",
			"line 3: 'to': invalid checksum",
		),
	] {
		dir.write("tx", &TX.replacen(from, to, 1))?;
		dir.sign(&["--no-confirm"], "")?.assert_fails(1, message);
	}
	dir.write("tx", &"x".repeat(20_000))?;
	dir.sign(&["--no-confirm"], "")?.assert_fails(1, "--tx file: too long");
	Ok(())
}

#[test]
fn rejects_invalid_gas_parameters() -> io::Result<()> {
	let dir = Dir::new("rejects_invalid_gas_parameters")?;
	// Without the mnemonic file, these errors show that the transaction is checked first.
	fs::remove_file(dir.0.join("mnemonic"))?;
	for (from, to, message) in [
		(
			"= 1000000000\n",
			"= 20000000001\n",
			"line 6: 'max-priority-fee-per-gas-wei' is greater than 'max-fee-per-gas-wei'",
		),
		("= 21000\n", "= 20999\n", "line 7: 'gas-limit' is below 21000"),
	] {
		dir.write("tx", &TX.replace(from, to))?;
		dir.sign(&[], "yes\n")?.assert_fails(1, message);
		dir.sign(&["--no-confirm"], "")?.assert_fails(1, message);
	}

	// A priority fee equal to the maximum fee is valid.
	dir.write("mnemonic", MNEMONIC)?;
	dir.write("tx", &TX.replace("= 1000000000\n", "= 20000000000\n"))?;
	let run = dir.sign(&["--no-confirm"], "")?;
	assert_eq!(run.code, Some(0), "{}", run.stderr);
	assert!(run.stdout.starts_with("0x02"));
	Ok(())
}

#[test]
fn rejects_incomplete_policy() -> io::Result<()> {
	let dir = Dir::new("rejects_incomplete_policy")?;
	for key in ["chain", "recipient", "max-value-wei", "max-fee-wei"] {
		let policy: String =
			POLICY.split_inclusive('\n').filter(|line| !line.starts_with(key)).collect();
		dir.write("policy", &policy)?;
		dir.sign(&["--no-confirm"], "")?.assert_fails(1, &format!("missing key '{key}'"));
	}
	dir.write("policy", &format!("{POLICY}recipient = any\n"))?;
	dir.sign(&[], "yes\n")?.assert_fails(1, "line 5: 'recipient = any' cannot be combined");
	dir.write("policy", &format!("{POLICY}max-fee-wei = 1\n"))?;
	dir.sign(&[], "yes\n")?.assert_fails(1, "line 5: repeated key 'max-fee-wei'");
	Ok(())
}

#[test]
fn rejects_invalid_mnemonic_file() -> io::Result<()> {
	let dir = Dir::new("rejects_invalid_mnemonic_file")?;
	for (content, message) in [
		(MNEMONIC.replace("art", "abandon"), "invalid checksum"),
		(MNEMONIC.replace("art", "artt"), "a word is not in the English BIP-39 list"),
		(MNEMONIC.replace(" art", ""), "must have 12 or 24 words"),
		// Valid, but 15 words are outside the wallet profile.
		(format!("{}address", "abandon ".repeat(14)), "must have 12 or 24 words"),
		(String::new(), "must have 12 or 24 words"),
		(format!("{MNEMONIC}{}", " ".repeat(512)), "--mnemonic-file file: too long"),
	] {
		dir.write("mnemonic", &content)?;
		dir.address(&[])?.assert_fails(1, message);
		dir.sign(&["--no-confirm"], "")?.assert_fails(1, message);
	}

	dir.write("mnemonic", MNEMONIC)?;
	for mode in [0o640, 0o604, 0o620] {
		fs::set_permissions(dir.0.join("mnemonic"), Permissions::from_mode(mode))?;
		dir.address(&[])?.assert_fails(1, "accessible to group or others");
	}
	fs::remove_file(dir.0.join("mnemonic"))?;
	dir.address(&[])?.assert_fails(1, "--mnemonic-file file: ");
	Ok(())
}

#[test]
fn misplaced_mnemonic_is_not_repeated() -> io::Result<()> {
	let dir = Dir::new("misplaced_mnemonic_is_not_repeated")?;
	// `Dir::run` checks the output for the words.
	let file = ["eth", "sign", "--mnemonic-file", "mnemonic"];
	dir.run(&[&file[..], &["--tx", "mnemonic", "--policy", "policy"]].concat(), "")?
		.assert_fails(1, "--tx file: line 1");
	dir.run(&[&file[..], &["--tx", "tx", "--policy", "mnemonic"]].concat(), "")?
		.assert_fails(1, "--policy file: line 1");
	dir.run(&["eth", "address", "--mnemonic-file", MNEMONIC], "")?
		.assert_fails(1, "--mnemonic-file file: ");
	dir.run(&["eth", "address", MNEMONIC], "")?.assert_fails(2, "position 3");
	dir.address(&["--index", MNEMONIC])?.assert_fails(2, "--index must be");
	Ok(())
}

#[test]
fn derives_addresses() -> io::Result<()> {
	let dir = Dir::new("derives_addresses")?;
	dir.address(&[])?.assert_ok(ADDRESS);
	dir.address(&["--index", "0"])?.assert_ok(ADDRESS);
	let other = dir.address(&["--index", "1"])?;
	assert_eq!(other.code, Some(0));
	assert_ne!(other.stdout, ADDRESS);

	// The index also selects the signing key.
	let signed = dir.sign(&["--no-confirm", "--index", "1"], "")?;
	assert_eq!(signed.code, Some(0));
	assert_ne!(signed.stdout, SIGNED);
	assert!(signed.stderr.contains(&format!("from:    {}", other.stdout)));
	Ok(())
}

#[test]
fn creates_mnemonic_file() -> io::Result<()> {
	let dir = Dir::new("creates_mnemonic_file")?;
	let created = dir.run(&["eth", "new", "--out", "new"], "")?;
	assert_eq!(created.code, Some(0), "{}", created.stderr);
	assert_eq!(created.stderr, "");

	let path = dir.0.join("new");
	let content = fs::read_to_string(&path)?;
	assert_eq!(content.split(' ').count(), 24);
	assert!(content.ends_with('\n'));
	assert_eq!(fs::metadata(&path)?.permissions().mode() & 0o777, 0o600);
	// The address is the whole output, so it contains no word of the mnemonic.
	dir.run(&["eth", "address", "--mnemonic-file", "new"], "")?.assert_ok(&created.stdout);

	dir.run(&["eth", "new", "--out", "new"], "")?.assert_fails(1, "--out file: ");
	assert_eq!(fs::read_to_string(&path)?, content);

	dir.run(&["eth", "new", "--out", "other"], "")?;
	assert_ne!(fs::read_to_string(dir.0.join("other"))?, content);
	Ok(())
}
