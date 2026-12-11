//! Runs the built `sigroot` binary on input files.

use std::fs::{self, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Result of one run of the binary.
pub(crate) struct Run {
	pub(crate) code: Option<i32>,
	pub(crate) stdout: String,
	pub(crate) stderr: String,
}

impl Run {
	#[track_caller]
	pub(crate) fn assert_ok(&self, stdout: &str) {
		assert_eq!(self.code, Some(0), "{}", self.stderr);
		assert_eq!(self.stdout, stdout);
	}

	#[track_caller]
	pub(crate) fn assert_fails(&self, code: i32, message: &str) {
		assert_eq!(self.code, Some(code), "{}", self.stderr);
		assert_eq!(self.stdout, "");
		assert!(self.stderr.contains(message), "expected {message:?} in {:?}", self.stderr);
	}
}

/// Directory with input files, separate for each test.
pub(crate) struct Dir(pub(crate) PathBuf);

impl Dir {
	pub(crate) fn new(test: &str, mnemonic: &str, tx: &str, policy: &str) -> io::Result<Self> {
		let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
		if path.exists() {
			fs::remove_dir_all(&path)?;
		}
		fs::create_dir_all(&path)?;
		let dir = Self(path);
		dir.write("mnemonic", mnemonic)?;
		dir.write("tx", tx)?;
		dir.write("policy", policy)?;
		Ok(dir)
	}

	pub(crate) fn write(&self, name: &str, content: &str) -> io::Result<()> {
		let path = self.0.join(name);
		fs::write(&path, content)?;
		fs::set_permissions(path, Permissions::from_mode(0o600))
	}

	/// Runs the binary in this directory, which is also its home directory, and checks that no test mnemonic word is printed.
	pub(crate) fn run(&self, args: &[&str], stdin: &str) -> io::Result<Run> {
		let mut child = Command::new(env!("CARGO_BIN_EXE_sigroot"))
			.args(args)
			.current_dir(&self.0)
			.env("HOME", &self.0)
			.stdin(Stdio::piped())
			.stdout(Stdio::piped())
			.stderr(Stdio::piped())
			.spawn()?;
		if let Some(mut pipe) = child.stdin.take() {
			match pipe.write_all(stdin.as_bytes()) {
				// The program may exit without reading its input.
				Err(error) if error.kind() != io::ErrorKind::BrokenPipe => return Err(error),
				_ => {},
			}
		}
		let output = child.wait_with_output()?;
		let run = Run {
			code: output.status.code(),
			stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
			stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
		};
		for text in [&run.stdout, &run.stderr] {
			let mut words = text.split(|c: char| !c.is_ascii_alphanumeric());
			assert!(
				!words.any(|word| ["abandon", "about", "art"].contains(&word)),
				"secret in {text:?}"
			);
		}
		Ok(run)
	}
}
