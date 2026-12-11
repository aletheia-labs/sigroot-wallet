//! Ethereum commands, using the wallet profile `eth-bip44-v1`.

use std::io::{BufRead, Write};

use sigroot_eth::{
	AccessList, Address, Calls, ChainId, Eip1559Tx, Payload, Policy, Signer, SigningKey,
	Transaction, U256,
	hd::{self, Mnemonic},
};

use crate::amount::Wei;
use crate::args::{self, Account, EthSignOptions};
use crate::consent;
use crate::error::Error;
use crate::fields::{FieldError, Fields, RECIPIENT, recipients};
use crate::hex::Hex;
use crate::input::read_file;
use crate::wallet::read_source;

/// Gas used by a transfer without call data; a lower limit makes the transaction invalid.
const MIN_GAS_LIMIT: u64 = 21_000;

const CHAIN: &str = "chain";
const NONCE: &str = "nonce";
const TO: &str = "to";
const VALUE: &str = "value-wei";
const MAX_FEE_PER_GAS: &str = "max-fee-per-gas-wei";
const MAX_PRIORITY_FEE_PER_GAS: &str = "max-priority-fee-per-gas-wei";
const GAS_LIMIT: &str = "gas-limit";

const MAX_VALUE: &str = "max-value-wei";
const MAX_FEE: &str = "max-fee-wei";

/// Returns the address of an account.
pub(crate) fn address(account: &Account) -> Result<String, Error> {
	Ok(format!("{}\n", signing_key(account)?.address()))
}

/// Returns the name of the wallet profile and the first address.
pub(crate) fn first_address(mnemonic: &Mnemonic) -> Result<(&'static str, Address), Error> {
	Ok((hd::PROFILE, derive(mnemonic, 0)?.address()))
}

/// Returns the signed transaction in hex, after the policy check and the user's consent.
pub(crate) fn sign(
	options: &EthSignOptions,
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
	consent::obtain(&preview, options.confirm, stdin, stderr)?;
	sign_verified(&tx, &key).map_err(Error::Crypto)
}

fn signing_key(account: &Account) -> Result<SigningKey, Error> {
	derive(&read_source(&account.source)?, account.index)
}

fn derive(mnemonic: &Mnemonic, index: u32) -> Result<SigningKey, Error> {
	hd::derive_from_mnemonic(mnemonic, "", index).map_err(Error::Mnemonic)
}

fn sign_verified(tx: &Eip1559Tx<'_>, key: &SigningKey) -> Result<String, sigroot_eth::Error> {
	let payload = Payload::Eip1559(tx);
	let signature = key.sign(payload)?;
	key.public_key().verify(payload, &signature)?;

	let mut encoded = vec![0; tx.signed_len(&signature)?];
	tx.encode_signed(&signature, &mut encoded)?;
	Ok(format!("0x{}\n", Hex(&encoded)))
}

fn preview(transfer: &Transfer, tx: &Eip1559Tx<'_>, from: &Address) -> Result<String, Error> {
	let max_fee = tx.max_fee().ok_or(Error::EthPolicy(sigroot_eth::Violation::Fee))?;
	Ok(format!(
		"Ethereum transfer\n  chain:   {}\n  nonce:   {}\n  from:    {from}\n  to:      {}\n  value:   {}\n  max fee: {}\n",
		transfer.chain.get(),
		transfer.nonce,
		transfer.to,
		Wei(transfer.value),
		Wei(max_fee),
	))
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
		Ok(Self {
			chain: chain(&fields)?,
			recipients: recipients(&fields, Address::parse)?,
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
		.map_err(Error::EthPolicy)
	}
}

fn chain(fields: &Fields<'_>) -> Result<ChainId, FieldError> {
	let field = fields.get(CHAIN)?;
	let id = field.number()?;
	field.parse(|_| ChainId::new(id))
}
