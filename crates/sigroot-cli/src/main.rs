//! Entry point of the `sigroot` binary.

use std::io;
use std::process::ExitCode;

fn main() -> ExitCode {
	let args = std::env::args_os().skip(1);
	ExitCode::from(sigroot_cli::run(args, &mut io::stdout(), &mut io::stderr()))
}
