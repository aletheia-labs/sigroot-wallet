//! Runs the Bitcoin commands of the built `sigroot` binary on public test data.

mod common;

use std::{fs, io};

use common::{Dir, Run};

const BIP84: &str = "btc-bip84-v1";
const BIP86: &str = "btc-bip86-v1";

/// Mnemonic of the BIP-84 and BIP-86 test vectors.
const MNEMONIC: &str =
	"abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// Addresses published in BIP-84 and BIP-86: profile, change, index, address.
const ADDRESSES: [(&str, bool, &str, &str); 6] = [
	(BIP84, false, "0", "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu"),
	(BIP84, false, "1", "bc1qnjg0jd8228aq7egyzacy8cys3knf9xvrerkf9g"),
	(BIP84, true, "0", "bc1q8c6fshw2dlwun7ekn9qwf37cu2rn755upcp6el"),
	(BIP86, false, "0", "bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr"),
	(BIP86, false, "1", "bc1p4qhjn9zdvkux4e44uhx8tc55attvtyu358kutcqkudyccelu0was9fqzwh"),
	(BIP86, true, "0", "bc1p3qkhfews2uk44qtvauqyr2ttdsw7svhkl9nkm9s9c3x4ax5h60wqwruhk7"),
];

/// P2WPKH address from the examples in BIP-173.
const RECIPIENT: &str = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4";

const TX: &str = "\
input = 000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f:0 60000 receive/0
input = 000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f:1 50000 receive/1
output = bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 80000
change = 0 29000
";
const POLICY: &str = "\
recipient = bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4
max-amount-sat = 100000
max-fee-sat = 2000
max-inputs = 10
max-outputs = 2
max-change-index = 20
";

/// Output of the `btc_offline_signer` example of sigroot at the pinned commit, for the same fields.
const SIGNED_BIP86: &str = "020000000001021f1e1d1c1b1a191817161514131211100f0e0d0c0b0a090807060504030201000000000000fdffffff1f1e1d1c1b1a191817161514131211100f0e0d0c0b0a090807060504030201000100000000fdffffff028038010000000000160014751e76e8199196d454941c45d1b3a323f1433bd64871000000000000225120882d74e5d0572d5a816cef0041a96b6c1de832f6f9676d9605c44d5e9a97d3dc0140e63d066346caac0024650f997a0f8bc4670dc7435dbb50d2864fa5bf0ff1a8fe46e672df61d7817edd4c9f023adeb22c6f0121fd7a887d4121e31c1be040a11b014048b280e875590dfe5c66e531d028215ea03fca17405b22ef8834c169806429dcc9d6001aaad98b1f194cd47ac6ff6106f4e8058468b0ce1b20aa70eb89d0138600000000\n";
const TXID_BIP86: &str = "844705d92f74e7732918b745e00ea6929e56bff692886e538698f58ab245adb1";

/// Regression vector: the output of this program when the test was written.
const SIGNED_BIP84: &str = "020000000001021f1e1d1c1b1a191817161514131211100f0e0d0c0b0a090807060504030201000000000000fdffffff1f1e1d1c1b1a191817161514131211100f0e0d0c0b0a090807060504030201000100000000fdffffff028038010000000000160014751e76e8199196d454941c45d1b3a323f1433bd648710000000000001600143e34985dca6fddc9fb369940e4c7d8e2873f529c0247304402202a021f1ca807fea37caa0cdd5ae023165cf7374645ba2615533cee835d10ba54022029c6ac597b737a194ade2a9def64d9896c32c50f59116861aa794e9df4f795f801210330d54fd0dd420a6e5f8d3624f5f3482cae350f79d5f0753bf5beef9c2d91af3c02483045022100af997b3e31e5cabac5fec4a1579027b07c088cf037224c4ee9abe22580532dcb02203ccf0e518e648e0e9cf21dc05ac978ab74e65ccdecd31fb27f147b3dc91faa8b012103e775fd51f0dfb8cd865d9ff1cca2a158cf651fe997fdc9fee9c1d3b5e995ea7700000000\n";
const TXID_BIP84: &str = "707b7e3a57ccfd942c16154e487973d997d0e95ecd438b5d574b04643a585eb4";

fn dir(test: &str) -> io::Result<Dir> {
	Dir::new(&format!("btc_{test}"), MNEMONIC, TX, POLICY)
}

impl Dir {
	fn sign(&self, profile: &str, extra: &[&str], stdin: &str) -> io::Result<Run> {
		let mut args = vec!["btc", "sign", "--mnemonic-file", "mnemonic", "--profile", profile];
		args.extend(["--tx", "tx", "--policy", "policy"]);
		args.extend(extra);
		self.run(&args, stdin)
	}

