use std::io::{ErrorKind, Read};
use std::str::FromStr;

use crate::error::Error;

/// Reads all of `source` into `buf` and returns it as text.
///
/// The buffer belongs to the caller, who decides how it is cleared. `source` must be shorter than
/// `buf`: a full buffer means that there may be more.
pub(crate) fn read_text<'a>(
	source: &mut impl Read,
	buf: &'a mut [u8],
	option: &'static str,
) -> Result<&'a str, Error> {
	let mut len = 0usize;
	loop {
		let free = buf.get_mut(len..).unwrap_or_default();
		if free.is_empty() {
			return Err(Error::TooLong { option });
		}
		match source.read(free) {
			Ok(0) => break,
			Ok(read) => len = len.saturating_add(read),
			Err(error) if error.kind() == ErrorKind::Interrupted => {},
			Err(source) => return Err(Error::File { option, source }),
		}
	}
	let text = buf.get(..len).unwrap_or_default();
	std::str::from_utf8(text).map_err(|_| Error::NotText { option })
}

/// Parses an unsigned decimal number. Unlike `str::parse`, does not accept a leading `+`.
pub(crate) fn decimal<T: FromStr>(text: &str) -> Option<T> {
	if text.bytes().all(|byte| byte.is_ascii_digit()) { text.parse().ok() } else { None }
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn limits_length() {
		let mut buf = [0; 4];
		assert!(matches!(read_text(&mut b"abc".as_slice(), &mut buf, "x"), Ok("abc")));
		let result = read_text(&mut b"abcd".as_slice(), &mut buf, "x");
		assert!(matches!(result, Err(Error::TooLong { .. })));
		let result = read_text(&mut [0xff].as_slice(), &mut buf, "x");
		assert!(matches!(result, Err(Error::NotText { .. })));
	}

	#[test]
	fn parses_decimal() {
		assert_eq!(decimal("255"), Some(255u8));
		for text in ["", "256", "+1", "-1", " 1", "1 ", "0x1", "1_0", "1.0", "1e3"] {
			assert_eq!(decimal::<u8>(text), None, "{text:?}");
		}
	}
}
