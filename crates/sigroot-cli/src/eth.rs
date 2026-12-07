//! Ethereum commands, using the wallet profile `eth-bip44-v1`.

use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufRead, Read, Write};
use std::path::Path;

use sigroot_eth::{
	AccessList, Address, Calls, ChainId, Eip1559Tx, OsEntropy, Payload, Policy, Signer, SigningKey,
	Transaction, U256, hd,
};
use zeroize::Zeroizing;

use crate::amount::Wei;
use crate::args::{self, Account, SignOptions};
use crate::error::Error;
use crate::fields::{FieldError, Fields};
use crate::input::read_text;
use crate::secret::{read_mnemonic, write_mnemonic};

/// Size of the read buffer for transaction and policy files.
const BUFFER_LEN: usize = 16 * 1024;

/// Gas used by a transfer without call data; a lower limit makes the transaction invalid.
const MIN_GAS_LIMIT: u64 = 21_000;

const CHAIN: &str = "chain";
const NONCE: &str = "nonce";
const TO: &str = "to";
const VALUE: &str = "value-wei";
const MAX_FEE_PER_GAS: &str = "max-fee-per-gas-wei";
const MAX_PRIORITY_FEE_PER_GAS: &str = "max-priority-fee-per-gas-wei";
const GAS_LIMIT: &str = "gas-limit";

const RECIPIENT: &str = "recipient";
const MAX_VALUE: &str = "max-value-wei";
const MAX_FEE: &str = "max-fee-wei";
const ANY: &str = "any";

/// Creates a mnemonic file and returns the first address.
pub(crate) fn new(out: &Path) -> Result<String, Error> {
	let mnemonic = hd::generate_mnemonic(&mut OsEntropy).map_err(Error::Crypto)?;
	let key = hd::derive_from_mnemonic(&mnemonic, "", 0).map_err(Error::Crypto)?;
	write_mnemonic(out, &mnemonic)?;
	Ok(format!("{}\n", key.address()))
}

/// Returns the address of an account.
pub(crate) fn address(account: &Account) -> Result<String, Error> {
	Ok(format!("{}\n", signing_key(account)?.address()))
}

/// Returns the signed transaction in hex, after the policy check and the user's consent.
pub(crate) fn sign(
	options: &SignOptions,
	stdin: &mut impl BufRead,
	stderr: &mut impl Write,
) -> Result<String, Error> {
	let transfer = read_file(&options.tx, args::TX, Transfer::parse)?;
	let limits = read_file(&options.policy, args::POLICY, Limits::parse)?;
	let tx = transfer.to_tx();
	limits.check(&tx)?;
	if !options.confirm && limits.recipients.is_none() {
		return Err(Error::OpenPolicy);
	}

	// The mnemonic is read only for a transaction that the policy allows.
	let key = signing_key(&options.account)?;
	let preview = preview(&transfer, &tx, &key.address())?;
	stderr.write_all(preview.as_bytes()).map_err(Error::Prompt)?;
	if options.confirm {
		confirm(stdin, stderr)?;
	}
	sign_verified(&tx, &key).map_err(Error::Crypto)
}

fn signing_key(account: &Account) -> Result<SigningKey, Error> {
	let mnemonic = read_mnemonic(&account.mnemonic_file)?;
	hd::derive_from_mnemonic(&mnemonic, "", account.index).map_err(Error::Mnemonic)
}

fn sign_verified(tx: &Eip1559Tx<'_>, key: &SigningKey) -> Result<String, sigroot_eth::Error> {
	let payload = Payload::Eip1559(tx);
	let signature = key.sign(payload)?;
	key.public_key().verify(payload, &signature)?;

	let mut encoded = vec![0; tx.signed_len(&signature)?];
	tx.encode_signed(&signature, &mut encoded)?;
	let mut hex = String::from("0x");
	for byte in encoded {
		write!(hex, "{byte:02x}").map_err(|_| sigroot_eth::Error::InvalidEncoding)?;
	}
	hex.push('\n');
	Ok(hex)
}

fn preview(transfer: &Transfer, tx: &Eip1559Tx<'_>, from: &Address) -> Result<String, Error> {
	let max_fee = tx.max_fee().ok_or(Error::Policy(sigroot_eth::Violation::Fee))?;
	Ok(format!(
		"Ethereum transfer\n  chain:   {}\n  nonce:   {}\n  from:    {from}\n  to:      {}\n  value:   {}\n  max fee: {}\n",
		transfer.chain.get(),
		transfer.nonce,
		transfer.to,
		Wei(transfer.value),
		Wei(max_fee),
	))
}

/// Asks for consent, which is a line with exactly `yes`.
fn confirm(stdin: &mut impl BufRead, stderr: &mut impl Write) -> Result<(), Error> {
	writeln!(stderr, "Type 'yes' to sign, anything else to cancel:")
		.and_then(|()| stderr.flush())
		.map_err(Error::Prompt)?;
	// One byte more than `yes` and a line break, so that a longer line does not match.
	let mut answer = Vec::new();
	stdin.take(5).read_until(b'\n', &mut answer).map_err(Error::Input)?;
	match answer.as_slice() {
		b"yes" | b"yes\n" => Ok(()),
		_ => Err(Error::Cancelled),
	}
}