	fn address(&self, profile: &str, extra: &[&str]) -> io::Result<Run> {
		let mut args = vec!["btc", "address", "--mnemonic-file", "mnemonic", "--profile", profile];
		args.extend(extra);
		self.run(&args, "")
	}

	/// Checks that both profiles refuse to sign, with and without confirmation.
	#[track_caller]
	fn assert_refused(&self, code: i32, message: &str) -> io::Result<()> {
		for profile in [BIP84, BIP86] {
			self.sign(profile, &[], "yes\n")?.assert_fails(code, message);
			self.sign(profile, &["--no-confirm"], "")?.assert_fails(code, message);
		}
		Ok(())
	}
}

#[test]
fn derives_published_addresses() -> io::Result<()> {
	let dir = dir("derives_published_addresses")?;
	for (profile, change, index, address) in ADDRESSES {
		let mut args = vec!["--index", index];
		if change {
			args.push("--change");
		}
		dir.address(profile, &args)?.assert_ok(&format!("{address}\n"));
	}
	dir.address("bip84", &[])?.assert_fails(2, "--profile must be btc-bip84-v1 or btc-bip86-v1");
	Ok(())
}

#[test]
fn signs_with_consent() -> io::Result<()> {
	let dir = dir("signs_with_consent")?;
	for (profile, purpose, signed, txid) in
		[(BIP84, 84, SIGNED_BIP84, TXID_BIP84), (BIP86, 86, SIGNED_BIP86, TXID_BIP86)]
	{
		let run = dir.sign(profile, &[], "yes\n")?;
		run.assert_ok(signed);
		let change = ADDRESSES.iter().find(|(name, change, ..)| *name == profile && *change);
		let change = change.map(|(.., address)| *address).unwrap_or_default();
		for expected in [
			format!("  profile: {profile}\n"),
			format!("  txid:    {txid}\n"),
			format!("1e1f:0 0.0006 BTC (60000 sat) m/{purpose}'/0'/0'/0/0\n"),
			format!("1e1f:1 0.0005 BTC (50000 sat) m/{purpose}'/0'/0'/0/1\n"),
			format!("  output:  {RECIPIENT} 0.0008 BTC (80000 sat)\n"),
			format!("  change:  {change} 0.00029 BTC (29000 sat) m/{purpose}'/0'/0'/1/0\n"),
			"  sent:    0.0008 BTC (80000 sat)\n".to_owned(),
			"  fee:     0.00001 BTC (1000 sat)\n".to_owned(),
			"Type 'yes'".to_owned(),
		] {
			assert!(run.stderr.contains(&expected), "missing {expected:?} in {}", run.stderr);
		}
	}

	dir.write("policy", &POLICY.replace(RECIPIENT, "any"))?;
	dir.sign(BIP86, &[], "yes\n")?.assert_ok(SIGNED_BIP86);
	Ok(())
}

#[test]
fn bip84_vector_has_expected_structure() {
	let outpoint = "1f1e1d1c1b1a191817161514131211100f0e0d0c0b0a09080706050403020100";
	let body = [
		// Version, then marker and flag.
		"02000000",
		"0001",
		// Two inputs without scripts.
		"02",
		outpoint,
		"00000000",
		"00",
		"fdffffff",
		outpoint,
		"01000000",
		"00",
		"fdffffff",
		// 80000 satoshi to the recipient and 29000 to the first change address of BIP-84.
		"02",
		"8038010000000000",
		"160014751e76e8199196d454941c45d1b3a323f1433bd6",
		"4871000000000000",
		"1600143e34985dca6fddc9fb369940e4c7d8e2873f529c",
	]
	.concat();
	assert!(SIGNED_BIP84.starts_with(&body));
	// Public keys published in BIP-84 for the first two receiving addresses.
	for key in [
		"01210330d54fd0dd420a6e5f8d3624f5f3482cae350f79d5f0753bf5beef9c2d91af3c",
		"012103e775fd51f0dfb8cd865d9ff1cca2a158cf651fe997fdc9fee9c1d3b5e995ea77",
	] {
		assert_eq!(SIGNED_BIP84.matches(key).count(), 1);
	}
	assert!(SIGNED_BIP84.ends_with("00000000\n"));
}

#[test]
fn signs_without_confirmation() -> io::Result<()> {
	let dir = dir("signs_without_confirmation")?;
	for (profile, signed) in [(BIP84, SIGNED_BIP84), (BIP86, SIGNED_BIP86)] {
		let run = dir.sign(profile, &["--no-confirm"], "")?;
		run.assert_ok(signed);
		assert!(run.stderr.contains("  fee: "));
		assert!(!run.stderr.contains("Type 'yes'"));
	}
	Ok(())
}

