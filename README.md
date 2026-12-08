# sigroot-wallet

An offline command-line wallet built on [sigroot](https://github.com/aletheia-labs/sigroot).

> **Status: pre-alpha.** Not audited, not for use with real assets.

The `sigroot` binary generates a mnemonic, derives Ethereum and Bitcoin addresses, and signs plain Ethereum transfers and Bitcoin transactions under a policy you set. It stores nothing: the mnemonic is supplied on every run. Linux and macOS are supported.

## Principles

- **No network.** The program neither downloads nor sends anything. You supply everything that comes from the network, such as nonces, fees, and coins to spend, and broadcast the signed transaction with other software.
- **Secrets stay out of sight.** Mnemonics, passphrases, passwords, and keys never appear in arguments, environment variables, standard output, standard error, or logs. Error messages never repeat argument values, paths, or file contents, so a secret supplied in the wrong place is not printed.
- **No signature without a policy and consent.** The policy comes from you and is never derived from the transaction. After a refusal or a cancellation, nothing is written to standard output.
- **Every dependency is justified.** See [Dependencies](#dependencies).

## Commands

```text
sigroot new         --out FILE
sigroot eth address --mnemonic-file FILE [--index N]
sigroot eth sign    --mnemonic-file FILE --tx FILE --policy FILE [--index N] [--no-confirm]
sigroot btc address --mnemonic-file FILE --profile PROFILE [--change] [--index N]
sigroot btc sign    --mnemonic-file FILE --profile PROFILE --tx FILE --policy FILE [--no-confirm]
```

- `new` writes a 24-word mnemonic to a new file and prints nothing. The same mnemonic works for both chains.
- `eth address` prints an address with its EIP-55 checksum, and `btc address` a mainnet address. `--change` selects the change branch.
- `eth sign` and `btc sign` print the signed transaction as one line of hex, with `0x` for Ethereum and without it for Bitcoin. The preview, the question, and errors go to standard error.

Keys follow the wallet profiles of sigroot. `N` is 0 by default.

| Profile | Keys | Addresses |
| --- | --- | --- |
| `eth-bip44-v1` | `m/44'/60'/0'/0/N` | Ethereum |
| `btc-bip84-v1` | `m/84'/0'/0'/{0,1}/N` | P2WPKH, `bc1q…` |
| `btc-bip86-v1` | `m/86'/0'/0'/{0,1}/N` | Taproot, `bc1p…` |

Prefer `btc-bip86-v1` for new Bitcoin wallets: with `btc-bip84-v1` the [fee limit is weaker](#fee-limit-of-btc-bip84-v1).

| Exit code | Meaning |
| --- | --- |
| `0` | Success |
| `1` | Failure of a file, a format, a mnemonic, cryptography, or output |
| `2` | Invalid arguments |
| `3` | Refused by the policy |
| `4` | Not confirmed |

## File formats

A file has one `key = value` per line, with single spaces around `=`. Every key is required unless stated otherwise. Unknown keys, repeated single keys, blank lines, and comments are errors. Amounts are whole decimal numbers in the smallest unit: wei or satoshi. A file must be smaller than 16 KiB.

In a policy, repeat `recipient` to allow several addresses, or write `recipient = any` to allow every address.

### Ethereum transaction

```text
chain = 1
nonce = 0
to = 0x3535353535353535353535353535353535353535
value-wei = 1000000000000000000
max-fee-per-gas-wei = 20000000000
max-priority-fee-per-gas-wei = 1000000000
gas-limit = 21000
```

`max-priority-fee-per-gas-wei` must not exceed `max-fee-per-gas-wei`, and `gas-limit` must be at least 21000. The network would reject any other transfer.

### Ethereum policy

```text
chain = 1
recipient = 0x3535353535353535353535353535353535353535
max-value-wei = 2000000000000000000
max-fee-wei = 500000000000000
```

`max-fee-wei` limits the total fee, which is the gas limit times `max-fee-per-gas-wei`. Addresses in both files need a valid EIP-55 checksum.

### Bitcoin transaction

```text
input = 000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f:0 60000 receive/0
input = 000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f:1 50000 receive/1
output = bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 80000
change = 0 29000
```

- `input = TXID:VOUT AMOUNT BRANCH/INDEX` is a coin to spend: the transaction that created it, as wallets and block explorers display it, the output number, the amount, and the key that owns the coin, on the `receive` or `change` branch.
- `output = ADDRESS AMOUNT` is a payment to a mainnet address.
- `change = INDEX AMOUNT` returns coins to your account, at an index on the change branch. The program derives the address; it cannot be given.

At least one `input` and one `output` or `change` are required. Outputs keep the order of their lines. What the outputs leave of the inputs is the fee.

### Bitcoin policy

```text
recipient = bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4
max-amount-sat = 100000
max-fee-sat = 2000
max-inputs = 10
max-outputs = 2
max-change-index = 20
```

`max-amount-sat` limits the sum of all outputs except change, and `max-outputs` counts change too. Set `max-change-index` slightly above the last index you used: wallets that scan addresses in order do not find change far beyond it.

## Offline signing sessions

These sessions use public test mnemonics. Never send funds to their addresses.

### Ethereum

Build the program and create the input files in a new directory, here inside `target`, which Git ignores:

```sh
cargo build --release --locked
mkdir target/session
cd target/session
(umask 077 && echo "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art" > mnemonic.txt)
cat > policy.txt <<'EOF'
chain = 1
recipient = 0x3535353535353535353535353535353535353535
max-value-wei = 2000000000000000000
max-fee-wei = 500000000000000
EOF
cat > tx.txt <<'EOF'
chain = 1
nonce = 0
to = 0x3535353535353535353535353535353535353535
value-wei = 1000000000000000000
max-fee-per-gas-wei = 20000000000
max-priority-fee-per-gas-wei = 1000000000
gas-limit = 21000
EOF
```

For a wallet of your own, create the mnemonic with `../release/sigroot new --out mnemonic.txt` instead. Do not type a real mnemonic into a shell command: it would stay in the shell history.

Check the address:

```sh
../release/sigroot eth address --mnemonic-file mnemonic.txt
```

```text
0xF278cF59F82eDcf871d630F28EcC8056f25C1cdb
```

Sign, and answer `yes` after checking the preview:

```sh
../release/sigroot eth sign --mnemonic-file mnemonic.txt --tx tx.txt --policy policy.txt > signed.txt
```

```text
Ethereum transfer
  chain:   1
  nonce:   0
  from:    0xF278cF59F82eDcf871d630F28EcC8056f25C1cdb
  to:      0x3535353535353535353535353535353535353535
  value:   1 ETH (1000000000000000000 wei)
  max fee: 0.00042 ETH (420000000000000 wei)
Type 'yes' to sign, anything else to cancel:
yes
```

`signed.txt` now holds the transaction to broadcast:

```text
0x02f8730180843b9aca008504a817c800825208943535353535353535353535353535353535353535880de0b6b3a764000080c001a01d6f45d00b3ef0c3aa402959b99d9d9e85014867612587f50b83b9fbcc899061a011b4a457caf778d37491a9c68d2ada56920503eb4ef8a654947daccac2cac1e4
```

### Bitcoin

This session spends two coins that do not exist, with the mnemonic of the BIP-86 test vectors. Start again in the root of the repository:

```sh
cargo build --release --locked
mkdir target/btc-session
cd target/btc-session
(umask 077 && echo "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about" > mnemonic.txt)
cat > policy.txt <<'EOF'
recipient = bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4
max-amount-sat = 100000
max-fee-sat = 2000
max-inputs = 10
max-outputs = 2
max-change-index = 20
EOF
cat > tx.txt <<'EOF'
input = 000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f:0 60000 receive/0
input = 000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f:1 50000 receive/1
output = bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 80000
change = 0 29000
EOF
```

Check the address that holds the first coin:

```sh
../release/sigroot btc address --mnemonic-file mnemonic.txt --profile btc-bip86-v1
```

```text
bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr
```

Sign, and answer `yes` after checking the preview:

```sh
../release/sigroot btc sign --mnemonic-file mnemonic.txt --profile btc-bip86-v1 --tx tx.txt --policy policy.txt > signed.txt
```

```text
Bitcoin transaction
  profile: btc-bip86-v1
  txid:    844705d92f74e7732918b745e00ea6929e56bff692886e538698f58ab245adb1
  input:   000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f:0 0.0006 BTC (60000 sat) m/86'/0'/0'/0/0
  input:   000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f:1 0.0005 BTC (50000 sat) m/86'/0'/0'/0/1
  output:  bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4 0.0008 BTC (80000 sat)
  change:  bc1p3qkhfews2uk44qtvauqyr2ttdsw7svhkl9nkm9s9c3x4ax5h60wqwruhk7 0.00029 BTC (29000 sat) m/86'/0'/0'/1/0
  sent:    0.0008 BTC (80000 sat)
  fee:     0.00001 BTC (1000 sat)
Type 'yes' to sign, anything else to cancel:
yes
```

`signed.txt` now holds the transaction to broadcast:

```text
020000000001021f1e1d1c1b1a191817161514131211100f0e0d0c0b0a090807060504030201000000000000fdffffff1f1e1d1c1b1a191817161514131211100f0e0d0c0b0a090807060504030201000100000000fdffffff028038010000000000160014751e76e8199196d454941c45d1b3a323f1433bd64871000000000000225120882d74e5d0572d5a816cef0041a96b6c1de832f6f9676d9605c44d5e9a97d3dc0140e63d066346caac0024650f997a0f8bc4670dc7435dbb50d2864fa5bf0ff1a8fe46e672df61d7817edd4c9f023adeb22c6f0121fd7a887d4121e31c1be040a11b014048b280e875590dfe5c66e531d028215ea03fca17405b22ef8834c169806429dcc9d6001aaad98b1f194cd47ac6ff6106f4e8058468b0ce1b20aa70eb89d0138600000000
```

## Bitcoin limitations

### Fee limit of `btc-bip84-v1`

The fee is calculated from the input amounts in the transaction file. With `btc-bip84-v1`, a signature covers only the amount of its own input. Someone who supplies false amounts and gets the same transaction signed twice can combine the signatures into a valid transaction with a higher fee than the preview and the policy showed. The fee limit therefore holds only if the input amounts are true, and the program prints a warning with every preview, also with `--no-confirm`. Confirmation does not help, because the preview shows the same false amounts.

With `btc-bip86-v1`, every signature covers all input amounts, so a false amount makes the transaction invalid.

### Signatures are not verified

`eth sign` verifies each signature with the public key before printing it. `btc sign` does not, because `sigroot-btc` has no function for it. A fault during signing could therefore go unnoticed.

## Design decisions

- **The mnemonic is read from a file.** This is the only channel. A regular file that group or others can access is rejected. The path can also be `/dev/stdin` or a process substitution, so a password manager can supply the mnemonic without a file on disk. The cost: until the wallet has encrypted storage, a mnemonic kept in a file is plain text, and protecting and erasing that file is up to you. There is no hidden terminal prompt, because it would need `unsafe` code or another dependency.
- **A new mnemonic goes only to a new file,** created with mode `0600`. An existing file is never overwritten.
- **The BIP-39 passphrase is always empty.** A wallet created elsewhere with a passphrase cannot be used here: the same words would give different addresses.
- **The transaction and the policy are separate files.** The policy can be set once, independently of any transaction, and reused. It must state every limit. Amounts in wei or satoshi are easy to get wrong by an order of magnitude; the policy limits and the preview in ETH or BTC are the protection.
- **Consent is the answer `yes`,** given on standard input after the preview. Any other answer, or the end of input, cancels. `--no-confirm` skips the question, but only for a policy that lists recipients. If the mnemonic is piped through `/dev/stdin`, no input is left for the answer, so `--no-confirm` is required.
- **For Ethereum, only plain EIP-1559 transfers are signed.** There is no call data, access list, contract creation, token transfer, or other transaction type.
- **For Bitcoin, coins and outputs are described line by line,** in the format above. sigroot does not support PSBT. The cost is that the file has to be prepared by hand or by a script.
- **Bitcoin transactions have fixed technical fields:** version 2, lock time 0, and sequence `0xfffffffd`, which signals that the transaction can be replaced. Time locks are not possible. The account is always 0 and the network is always mainnet.
- **The Bitcoin preview shows the total fee, not the fee rate,** because sigroot does not expose the transaction weight. `max-fee-sat` is the protection.
- **Creating a mnemonic does not belong to a chain,** so the command is `new`, and it prints no address.
- **Arguments are parsed by hand.** The interface is small and this avoids a dependency. The cost is a help text maintained by hand, with no typo suggestions or shell completion. If the parser outgrows the logic it serves, the next step is `lexopt`, a single crate with no dependencies of its own. `clap` was rejected because it brings in over a dozen crates.

## Dependencies

The direct dependencies are `sigroot-eth` and `sigroot-btc`, pinned to the same commit, and `zeroize`, which clears buffers that held secrets and is already used by sigroot.

Licenses, duplicate versions, and sources are checked by `cargo deny`, and audits by `cargo vet`. sigroot's own audits are imported. Some cryptographic crates have no audit yet and are exempted, under one rule: **the wallet has no exemption that sigroot does not have, for the same version, at the pinned commit.** When the pinned commit changes, the `sigroot` import URL in `supply-chain/config.toml` and the exemptions must change with it.

## Build and test

[rustup](https://rustup.rs) selects the toolchain pinned in `rust-toolchain.toml`. The minimum supported Rust version is 1.88.0.

```sh
cargo build --release --locked
cargo test --workspace --locked
```

CI also runs `cargo fmt`, `taplo`, `clippy`, `cargo doc`, `cargo deny`, and `cargo vet`. To run the formatting and lint checks as Git hooks, install [lefthook](https://lefthook.dev) and run `lefthook install`.

## License

[MIT](LICENSE)
