//! Bitcoin commands, using the wallet profiles `btc-bip84-v1` and `btc-bip86-v1`, account 0.

use std::fmt::{self, Write as _};
use std::io::{BufRead, Write};

use sigroot_btc::hd::{Bip84Account, Bip86Account, Mnemonic};
use sigroot_btc::{
	Address, Input, MAX_MONEY, Output, Policy, SignError, Signer, Transaction, Witness,
};

use crate::amount::Sat;
use crate::args::{self, BtcAddressOptions, BtcSignOptions, MAX_INDEX, Profile};
use crate::consent;
use crate::error::Error;
use crate::fields::{Field, FieldError, Fields, RECIPIENT, recipients};
use crate::hex::{Hex, parse_hash};
use crate::input::read_file;
use crate::wallet::read_source;

const VERSION: u32 = 2;
const LOCK_TIME: u32 = 0;
/// Signals that the transaction can be replaced (BIP-125) and sets no relative lock time.
const SEQUENCE: u32 = 0xffff_fffd;

const INPUT: &str = "input";
const OUTPUT: &str = "output";
const CHANGE: &str = "change";

const MAX_AMOUNT: &str = "max-amount-sat";
const MAX_FEE: &str = "max-fee-sat";
const MAX_INPUTS: &str = "max-inputs";
const MAX_OUTPUTS: &str = "max-outputs";
const MAX_CHANGE_INDEX: &str = "max-change-index";

const BIP84_WARNING: &str = "\
Warning: the fee is calculated from the input amounts in the transaction file. With btc-bip84-v1,
a signature covers only the amount of its own input, so the fee limit holds only if all input
amounts are true.
";

/// Returns an address of the account.
pub(crate) fn address(options: &BtcAddressOptions) -> Result<String, Error> {
	let account = Account::derive(&read_source(&options.source)?, options.profile)?;
	let address = account.address(options.change, options.index).map_err(Error::Crypto)?;
	Ok(format!("{address}\n"))
}

/// Returns the first receiving address of a wallet profile.
pub(crate) fn first_address(mnemonic: &Mnemonic, profile: Profile) -> Result<Address, Error> {
	Account::derive(mnemonic, profile)?.address(false, 0).map_err(Error::Crypto)
}

/// Returns the signed transaction in hex, after the policy check and the user's consent.
pub(crate) fn sign(
	options: &BtcSignOptions,
	stdin: &mut impl BufRead,
	stderr: &mut impl Write,
) -> Result<String, Error> {
	let payment = read_file(&options.tx, args::TX, Payment::parse)?;
	let limits = read_file(&options.policy, args::POLICY, Limits::parse)?;
	payment.check(&limits)?;
	if !options.confirm && limits.recipients.is_none() {
		return Err(Error::OpenPolicy);
	}

	// The mnemonic is read only for a transaction that the policy allows.
	let account = Account::derive(&read_source(&options.source)?, options.profile)?;
	let outputs = payment.outputs(|index| account.address(true, index)).map_err(Error::Crypto)?;
	let tx = payment.transaction(&outputs)?;
	let preview = preview(&tx, options.profile)?;
	consent::obtain(&preview, options.confirm, stdin, stderr)?;

	// The signer checks the policy again, now with the derived change addresses.
	let mut witnesses = vec![Witness::Empty; tx.inputs().len()];
	account.sign(&tx, &limits.policy(), &mut witnesses)?;
	let mut encoded = vec![0; tx.signed_len(&witnesses).map_err(Error::Crypto)?];
	tx.encode_signed(&witnesses, &mut encoded).map_err(Error::Crypto)?;
	Ok(format!("{}\n", Hex(&encoded)))
}

/// Account 0 of a wallet profile.
enum Account {
	Bip84(Bip84Account),
	Bip86(Bip86Account),
}

impl Account {
	fn derive(mnemonic: &Mnemonic, profile: Profile) -> Result<Self, Error> {
		match profile {
			Profile::Bip84 => Bip84Account::from_mnemonic(mnemonic, "", 0).map(Self::Bip84),
			Profile::Bip86 => Bip86Account::from_mnemonic(mnemonic, "", 0).map(Self::Bip86),
		}
		.map_err(Error::Mnemonic)
	}