#[test]
fn warns_about_fee_limit_of_bip84() -> io::Result<()> {
	let dir = dir("warns_about_fee_limit_of_bip84")?;
	for (args, stdin) in [(&[][..], "yes\n"), (&["--no-confirm"], "")] {
		assert!(dir.sign(BIP84, args, stdin)?.stderr.contains("Warning: the fee"));
		assert!(!dir.sign(BIP86, args, stdin)?.stderr.contains("Warning"));
	}
	Ok(())
}

#[test]
fn cancels_without_consent() -> io::Result<()> {
	let dir = dir("cancels_without_consent")?;
	for profile in [BIP84, BIP86] {
		for answer in ["no\n", "\n", ""] {
			dir.sign(profile, &[], answer)?.assert_fails(4, "cancelled");
		}
	}
	Ok(())
}

#[test]
fn policy_refuses() -> io::Result<()> {
	let dir = dir("policy_refuses")?;
	// Without the mnemonic file, these refusals show that the policy is checked first.
	fs::remove_file(dir.0.join("mnemonic"))?;
	for (from, to, message) in [
		("max-inputs = 10", "max-inputs = 1", "too many inputs"),
		("max-outputs = 2", "max-outputs = 1", "too many outputs"),
		("max-fee-sat = 2000", "max-fee-sat = 999", "fee above limit"),
		(RECIPIENT, "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu", "recipient not allowed"),
		("max-amount-sat = 100000", "max-amount-sat = 79999", "amount above limit"),
	] {
		dir.write("policy", &POLICY.replace(from, to))?;
		dir.assert_refused(3, message)?;
	}

	dir.write("policy", POLICY)?;
	for (from, to, message) in [
		("1e1f:1", "1e1f:0", "duplicate input"),
		("change = 0 ", "change = 21 ", "change index above limit"),
	] {
		dir.write("tx", &TX.replace(from, to))?;
		dir.assert_refused(3, message)?;
	}

	dir.write("tx", TX)?;
	dir.write("policy", &POLICY.replace(RECIPIENT, "any"))?;
	for profile in [BIP84, BIP86] {
		let run = dir.sign(profile, &["--no-confirm"], "")?;
		run.assert_fails(3, "requires a list of recipients");
	}
	Ok(())
}

#[test]
fn policy_accepts_exact_limits() -> io::Result<()> {
	let dir = dir("policy_accepts_exact_limits")?;
	let policy = POLICY
		.replace("= 100000", "= 80000")
		.replace("= 2000", "= 1000")
		.replace("inputs = 10", "inputs = 2")
		.replace("index = 20", "index = 0");
	dir.write("policy", &policy)?;
	dir.sign(BIP86, &["--no-confirm"], "")?.assert_ok(SIGNED_BIP86);
	Ok(())
}

#[test]
fn derives_change_and_keeps_output_order() -> io::Result<()> {
	let dir = dir("derives_change_and_keeps_output_order")?;
	dir.write(
		"tx",
		&format!(
			"change = 7 29000\noutput = {RECIPIENT} 80000\ninput = {}:3 110000 change/5\n",
			"ab".repeat(32)
		),
	)?;
	for (profile, purpose) in [(BIP84, 84), (BIP86, 86)] {
		let address = dir.address(profile, &["--change", "--index", "7"])?.stdout;
		let run = dir.sign(profile, &["--no-confirm"], "")?;
		assert_eq!(run.code, Some(0), "{}", run.stderr);
		let change = format!(
			"  change:  {} 0.00029 BTC (29000 sat) m/{purpose}'/0'/0'/1/7\n  output:  ",
			address.trim()
		);
		assert!(run.stderr.contains(&change), "missing {change:?} in {}", run.stderr);
		assert!(run.stderr.contains(&format!("m/{purpose}'/0'/0'/1/5\n")));

		// Amounts in the signed transaction: change first, as in the file.
		let outputs = run.stdout.split_once("fdffffff02").map(|(_, outputs)| outputs);
		let outputs = outputs.unwrap_or_default();
		assert!(outputs.starts_with("4871000000000000"), "{}", run.stdout);
		let payment = "8038010000000000160014751e76e8199196d454941c45d1b3a323f1433bd6";
		assert!(outputs.contains(payment), "{}", run.stdout);

		// The same change address given as a recipient has the same script in the transaction.
		let script = |signed: &str| {
			let (_, outputs) = signed.split_once("fdffffff02")?;
			Some(outputs.split_once(payment)?.0.to_owned())
		};
		let tx = fs::read_to_string(dir.0.join("tx"))?;
		dir.write("tx", &tx.replace("change = 7", &format!("output = {}", address.trim())))?;
		dir.write("policy", &POLICY.replace(RECIPIENT, "any").replace("100000", "200000"))?;
		let explicit = dir.sign(profile, &[], "yes\n")?;
		assert_eq!(explicit.code, Some(0), "{}", explicit.stderr);
		assert!(script(&run.stdout).is_some());
		assert_eq!(script(&run.stdout), script(&explicit.stdout));
		dir.write("tx", &tx)?;
		dir.write("policy", POLICY)?;
	}
	Ok(())
}

