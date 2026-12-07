# sigroot-wallet

An offline command-line wallet built on [sigroot](https://github.com/aletheia-labs/sigroot).

> **Status: pre-alpha.** Not audited, not for use with real assets.

The `sigroot` binary currently supports only `--help` and `--version`. It does not depend on the sigroot library yet and cannot sign anything.

## Principles

- **No network.** The program neither downloads nor sends anything.
- **Secrets stay out of sight.** Mnemonics, passphrases, passwords, and keys never appear in arguments, environment variables, standard output, standard error, or logs. Usage errors give the position of a wrong argument, not its value, so a secret passed by mistake is not repeated.
- **Every dependency is justified.** It must pass the license, duplicate-version, and audit checks without exceptions added just to make it fit.

## Build and test

[rustup](https://rustup.rs) selects the toolchain pinned in `rust-toolchain.toml`. The minimum supported Rust version is 1.88.0.

```sh
cargo build --release --locked
./target/release/sigroot --help
cargo test --workspace --locked
```

Exit codes: `0` success, `1` output could not be written, `2` invalid arguments.

CI also runs `cargo fmt`, `taplo`, `clippy`, `cargo doc`, `cargo deny`, and `cargo vet`. To run the formatting and lint checks as Git hooks, install [lefthook](https://lefthook.dev) and run `lefthook install`.

## Argument parser

Arguments are parsed by hand on top of `std::env::args_os`. The interface is small, and this keeps the dependency tree empty, so there is nothing to audit or exempt. The cost is a help text maintained by hand, with no typo suggestions or shell completion.

If the parser outgrows the logic it serves, the next step is `lexopt`, a single crate with no dependencies of its own. `clap` was rejected because it brings in over a dozen crates, at odds with a small, verifiable program.

## License

[MIT](LICENSE)
