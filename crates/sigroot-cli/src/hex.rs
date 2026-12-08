use std::fmt;

/// Bytes displayed in lowercase hex.
pub(crate) struct Hex<'a>(pub(crate) &'a [u8]);

impl fmt::Display for Hex<'_> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
	}
}

/// Parses exactly 32 bytes of hex.
pub(crate) fn parse_hash(text: &str) -> Option<[u8; 32]> {
	let (pairs, rest) = text.as_bytes().as_chunks::<2>();
	if pairs.len() != 32 || !rest.is_empty() {
		return None;
	}
	let mut bytes = [0; 32];
	for (byte, [high, low]) in bytes.iter_mut().zip(pairs) {
		*byte = (nibble(*high)? << 4) | nibble(*low)?;
	}
	Some(bytes)
}

fn nibble(digit: u8) -> Option<u8> {
	char::from(digit).to_digit(16).and_then(|value| u8::try_from(value).ok())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn parses_only_32_bytes() {
		let text = "0123456789abcdef".repeat(4);
		assert_eq!(parse_hash(&text).map(|bytes| Hex(&bytes).to_string()), Some(text.clone()));
		assert_eq!(parse_hash(&text.to_uppercase()), parse_hash(&text));
		for text in ["", "00", &text.replace('0', "g"), &text.replace("01", "+1"), "012"] {
			assert_eq!(parse_hash(text), None, "{text:?}");
		}
		assert_eq!(parse_hash(&format!("{text}0")), None);
		assert_eq!(parse_hash(&format!("{text}00")), None);
	}
}
