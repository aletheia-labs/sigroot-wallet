# sigroot-wallet

An offline command-line wallet built on [sigroot](https://github.com/aletheia-labs/sigroot).

> **Status: pre-alpha.** Not audited, not for use with real assets.

The `sigroot` binary generates a mnemonic, derives Ethereum and Bitcoin addresses, and signs plain Ethereum transfers and Bitcoin transactions under a policy you set. Mnemonics are supplied in a file on every run, or kept in encrypted, named wallets. Linux and macOS are supported.

## Principles

- **No network.** The program neither downloads nor sends anything. You supply everything that comes from the network, such as nonces, fees, and coins to spend, and broadcast the signed transaction with other software.
- **Secrets stay out of sight.** Mnemonics, passphrases, passwords, and keys never appear in arguments, environment variables, standard output, standard error, or logs. Error messages never repeat argument values, paths, or file contents, so a secret supplied in the wrong place is not printed. The one exception is `wallet list`, which names the files it finds in the wallet directory.
- **No signature without a policy and consent.** The policy comes from you and is never derived from the transaction. After a refusal or a cancellation, nothing is written to standard output.
- **Every dependency is justified.** See [Dependencies](#dependencies).

## Commands

```text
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
```

`SOURCE` is either `--mnemonic-file FILE` or `--wallet NAME --password-file FILE`. Every command that uses a wallet also accepts `--wallet-dir DIR`; the default is `$HOME/.sigroot/wallets`.

- `new` writes a 24-word mnemonic to a new file and prints nothing. The same mnemonic works for both chains.
- `wallet create` generates a 24-word mnemonic and saves it encrypted, without showing it. `wallet import` saves an existing mnemonic.
- `wallet list` prints the names of all wallets and needs no password. It reports every other file in the directory on standard error and then exits with code `1`.
- `wallet show` prints the first address of every profile.
- `wallet export` writes the mnemonic, unencrypted, to a new file.
- `wallet delete` deletes the wallet file after you type the wallet's name. It needs no password and does not securely erase the data.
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
| `1` | Failure of a file, a format, a mnemonic, a wallet, cryptography, or output |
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

## Wallets

One wallet is one mnemonic, which serves every profile. A name has 1 to 32 characters from `a-z`, `0-9`, `_`, and `-`, and starts with a letter or a digit.

**Where the password is kept decides what the encryption is worth.** There is no password prompt. A password stored in a file on the same disk as the wallets protects nothing. Let a password manager supply it, through a process substitution or `/dev/stdin`, or keep it on a removable medium.

The password is all bytes of the file except one line feed at the end: 1 to 1024 bytes, with no Unicode normalization. Use ASCII, because other characters typed on another device can have different bytes.

**Before a wallet receives funds:**

1. Run `wallet show` with the password supplied independently, for example typed again. `wallet create` reads the password once and cannot detect a typing error.
2. Run `wallet export` and keep the mnemonic in a safe place offline. Without the file or the password, there is no recovery.

[SECURITY.md](SECURITY.md) says what wallets protect against and what they do not.

### Wallet file format, version 1

The wallet `NAME` is the file `NAME.wallet` of exactly 309 bytes:

| Offset | Length | Field |
| --- | --- | --- |
| 0 | 8 | Marker, ASCII `SIGROOTW` |
| 8 | 1 | Version, the byte `0x01` |
| 9 | 16 | Salt, random for every file |
| 25 | 12 | Nonce, random for every file |
| 37 | 256 | Ciphertext |
| 293 | 16 | Authentication tag |

- **Key:** 32 bytes of Argon2id, version 1.3 (`0x13`), from the password and the salt, with 65536 KiB of memory, 3 passes, and 1 lane, without a secret or associated data.
- **Encryption:** ChaCha20-Poly1305 (RFC 8439). The associated data is the marker, the version byte, and the wallet name in ASCII, joined without separators.
- **Plaintext:** the 12 or 24 English BIP-39 words in lowercase, separated by single spaces, and padded with zero bytes to 256 bytes. A reader must reject any other form.

The parameters belong to the version and are not read from the file. Other parameters mean a new version.

Test vector, with the name `test`, the password `correct horse battery staple`, the mnemonic `abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about`, the salt `000102030405060708090a0b0c0d0e0f`, and the nonce `101112131415161718191a1b`:

```text
534947524f4f545701000102030405060708090a0b0c0d0e0f10111213141516
1718191a1b9d6d5edb549ee0b6c98e13cd6d707af254f30758bb7de25b825f51
945c872793053a8732217730fdee10bfae64e78c6a74f8a6cb373184e146df38
38025beabddd7657641b60fa708d0b7486fb10985e26a7ed6885ce89c51d04b8
0cc91b81343a4c60de53f1cb5202310a81b6a801ed569e7a34ef92ab74c483d1
2be71155ae2cdab3af5368c01dbfb94afb785c0b946ee11a8a2404ec14f134e6
d0e896c7d42fc5b7a45107e5eaeb4356206f7303c7b6558bbb9d1e2a30297ad1
3fb49e6ccd66b3b28e32bc6b81073337d47daeed5403a1cd65d34c32f2e3a793
ebb3df5c1816513d9894bd6e974a0d8a8c562addcde1d928fda3d062c44e583b
8a631dff6bc3f7c197cb824e2cb96d161bf11477a1
```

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

### With a wallet

This session imports the mnemonic of the Bitcoin session and uses it by name. Continue in `target/btc-session`. The password is in a file here only to keep the example short:

```sh
(umask 077 && echo "correct horse battery staple" > password.txt)
../release/sigroot wallet import savings --password-file password.txt --mnemonic-file mnemonic.txt --wallet-dir wallets
../release/sigroot wallet list --wallet-dir wallets
```

```text
savings
```

Show the addresses:

```sh
../release/sigroot wallet show savings --password-file password.txt --wallet-dir wallets
```

```text
eth-bip44-v1 0x9858EfFD232B4033E47d90003D41EC34EcaEda94
btc-bip84-v1 bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu
btc-bip86-v1 bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr
```

Sign the same transaction as before. The preview, the question, and the result are the same:

```sh
../release/sigroot btc sign --wallet savings --password-file password.txt --wallet-dir wallets --profile btc-bip86-v1 --tx tx.txt --policy policy.txt > signed-with-wallet.txt
```

## Bitcoin limitations

### Fee limit of `btc-bip84-v1`

The fee is calculated from the input amounts in the transaction file. With `btc-bip84-v1`, a signature covers only the amount of its own input. Someone who supplies false amounts and gets the same transaction signed twice can combine the signatures into a valid transaction with a higher fee than the preview and the policy showed. The fee limit therefore holds only if the input amounts are true, and the program prints a warning with every preview, also with `--no-confirm`. Confirmation does not help, because the preview shows the same false amounts.

With `btc-bip86-v1`, every signature covers all input amounts, so a false amount makes the transaction invalid.

### Signatures are not verified

`eth sign` verifies each signature with the public key before printing it. `btc sign` does not, because `sigroot-btc` has no function for it. A fault during signing could therefore go unnoticed.

## Design decisions

- **Secrets are read from files.** This is the only channel, for mnemonics and passwords alike. A regular file that group or others can access is rejected. The path can also be `/dev/stdin` or a process substitution, so a password manager can supply the secret without a file on disk. The cost: a mnemonic or password kept in a file is plain text, and protecting and erasing that file is up to you. There is no hidden terminal prompt, because it would need `unsafe` code or another dependency.
- **A new mnemonic goes only to a new file,** created with mode `0600`. An existing file is never overwritten.
- **The BIP-39 passphrase is always empty.** A wallet created elsewhere with a passphrase cannot be used here: the same words would give different addresses. Wallet files store no passphrase and reserve no space for one.
- **The transaction and the policy are separate files.** The policy can be set once, independently of any transaction, and reused. It must state every limit. Amounts in wei or satoshi are easy to get wrong by an order of magnitude; the policy limits and the preview in ETH or BTC are the protection.
- **Consent is the answer `yes`,** given on standard input after the preview. Any other answer, or the end of input, cancels. `--no-confirm` skips the question, but only for a policy that lists recipients. If the mnemonic or password is piped through `/dev/stdin`, no input is left for the answer, so `--no-confirm` is required.
- **For Ethereum, only plain EIP-1559 transfers are signed.** There is no call data, access list, contract creation, token transfer, or other transaction type.
- **For Bitcoin, coins and outputs are described line by line,** in the format above. sigroot does not support PSBT. The cost is that the file has to be prepared by hand or by a script.
- **Bitcoin transactions have fixed technical fields:** version 2, lock time 0, and sequence `0xfffffffd`, which signals that the transaction can be replaced. Time locks are not possible. The account is always 0 and the network is always mainnet.
- **The Bitcoin preview shows the total fee, not the fee rate,** because sigroot does not expose the transaction weight. `max-fee-sat` is the protection.
- **Creating a mnemonic does not belong to a chain,** so the command is `new`, and it prints no address.
- **Only the name of a wallet is readable without the password.** Addresses are not stored, because they would reveal balances to anyone who reads the file, and the fixed file length hides the number of words. The cost: `wallet list` shows only names, and `wallet show` needs the password.
- **The name is authenticated.** A wallet file cannot be passed off under another name. The cost: a file renamed by hand does not open until it gets its old name back, and there is no command for renaming. To change a name, export the mnemonic and import it.
- **The encryption parameters are fixed.** Nobody can weaken them, or exhaust memory, by changing a file. Argon2id makes guessing passwords expensive on graphics cards, and ChaCha20-Poly1305 runs in constant time without hardware support. 64 MiB of memory also fits on a phone.
- **A wrong password and a modified file give the same error,** because the cipher cannot tell them apart.
- **A wallet is saved completely or not at all.** It is written to `NAME.tmp`, synchronized, and linked under its final name, which never replaces an existing file. Success is reported only after the directory is synchronized too. If that last step fails, the wallet is kept and the error says so. A `NAME.tmp` left by a crash blocks that name until you remove it. The file system must support hard links.
- **The wallet directory has mode `0700` and wallet files `0600`.** Anything accessible to group or others is rejected.
- **The registry is a library of its own,** `sigroot-keystore`, with no terminal code. Another front end can use only the file format, without the directory.
- **Secrets are cleared from memory after use,** also after errors: the password, the key, the decrypted mnemonic, and the 64 MiB that Argon2 works in. This shortens their life in memory and guarantees nothing: copies made by the compiler, swap, and memory dumps are outside the program's control.
- **Arguments are parsed by hand.** The interface is small and this avoids a dependency. The cost is a help text maintained by hand, with no typo suggestions or shell completion. If the parser outgrows the logic it serves, the next step is `lexopt`, a single crate with no dependencies of its own. `clap` was rejected because it brings in over a dozen crates.

## Dependencies

The direct dependencies are:

- `sigroot-core`, `sigroot-hd`, `sigroot-eth`, and `sigroot-btc`, pinned to the same commit;
- `argon2` and `chacha20poly1305`, which encrypt wallet files, without default features;
- `blake2`, which is part of `argon2` and is listed only to turn on the clearing of its memory;
- `zeroize`, which clears buffers that held secrets and is already used by sigroot.

Licenses, duplicate versions, and sources are checked by `cargo deny`, and audits by `cargo vet`. sigroot's own audits are imported. Crates without an audit are exempted under two rules:

1. **Outside the wallet registry, the wallet has no exemption that sigroot does not have,** for the same version, at the pinned commit. When the pinned commit changes, the `sigroot` import URL in `supply-chain/config.toml` and the exemptions must change with it.
2. **The registry has the exemptions listed below and no others.** Each covers one version of one crate. A new version needs a new entry and a new row.

| Crate | Version | Criteria | Why it is needed |
| --- | --- | --- | --- |
| `aead` | 0.6.1 | `safe-to-deploy` | Interface that `chacha20poly1305` implements. |
| `argon2` | 0.6.0 | `safe-to-deploy` | Derives the key of a wallet file from the password. |
| `base64ct` | 1.8.3 | `safe-to-deploy` | Required by `argon2`; the wallet does not use Base64. |
| `blake2` | 0.11.0 | `safe-to-deploy` | Hash function inside Argon2. |
| `chacha20poly1305` | 0.11.0 | `safe-to-deploy` | Encrypts and authenticates wallet files. |
| `cipher` | 0.5.2 | `safe-to-deploy` | Interface that `chacha20` implements. |
| `inout` | 0.2.6 | `safe-to-deploy` | Buffers for encryption in place, required by `aead` and `cipher`. |
| `poly1305` | 0.9.1 | `safe-to-deploy` | Authentication code inside ChaCha20-Poly1305. |
| `universal-hash` | 0.6.1 | `safe-to-deploy` | Interface that `poly1305` implements. |

**These versions have not been audited** by us or by anyone whose audits we import. The exemptions are a decision to trust them, not evidence that they are safe. A green `cargo vet` means that the policy with its exemptions is met, not that the whole dependency tree was audited.

## Build and test

[rustup](https://rustup.rs) selects the toolchain pinned in `rust-toolchain.toml`. The minimum supported Rust version is 1.88.0.

```sh
cargo build --release --locked
cargo test --workspace --locked
```

CI also runs `cargo fmt`, `taplo`, `clippy`, `cargo doc`, `cargo deny`, and `cargo vet`. To run the formatting and lint checks as Git hooks, install [lefthook](https://lefthook.dev) and run `lefthook install`.

## License

[MIT](LICENSE)
