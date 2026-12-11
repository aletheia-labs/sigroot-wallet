use std::io::{BufRead, Read, Write};

use crate::error::Error;

/// Shows `preview` and, if `ask` is set, asks for consent, which is a line with exactly `yes`.
pub(crate) fn obtain(
	preview: &str,
	ask: bool,
	stdin: &mut impl BufRead,
	stderr: &mut impl Write,
) -> Result<(), Error> {
	stderr.write_all(preview.as_bytes()).map_err(Error::Prompt)?;
	if !ask {
		return Ok(());
	}
	writeln!(stderr, "Type 'yes' to sign, anything else to cancel:")
		.and_then(|()| stderr.flush())
		.map_err(Error::Prompt)?;
	if confirmed("yes", stdin)? { Ok(()) } else { Err(Error::Cancelled) }
}

/// Reads one line and checks that it is exactly `expected`.
pub(crate) fn confirmed(expected: &str, stdin: &mut impl BufRead) -> Result<bool, Error> {
	// One byte more than the answer and a line break, so that a longer line does not match.
	let limit = u64::try_from(expected.len()).unwrap_or(u64::MAX).saturating_add(2);
	let mut answer = Vec::new();
	stdin.take(limit).read_until(b'\n', &mut answer).map_err(Error::Input)?;
	Ok(answer.strip_suffix(b"\n").unwrap_or(&answer) == expected.as_bytes())
}
