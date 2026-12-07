//! Runs the built `sigroot` binary.

use std::io;
use std::process::{Command, Output};

fn sigroot(args: &[&str]) -> io::Result<Output> {
	Command::new(env!("CARGO_BIN_EXE_sigroot")).args(args).output()
}

#[test]
fn version() -> io::Result<()> {
	let output = sigroot(&["--version"])?;
	assert_eq!(output.status.code(), Some(0));
	assert_eq!(output.stdout, concat!("sigroot ", env!("CARGO_PKG_VERSION"), "\n").as_bytes());
	assert!(output.stderr.is_empty());
	Ok(())
}

#[test]
fn help() -> io::Result<()> {
	let output = sigroot(&["--help"])?;
	let stdout = String::from_utf8_lossy(&output.stdout);
	assert_eq!(output.status.code(), Some(0));
	for expected in ["sigroot", "pre-alpha", "--help", "--version"] {
		assert!(stdout.contains(expected), "missing {expected}");
	}
	assert!(output.stderr.is_empty());
	Ok(())
}

#[test]
fn unexpected_argument_is_not_repeated() -> io::Result<()> {
	for args in [&["hunter2"][..], &["--help", "hunter2"]] {
		let output = sigroot(args)?;
		let stderr = String::from_utf8_lossy(&output.stderr);
		assert_eq!(output.status.code(), Some(2));
		assert!(output.stdout.is_empty());
		assert!(stderr.contains("unexpected argument"));
		assert!(!stderr.contains("hunter2"));
	}
	Ok(())
}
