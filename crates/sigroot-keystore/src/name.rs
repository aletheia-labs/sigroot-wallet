use std::fmt;

use crate::Error;

const MAX_LEN: usize = 32;

/// Name of a wallet: 1 to 32 characters from `a-z`, `0-9`, `_`, and `-`, starting with a letter
/// or a digit.
///
/// There are no capital letters, because some file systems do not tell them from small ones.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Name(String);

impl Name {
	/// Checks and wraps a name.
	///
	/// # Errors
	///
	/// Returns [`Error::Name`] if `name` breaks the rules above.
	pub fn parse(name: &str) -> Result<Self, Error> {
		let allowed = |byte: u8| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-');
		if name.is_empty()
			|| name.len() > MAX_LEN
			|| name.starts_with(['_', '-'])
			|| !name.bytes().all(allowed)
		{
			return Err(Error::Name);
		}
		Ok(Self(name.to_owned()))
	}

	/// Returns the name as text.
	pub fn as_str(&self) -> &str {
		&self.0
	}
}

impl fmt::Display for Name {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(&self.0)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn checks_names() {
		for name in ["a", "0", "main-2_x", &"a".repeat(32)] {
			assert!(Name::parse(name).is_ok(), "{name:?}");
		}
		for name in ["", "A", "aB", "-a", "_a", ".a", "a.b", "a/b", "..", "a b", "a\n", "ą", "a\0"]
		{
			assert!(matches!(Name::parse(name), Err(Error::Name)), "{name:?}");
		}
		assert!(Name::parse(&"a".repeat(33)).is_err());
	}
}
