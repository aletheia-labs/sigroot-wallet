use std::fmt;

/// Amount in wei, displayed in ETH and wei.
pub(crate) struct Wei(pub(crate) u128);

impl fmt::Display for Wei {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		let whole = self.0 / 1_000_000_000_000_000_000;
		let fraction = format!("{:018}", self.0 % 1_000_000_000_000_000_000);
		write!(f, "{whole}{} ETH ({} wei)", Fraction(&fraction), self.0)
	}
}

/// Amount in satoshi, displayed in BTC and satoshi.
pub(crate) struct Sat(pub(crate) u64);

impl fmt::Display for Sat {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		let whole = self.0 / 100_000_000;
		let fraction = format!("{:08}", self.0 % 100_000_000);
		write!(f, "{whole}{} BTC ({} sat)", Fraction(&fraction), self.0)
	}
}

/// Digits after the decimal point, displayed with the point and without trailing zeros.
struct Fraction<'a>(&'a str);

impl fmt::Display for Fraction<'_> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self.0.trim_end_matches('0') {
			"" => Ok(()),
			digits => write!(f, ".{digits}"),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn displays_eth_and_wei() {
		for (wei, expected) in [
			(0, "0 ETH (0 wei)"),
			(1, "0.000000000000000001 ETH (1 wei)"),
			(420_000_000_000_000, "0.00042 ETH (420000000000000 wei)"),
			(1_000_000_000_000_000_000, "1 ETH (1000000000000000000 wei)"),
			(10_500_000_000_000_000_000, "10.5 ETH (10500000000000000000 wei)"),
			(
				u128::MAX,
				"340282366920938463463.374607431768211455 ETH (340282366920938463463374607431768211455 wei)",
			),
		] {
			assert_eq!(Wei(wei).to_string(), expected);
		}
	}

	#[test]
	fn displays_btc_and_sat() {
		for (sat, expected) in [
			(0, "0 BTC (0 sat)"),
			(1, "0.00000001 BTC (1 sat)"),
			(29_000, "0.00029 BTC (29000 sat)"),
			(100_000_000, "1 BTC (100000000 sat)"),
			(2_100_000_000_000_000, "21000000 BTC (2100000000000000 sat)"),
		] {
			assert_eq!(Sat(sat).to_string(), expected);
		}
	}
}
