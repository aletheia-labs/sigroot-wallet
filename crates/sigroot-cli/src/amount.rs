use std::fmt;

/// Amount in wei, displayed in ETH and wei.
pub(crate) struct Wei(pub(crate) u128);

impl fmt::Display for Wei {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		let whole = self.0 / 1_000_000_000_000_000_000;
		let fraction = format!("{:018}", self.0 % 1_000_000_000_000_000_000);
		let fraction = fraction.trim_end_matches('0');
		let point = if fraction.is_empty() { "" } else { "." };
		write!(f, "{whole}{point}{fraction} ETH ({} wei)", self.0)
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
}