	fn address(&self, change: bool, index: u32) -> Result<Address, sigroot_btc::Error> {
		match self {
			Self::Bip84(account) => account.address(change, index),
			Self::Bip86(account) => account.address(change, index),
		}
	}

	fn sign(
		&self,
		tx: &Transaction<'_>,
		policy: &Policy<'_>,
		witnesses: &mut [Witness],
	) -> Result<(), SignError> {
		match self {
			Self::Bip84(account) => account.sign(tx, policy, witnesses),
			Self::Bip86(account) => account.sign(tx, policy, witnesses),
		}
	}
}

/// Derivation path of a key in account 0.
struct KeyPath {
	profile: Profile,
	change: bool,
	index: u32,
}

impl fmt::Display for KeyPath {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		let purpose = match self.profile {
			Profile::Bip84 => 84,
			Profile::Bip86 => 86,
		};
		write!(f, "m/{purpose}'/0'/0'/{}/{}", u8::from(self.change), self.index)
	}
}

/// Transaction identifier in the byte order that wallets and block explorers display.
fn display_txid(mut txid: [u8; 32]) -> String {
	txid.reverse();
	Hex(&txid).to_string()
}

fn preview(tx: &Transaction<'_>, profile: Profile) -> Result<String, Error> {
	let txid = display_txid(tx.txid().map_err(Error::Crypto)?);
	let mut text =
		format!("Bitcoin transaction\n  profile: {}\n  txid:    {txid}\n", profile.name());
	write_details(&mut text, tx, profile)
		.map_err(|_| Error::Crypto(sigroot_btc::Error::InvalidEncoding))?;
	Ok(text)
}

fn write_details(text: &mut String, tx: &Transaction<'_>, profile: Profile) -> fmt::Result {
	for input in tx.inputs() {
		let path = KeyPath { profile, change: input.change, index: input.index };
		let txid = display_txid(input.txid);
		writeln!(text, "  input:   {txid}:{} {} {path}", input.vout, Sat(input.amount))?;
	}
	for output in tx.outputs() {
		let amount = Sat(output.amount);
		match output.change {
			None => writeln!(text, "  output:  {} {amount}", output.address)?,
			Some(index) => {
				let path = KeyPath { profile, change: true, index };
				writeln!(text, "  change:  {} {amount} {path}", output.address)?;
			},
		}
	}
	// `Transaction` guarantees that the sum of all outputs is at most `MAX_MONEY`.
	let payments = tx.outputs().iter().filter(|output| output.change.is_none());
	let sent = payments.map(|output| output.amount).sum();
	writeln!(text, "  sent:    {}\n  fee:     {}", Sat(sent), Sat(tx.fee()))?;
	if profile == Profile::Bip84 {
		text.write_str(BIP84_WARNING)?;
	}
	Ok(())
}

/// Where an output sends coins. The address of change is derived, never given.
#[derive(Clone, Copy, Debug)]
enum Target {
	Recipient(Address),
	Change(u32),
}

/// Transaction, as described by a transaction file.
#[derive(Debug)]
struct Payment {
	inputs: Vec<Input>,
	/// Targets and amounts, in the order of the file.
	outputs: Vec<(Target, u64)>,
}

impl Payment {
	fn parse(text: &str) -> Result<Self, FieldError> {
		let fields = Fields::parse(text, &[], &[INPUT, OUTPUT, CHANGE])?;
		let mut payment = Self { inputs: Vec::new(), outputs: Vec::new() };
		for field in fields.iter() {
			match field.key {
				INPUT => payment.inputs.push(input(&field)?),
				OUTPUT => {
					let [address, sat] = field.parts()?;
					let target = Target::Recipient(address.parse(Address::parse)?);
					payment.outputs.push((target, amount(&sat)?));
				},
				_ => {
					let [index, sat] = field.parts()?;
					let target = Target::Change(index.number_up_to(MAX_INDEX)?);
					payment.outputs.push((target, amount(&sat)?));
				},
			}
		}
		if payment.inputs.is_empty() {
			return Err(FieldError::Missing { key: INPUT });
		}
		if payment.outputs.is_empty() {
			return Err(FieldError::Missing { key: OUTPUT });
		}
		Ok(payment)
	}