#[test]
fn rejects_malformed_transaction() -> io::Result<()> {
	let dir = dir("rejects_malformed_transaction")?;
	// Without the mnemonic file, these errors show that the transaction is checked first.
	fs::remove_file(dir.0.join("mnemonic"))?;
	let input = "line 1: 'input'";
	for (from, to, message) in [
		("0001", "01", input),
		("0001", "000001", input),
		("0001", "zz01", input),
		(":0 ", " ", input),
		(":0 ", ":4294967296 ", input),
		(" 60000 ", " ", input),
		(" 60000 ", "  60000 ", input),
		(" 60000 ", " 0.0006 ", input),
		(" 60000 ", " 2100000000000001 ", input),
		("receive/0", "receive", input),
		("receive/0", "external/0", input),
		("receive/0", "receive/2147483648", input),
		("receive/0", "receive/0 x", input),
		// P2WPKH testnet address from the examples in BIP-173.
		(RECIPIENT, "tb1qw508d6qejxtdg4y5r3zarvary0c5xw7kxpjzsx", "line 3: 'output': unsupported"),
		("8f3t4", "8f3t5", "line 3: 'output': invalid checksum"),
		(" 80000", "", "line 3: 'output'"),
		("change = 0 ", "change = 2147483648 ", "line 4: 'change'"),
		("change = 0 ", "change = bc1q8c6fshw2dlwun7ekn9qwf37cu2rn755upcp6el ", "line 4: 'change'"),
		("change = 0 29000\n", "change = 0 29000\nfee = 1\n", "line 5: unknown key"),
		(" 80000", " 81001", "the outputs exceed the inputs"),
		(" 60000 ", " 2100000000000000 ", "a sum exceeds 21 million BTC"),
	] {
		dir.write("tx", &TX.replacen(from, to, 1))?;
		dir.assert_refused(1, message)?;
	}

	for (prefixes, message) in
		[(&["input"][..], "missing key 'input'"), (&["output", "change"], "missing key 'output'")]
	{
		let kept = |line: &&str| !prefixes.iter().any(|prefix| line.starts_with(prefix));
		dir.write("tx", &TX.split_inclusive('\n').filter(kept).collect::<String>())?;
		dir.assert_refused(1, message)?;
	}
	Ok(())
}

#[test]
fn rejects_incomplete_policy() -> io::Result<()> {
	let dir = dir("rejects_incomplete_policy")?;
	for line in POLICY.split_inclusive('\n') {
		let key = line.split(' ').next().unwrap_or_default();
		dir.write("policy", &POLICY.replace(line, ""))?;
		dir.assert_refused(1, &format!("missing key '{key}'"))?;
	}
	dir.write("policy", &format!("{POLICY}max-fee-sat = 1\n"))?;
	dir.assert_refused(1, "line 7: repeated key 'max-fee-sat'")?;
	dir.write("policy", &format!("{POLICY}max-fee-wei = 1\n"))?;
	dir.assert_refused(1, "line 7: unknown key")?;
	dir.write("policy", &format!("{POLICY}recipient = any\n"))?;
	dir.assert_refused(1, "line 7: 'recipient = any' cannot be combined")
}

#[test]
fn misplaced_mnemonic_is_not_repeated() -> io::Result<()> {
	let dir = dir("misplaced_mnemonic_is_not_repeated")?;
	// `Dir::run` checks the output for the words.
	dir.address(MNEMONIC, &[])?.assert_fails(2, "--profile must be");
	dir.write("tx", MNEMONIC)?;
	dir.assert_refused(1, "--tx file: line 1")?;
	dir.write("tx", &format!("input = {MNEMONIC}"))?;
	dir.assert_refused(1, "--tx file: line 1")?;
	dir.write("tx", TX)?;
	dir.write("mnemonic", &MNEMONIC.replace("about", "abandon"))?;
	dir.assert_refused(1, "mnemonic: invalid checksum")
}
