//! Argument parsing and output of the `sigroot` command-line wallet.

use std::ffi::OsString;
use std::fmt;
use std::io::{self, Write};

/// Exit code of a successful run.
pub const EXIT_SUCCESS: u8 = 0;
/// Exit code when output cannot be written.
pub const EXIT_FAILURE: u8 = 1;
/// Exit code when the arguments are not valid.
pub const EXIT_USAGE: u8 = 2;

const HELP: &str = "\
sigroot: offline command-line wallet
Status: pre-alpha. Not audited, not for use with real assets.

Usage: sigroot [OPTION]

Options:
  -h, --help     Print this help
  -V, --version  Print the version
";

/// What the user asked the program to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
	/// Print the help text.
	Help,
	/// Print the program version.
	Version,
}

/// An argument that is not recognized or not expected.
///
/// Holds only the position, never the value: a secret passed by mistake must not be repeated in
/// the terminal or in logs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsageError {
	/// Position of the argument, counted from 1.
	pub position: usize,
}

impl fmt::Display for UsageError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "unexpected argument at position {}", self.position)
	}
}

impl std::error::Error for UsageError {}

/// Parses the arguments that follow the program name. No arguments mean [`Command::Help`].
///
/// # Errors
///
/// Returns [`UsageError`] for the first argument that is unknown, not UTF-8, or surplus.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Command, UsageError> {
	let mut args = args.into_iter();
	let Some(first) = args.next() else {
		return Ok(Command::Help);
	};
	let command = match first.to_str() {
		Some("-h" | "--help") => Command::Help,
		Some("-V" | "--version") => Command::Version,
		_ => return Err(UsageError { position: 1 }),
	};
	if args.next().is_some() {
		return Err(UsageError { position: 2 });
	}
	Ok(command)
}

/// Runs the program on the arguments that follow its name and returns the exit code.
///
/// All output goes to `stdout` and `stderr`. If writing fails, the result is [`EXIT_FAILURE`].
pub fn run(
	args: impl IntoIterator<Item = OsString>,
	stdout: &mut impl Write,
	stderr: &mut impl Write,
) -> u8 {
	let (written, code) = match parse(args) {
		Ok(command) => (execute(command, stdout), EXIT_SUCCESS),
		Err(error) => (report(error, stderr), EXIT_USAGE),
	};
	if written.is_ok() { code } else { EXIT_FAILURE }
}

fn execute(command: Command, stdout: &mut impl Write) -> io::Result<()> {
	match command {
		Command::Help => stdout.write_all(HELP.as_bytes())?,
		Command::Version => writeln!(stdout, "sigroot {}", env!("CARGO_PKG_VERSION"))?,
	}
	stdout.flush()
}

fn report(error: UsageError, stderr: &mut impl Write) -> io::Result<()> {
	writeln!(stderr, "error: {error}\nRun 'sigroot --help' for usage.")?;
	stderr.flush()
}

#[cfg(test)]
mod tests {
	use super::*;

	fn parse_strs(args: &[&str]) -> Result<Command, UsageError> {
		parse(args.iter().map(OsString::from))
	}

	#[test]
	fn parses_commands() {
		assert_eq!(parse_strs(&[]), Ok(Command::Help));
		for flag in ["-h", "--help"] {
			assert_eq!(parse_strs(&[flag]), Ok(Command::Help));
		}
		for flag in ["-V", "--version"] {
			assert_eq!(parse_strs(&[flag]), Ok(Command::Version));
		}
	}

	#[test]
	fn rejects_unknown_and_surplus_arguments() {
		for arg in ["", "-v", "--", "help", "--help=x", "--Version"] {
			assert_eq!(parse_strs(&[arg]), Err(UsageError { position: 1 }));
		}
		assert_eq!(parse_strs(&["x", "--help"]), Err(UsageError { position: 1 }));
		assert_eq!(parse_strs(&["--help", "--version"]), Err(UsageError { position: 2 }));
	}

	#[cfg(unix)]
	#[test]
	fn rejects_non_utf8_argument() {
		use std::os::unix::ffi::OsStringExt;

		let arg = OsString::from_vec(vec![b'-', b'h', 0xff]);
		assert_eq!(parse([arg]), Err(UsageError { position: 1 }));
	}

	#[test]
	fn write_failure_sets_exit_code() {
		// An empty slice accepts no bytes, so every write to it fails.
		let mut stderr = Vec::new();
		let code = run([OsString::from("--help")], &mut [].as_mut_slice(), &mut stderr);
		assert_eq!(code, EXIT_FAILURE);
		assert!(stderr.is_empty());

		let mut stdout = Vec::new();
		let code = run([OsString::from("x")], &mut stdout, &mut [].as_mut_slice());
		assert_eq!(code, EXIT_FAILURE);
		assert!(stdout.is_empty());
	}
}