	fn outputs(
		&self,
		change_address: impl Fn(u32) -> Result<Address, sigroot_btc::Error>,
	) -> Result<Vec<Output>, sigroot_btc::Error> {
		let output = |&(target, amount): &(Target, u64)| {
			Ok(match target {
				Target::Recipient(address) => Output { address, amount, change: None },
				Target::Change(index) => {
					Output { address: change_address(index)?, amount, change: Some(index) }
				},
			})
		};
		self.outputs.iter().map(output).collect()
	}

	fn transaction<'a>(&'a self, outputs: &'a [Output]) -> Result<Transaction<'a>, Error> {
		Transaction::new(VERSION, LOCK_TIME, &self.inputs, outputs).map_err(|_| Error::Amounts)
	}

	/// Checks amounts and the policy without the account's keys.
	///
	/// A fixed address stands in for change. No rule depends on it except the one that change
	/// belongs to the account, which holds because the real address is derived from the account.
	fn check(&self, limits: &Limits) -> Result<(), Error> {
		let stand_in = |_| Ok(Address::P2wpkh([0; 20]));
		let outputs = self.outputs(stand_in).map_err(Error::Crypto)?;
		let tx = self.transaction(&outputs)?;
		Ok(limits.policy().check(&tx, stand_in)?)
	}
}

/// Parses `TXID:VOUT AMOUNT BRANCH/INDEX`.
fn input(field: &Field<'_>) -> Result<Input, FieldError> {
	let [coin, sat, key] = field.parts()?;
	let [txid, vout] = coin.split(':')?;
	let [branch, index] = key.split('/')?;
	let mut txid =
		txid.parse(|text| parse_hash(text).ok_or(sigroot_btc::Error::InvalidEncoding))?;
	// The file has the displayed byte order; the encoding uses the reverse.
	txid.reverse();
	Ok(Input {
		txid,
		vout: vout.number()?,
		amount: amount(&sat)?,
		sequence: SEQUENCE,
		change: branch.parse(|text| match text {
			"receive" => Ok(false),
			"change" => Ok(true),
			_ => Err(sigroot_btc::Error::InvalidEncoding),
		})?,
		index: index.number_up_to(MAX_INDEX)?,
	})
}

fn amount(field: &Field<'_>) -> Result<u64, FieldError> {
	field.number_up_to(MAX_MONEY)
}

/// Limits set by a policy file. `recipients` is `None` only for an explicit `any`.
#[derive(Debug)]
struct Limits {
	recipients: Option<Vec<Address>>,
	max_amount: u64,
	max_fee: u64,
	max_inputs: usize,
	max_outputs: usize,
	max_change_index: u32,
}

impl Limits {
	fn parse(text: &str) -> Result<Self, FieldError> {
		let keys = [MAX_AMOUNT, MAX_FEE, MAX_INPUTS, MAX_OUTPUTS, MAX_CHANGE_INDEX];
		let fields = Fields::parse(text, &keys, &[RECIPIENT])?;
		Ok(Self {
			recipients: recipients(&fields, Address::parse)?,
			max_amount: fields.get(MAX_AMOUNT)?.number()?,
			max_fee: fields.get(MAX_FEE)?.number()?,
			max_inputs: fields.get(MAX_INPUTS)?.number()?,
			max_outputs: fields.get(MAX_OUTPUTS)?.number()?,
			max_change_index: fields.get(MAX_CHANGE_INDEX)?.number()?,
		})
	}

	fn policy(&self) -> Policy<'_> {
		Policy {
			recipients: self.recipients.as_deref(),
			max_amount: self.max_amount,
			max_fee: self.max_fee,
			max_inputs: self.max_inputs,
			max_outputs: self.max_outputs,
			max_change_index: self.max_change_index,
		}
	}
}
