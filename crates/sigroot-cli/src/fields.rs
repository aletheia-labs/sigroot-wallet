//! Parser of `key = value` files.

use std::fmt;
use std::str::FromStr;

use crate::input::decimal;

/// Problem in a file. Holds known keys and line numbers, never text from the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FieldError {
	Syntax { line: usize },
	UnknownKey { line: usize },
	Repeated { line: usize, key: &'static str },
	Missing { key: &'static str },
	Number { line: usize, key: &'static str },
	Value { line: usize, key: &'static str, source: sigroot_eth::Error },
	AnyWithOthers { line: usize, key: &'static str },
	BelowMinimum { line: usize, key: &'static str, minimum: u64 },
	AboveField { line: usize, key: &'static str, other: &'static str },
}

impl fmt::Display for FieldError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::Syntax { line } => write!(f, "line {line}: expected 'key = value'"),
			Self::UnknownKey { line } => write!(f, "line {line}: unknown key"),
			Self::Repeated { line, key } => write!(f, "line {line}: repeated key '{key}'"),
			Self::Missing { key } => write!(f, "missing key '{key}'"),
			Self::Number { line, key } => {
				write!(f, "line {line}: '{key}' is not a decimal number in range")
			},
			Self::Value { line, key, source } => write!(f, "line {line}: '{key}': {source}"),
			Self::AnyWithOthers { line, key } => {
				write!(f, "line {line}: '{key} = any' cannot be combined with other values")
			},
			Self::BelowMinimum { line, key, minimum } => {
				write!(f, "line {line}: '{key}' is below {minimum}")
			},
			Self::AboveField { line, key, other } => {
				write!(f, "line {line}: '{key}' is greater than '{other}'")
			},
		}
	}
}

/// One `key = value` line.
#[derive(Clone, Copy)]
pub(crate) struct Field<'a> {
	pub(crate) line: usize,
	pub(crate) key: &'static str,
	pub(crate) value: &'a str,
}

impl Field<'_> {
	/// Converts the value with a sigroot parser.
	pub(crate) fn parse<T>(
		&self,
		parser: impl FnOnce(&str) -> Result<T, sigroot_eth::Error>,
	) -> Result<T, FieldError> {
		parser(self.value).map_err(|source| FieldError::Value {
			line: self.line,
			key: self.key,
			source,
		})
	}

	/// Converts the value from a decimal number.
	pub(crate) fn number<T: FromStr>(&self) -> Result<T, FieldError> {
		decimal(self.value).ok_or(FieldError::Number { line: self.line, key: self.key })
	}
}

/// All lines of a file.
pub(crate) struct Fields<'a>(Vec<Field<'a>>);

impl<'a> Fields<'a> {
	/// Parses `text`, in which every line must hold one of the known keys.
	///
	/// Keys in `single` may appear once, keys in `multiple` any number of times.
	pub(crate) fn parse(
		text: &'a str,
		single: &[&'static str],
		multiple: &[&'static str],
	) -> Result<Self, FieldError> {
		let mut fields: Vec<Field<'a>> = Vec::new();
		for (content, line) in text.lines().zip(1..) {
			let (name, value) = content.split_once(" = ").ok_or(FieldError::Syntax { line })?;
			let known = |keys: &[&'static str]| keys.iter().copied().find(|key| *key == name);
			let key = if let Some(key) = known(single) {
				if fields.iter().any(|field| field.key == key) {
					return Err(FieldError::Repeated { line, key });
				}
				key
			} else {
				known(multiple).ok_or(FieldError::UnknownKey { line })?
			};
			fields.push(Field { line, key, value });
		}
		Ok(Self(fields))
	}

	/// Returns the first line with `key`, which must be present.
	pub(crate) fn get(&self, key: &'static str) -> Result<Field<'a>, FieldError> {
		self.all(key).next().ok_or(FieldError::Missing { key })
	}

	/// Returns every line with `key`.
	pub(crate) fn all(&self, key: &'static str) -> impl Iterator<Item = Field<'a>> {
		self.0.iter().copied().filter(move |field| field.key == key)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn error(text: &str) -> Option<FieldError> {
		Fields::parse(text, &["a", "b"], &["m"]).err()
	}

	#[test]
	fn accepts_known_keys_in_any_order() -> Result<(), FieldError> {
		let fields = Fields::parse("m = 1\nb = 2\r\nm = 3\na = 4", &["a", "b"], &["m"])?;
		assert_eq!(fields.get("a")?.number(), Ok(4u8));
		assert_eq!(fields.get("b")?.number(), Ok(2u8));
		assert!(fields.all("m").map(|field| field.value).eq(["1", "3"]));
		Ok(())
	}

	#[test]
	fn rejects_malformed_text() {
		for text in ["\n", "a=1", "a", "a =", "a = ", "# a"] {
			let result =
				Fields::parse(text, &["a"], &[]).and_then(|fields| fields.get("a")?.number::<u8>());
			assert!(result.is_err(), "{text:?}");
		}
		assert_eq!(error("a = 1\n\nb = 2"), Some(FieldError::Syntax { line: 2 }));
		assert_eq!(error("a = 1\nc = 2"), Some(FieldError::UnknownKey { line: 2 }));
		assert_eq!(error(" a = 1"), Some(FieldError::UnknownKey { line: 1 }));
		assert_eq!(error("a = 1\na = 1"), Some(FieldError::Repeated { line: 2, key: "a" }));
	}

	#[test]
	fn reports_missing_key() {
		let result = Fields::parse("", &["a"], &[]).and_then(|fields| fields.get("a").map(|_| ()));
		assert_eq!(result, Err(FieldError::Missing { key: "a" }));
	}
}
