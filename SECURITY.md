# Security

sigroot-wallet is pre-alpha. It has not been audited and must not be used with real assets. Only the latest commit on `main` is supported; there are no maintained release branches.

## Reporting

Open a [GitHub issue](https://github.com/aletheia-labs/sigroot-wallet/issues) with a title starting with `[security]`. The maintainer adds the label.

Reports are public on purpose: every user sees the same information at the same time, and the issue tracker is the project's backlog. The cost is that a flaw is visible before a fix exists. There is no private channel.

Include the commit, the operating system, and the smallest input that shows the problem. Use public test mnemonics or synthetic data only. Never post a real mnemonic, password, wallet file, or memory dump.

The project has one maintainer and no response-time guarantee. Report a flaw in the cryptography or the signing rules to [sigroot](https://github.com/aletheia-labs/sigroot/blob/main/SECURITY.md).

## Wallet files

Wallet files protect against:

- **Reading the mnemonic from a copy of the file** without the password, as far as the password is strong.
- **Unnoticed changes.** A modified file does not open.
- **Swapping wallets.** A file does not open under another name.

They do not protect against:

- **A weak password.** Argon2id makes each guess expensive, but does not save a password that is easy to guess.
- **A password kept next to the wallets.** Whoever copies the disk gets both.
- **A compromised system,** which can read the password or the memory of the process.
- **An older copy of the file.** A wallet file put back under its own name opens with the password it was created with.
- **Deletion.** Anyone who can write to the directory can delete a wallet. Keep a backup of the mnemonic.
- **A lost password.** There is no recovery.
- **Disclosure of names.** The names and the number of wallets are readable without a password.
- **Recovery of deleted files.** `wallet delete` removes the file and does not erase the data from the disk.

## Secrets in memory

The password, the key derived from it, the decrypted mnemonic, and the working memory of Argon2 are cleared after use, also after errors. This shortens their life in the memory of the process and guarantees nothing: copies made by the compiler, swap, and memory dumps are outside the program's control.

## Signing

The limits of signing are described in the README: the [fee limit of `btc-bip84-v1`](README.md#fee-limit-of-btc-bip84-v1) and [unverified Bitcoin signatures](README.md#signatures-are-not-verified).

## Dependencies

`cargo vet` passes with exemptions, including the crates that encrypt wallet files. A green run does not mean that every dependency was audited. The [README](README.md#dependencies) lists the exemptions of the wallet registry.
