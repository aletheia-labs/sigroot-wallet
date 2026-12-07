//! Entry point of the `sigroot` binary.

use std::io;
use std::process::ExitCode;

fn main() -> ExitCode {
	let args = std::env::args_os().skip(1);
	let code =
		sigroot_cli::run(args, &mut io::stdin().lock(), &mut io::stdout(), &mut io::stderr());
	ExitCode::from(code)
}
