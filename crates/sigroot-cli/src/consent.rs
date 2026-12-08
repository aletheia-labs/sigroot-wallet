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
	// One byte more than `yes` and a line break, so that a longer line does not match.
	let mut answer = Vec::new();
	stdin.take(5).read_until(b'\n', &mut answer).map_err(Error::Input)?;
	match answer.as_slice() {
		b"yes" | b"yes\n" => Ok(()),
		_ => Err(Error::Cancelled),
	}
}
