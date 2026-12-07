# sigroot-wallet

An offline command-line wallet built on [sigroot](https://github.com/aletheia-labs/sigroot).

> **Status: pre-alpha.** Not audited, not for use with real assets.

The `sigroot` binary generates a mnemonic, derives Ethereum addresses, and signs plain Ethereum transfers under a policy you set. It stores nothing: the mnemonic is supplied on every run. Linux and macOS are supported.

## Principles

- **No network.** The program neither downloads nor sends anything. You supply the nonce, fees, and chain ID, and broadcast the signed transaction with other software.
- **Secrets stay out of sight.** Mnemonics, passphrases, passwords, and keys never appear in arguments, environment variables, standard output, standard error, or logs. Error messages never repeat argument values, paths, or file contents, so a secret supplied in the wrong place is not printed.
- **No signature without a policy and consent.** The policy comes from you and is never derived from the transaction. After a refusal or a cancellation, nothing is written to standard output.
- **Every dependency is justified.** See [Dependencies](#dependencies).

## Commands

```text
sigroot eth new     --out FILE
sigroot eth address --mnemonic-file FILE [--index N]
sigroot eth sign    --mnemonic-file FILE --tx FILE --policy FILE [--index N] [--no-confirm]
```

- `eth new` writes a 24-word mnemonic to a new file and prints the address at index 0.
- `eth address` prints an address with its EIP-55 checksum.
- `eth sign` prints the signed transaction as one `0x…` line. The preview, the question, and errors go to standard error.

Keys follow the sigroot wallet profile `eth-bip44-v1`: `m/44'/60'/0'/0/N`, with `N` equal to 0 by default.

| Exit code | Meaning |
| --- | --- |
| `0` | Success |
| `1` | Failure of a file, a format, a mnemonic, cryptography, or output |
| `2` | Invalid arguments |
| `3` | Refused by the policy |
| `4` | Not confirmed |

### Transaction file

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

### Policy file

```text
chain = 1
recipient = 0x3535353535353535353535353535353535353535
max-value-wei = 2000000000000000000
max-fee-wei = 500000000000000
```

`max-fee-wei` limits the total fee, which is the gas limit times `max-fee-per-gas-wei`. Repeat `recipient` to allow several addresses, or write `recipient = any` to allow every address.

In both files every key is required, in any order, one `key = value` per line with single spaces around `=`. Unknown keys, repeated keys (except `recipient`), blank lines, and comments are errors. Amounts are decimal numbers in wei, and addresses need a valid EIP-55 checksum. A file must be smaller than 16 KiB.

## Offline signing session

This session uses a public test mnemonic. Never send funds to its addresses.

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

For a wallet of your own, create the mnemonic with `sigroot eth new --out mnemonic.txt` instead. Do not type a real mnemonic into a shell command: it would stay in the shell history.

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

## Design decisions

- **The mnemonic is read from a file.** This is the only channel. A regular file that group or others can access is rejected. The path can also be `/dev/stdin` or a process substitution, so a password manager can supply the mnemonic without a file on disk. The cost: until the wallet has encrypted storage, a mnemonic kept in a file is plain text, and protecting and erasing that file is up to you. There is no hidden terminal prompt, because it would need `unsafe` code or another dependency.
- **A new mnemonic goes only to a new file,** created with mode `0600`. An existing file is never overwritten.
- **The BIP-39 passphrase is always empty.** A wallet created elsewhere with a passphrase cannot be used here: the same words would give different addresses.
- **The transaction and the policy are separate files.** The policy can be set once, independently of any transaction, and reused. It must state every limit. Amounts in wei are easy to get wrong by an order of magnitude; the policy limits and the preview in ETH are the protection.
- **Consent is the answer `yes`,** given on standard input after the preview. Any other answer, or the end of input, cancels. `--no-confirm` skips the question, but only for a policy that lists recipients. If the mnemonic is piped through `/dev/stdin`, no input is left for the answer, so `--no-confirm` is required.
- **Only plain EIP-1559 transfers are signed.** There is no call data, access list, contract creation, token transfer, or other transaction type.
- **Arguments are parsed by hand.** The interface is small and this avoids a dependency. The cost is a help text maintained by hand, with no typo suggestions or shell completion. If the parser outgrows the logic it serves, the next step is `lexopt`, a single crate with no dependencies of its own. `clap` was rejected because it brings in over a dozen crates.

## Dependencies

The direct dependencies are `sigroot-eth`, pinned to a commit, and `zeroize`, which clears buffers that held secrets and is already used by sigroot.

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