/// Reads and parses a transaction or policy file.
///
/// The buffer is cleared as well, in case the file is a mnemonic given by mistake.
fn read_file<T>(
	path: &Path,
	option: &'static str,
	parse: impl FnOnce(&str) -> Result<T, FieldError>,
) -> Result<T, Error> {
	let mut file = File::open(path).map_err(|source| Error::File { option, source })?;
	let mut buf = Zeroizing::new([0; BUFFER_LEN]);
	let text = read_text(&mut file, buf.as_mut_slice(), option)?;
	parse(text).map_err(|source| Error::Field { option, source })
}

/// Plain EIP-1559 value transfer, as described by a transaction file.
#[derive(Debug)]
struct Transfer {
	chain: ChainId,
	nonce: u64,
	to: Address,
	value: u128,
	max_fee_per_gas: u128,
	max_priority_fee_per_gas: u128,
	gas_limit: u64,
}

impl Transfer {
	fn parse(text: &str) -> Result<Self, FieldError> {
		let keys = [CHAIN, NONCE, TO, VALUE, MAX_FEE_PER_GAS, MAX_PRIORITY_FEE_PER_GAS, GAS_LIMIT];
		let fields = Fields::parse(text, &keys, &[])?;
		let transfer = Self {
			chain: chain(&fields)?,
			nonce: fields.get(NONCE)?.number()?,
			to: fields.get(TO)?.parse(Address::parse)?,
			value: fields.get(VALUE)?.number()?,
			max_fee_per_gas: fields.get(MAX_FEE_PER_GAS)?.number()?,
			max_priority_fee_per_gas: fields.get(MAX_PRIORITY_FEE_PER_GAS)?.number()?,
			gas_limit: fields.get(GAS_LIMIT)?.number()?,
		};
		if transfer.max_priority_fee_per_gas > transfer.max_fee_per_gas {
			return Err(FieldError::AboveField {
				line: fields.get(MAX_PRIORITY_FEE_PER_GAS)?.line,
				key: MAX_PRIORITY_FEE_PER_GAS,
				other: MAX_FEE_PER_GAS,
			});
		}
		if transfer.gas_limit < MIN_GAS_LIMIT {
			return Err(FieldError::BelowMinimum {
				line: fields.get(GAS_LIMIT)?.line,
				key: GAS_LIMIT,
				minimum: MIN_GAS_LIMIT,
			});
		}
		Ok(transfer)
	}

	fn to_tx(&self) -> Eip1559Tx<'static> {
		Eip1559Tx {
			chain_id: self.chain,
			nonce: self.nonce,
			max_priority_fee_per_gas: self.max_priority_fee_per_gas,
			max_fee_per_gas: self.max_fee_per_gas,
			gas_limit: self.gas_limit,
			to: Some(self.to),
			value: U256::from(self.value),
			input: &[],
			access_list: AccessList::EMPTY,
		}
	}
}

/// Limits set by a policy file. `recipients` is `None` only for an explicit `any`.
#[derive(Debug)]
struct Limits {
	chain: ChainId,
	recipients: Option<Vec<Address>>,
	max_value: u128,
	max_fee: u128,
}

impl Limits {
	fn parse(text: &str) -> Result<Self, FieldError> {
		let fields = Fields::parse(text, &[CHAIN, MAX_VALUE, MAX_FEE], &[RECIPIENT])?;
		fields.get(RECIPIENT)?;
		let any = fields.all(RECIPIENT).find(|field| field.value == ANY);
		let recipients = match any {
			Some(field) if fields.all(RECIPIENT).nth(1).is_some() => {
				return Err(FieldError::AnyWithOthers { line: field.line, key: RECIPIENT });
			},
			Some(_) => None,
			None => Some(
				fields
					.all(RECIPIENT)
					.map(|field| field.parse(Address::parse))
					.collect::<Result<_, _>>()?,
			),
		};
		Ok(Self {
			chain: chain(&fields)?,
			recipients,
			max_value: fields.get(MAX_VALUE)?.number()?,
			max_fee: fields.get(MAX_FEE)?.number()?,
		})
	}

	fn check(&self, tx: &Eip1559Tx<'_>) -> Result<(), Error> {
		Policy {
			chain_ids: &[self.chain],
			recipients: self.recipients.as_deref(),
			max_value: Some(U256::from(self.max_value)),
			max_fee: Some(self.max_fee),
			calls: Calls::Deny,
		}
		.check(tx)
		.map_err(Error::Policy)
	}
}

fn chain(fields: &Fields<'_>) -> Result<ChainId, FieldError> {
	let field = fields.get(CHAIN)?;
	let id = field.number()?;
	field.parse(|_| ChainId::new(id))
}
