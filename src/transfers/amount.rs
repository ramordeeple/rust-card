use crate::app::error::{ApiError, Result};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::Number;

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Amount {
    Number(Number),
    Text(String),
}

impl Amount {
    pub(super) fn parse(self) -> Result<Decimal> {
        let text = match self {
            Self::Number(n) => n.to_string(),
            Self::Text(s) => s,
        };
        let invalid = || {
            ApiError::field(
                "amount",
                "Expected a positive amount with up to 13 integer digits and 2 decimal places",
            )
        };
        let mut value = if let Some((base, _)) = text.split_once(['e', 'E']) {
            Decimal::from_str_exact(base).map_err(|_| invalid())?;
            Decimal::from_scientific(&text)
        } else {
            Decimal::from_str_exact(&text)
        }
        .map_err(|_| invalid())?;
        if value <= Decimal::ZERO
            || value.scale() > 2
            || value >= Decimal::from(10_000_000_000_000_i64)
        {
            return Err(invalid());
        }
        value.rescale(2);
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn amounts_preserve_precision_and_reject_fractions_of_a_cent() -> anyhow::Result<()> {
        for input in [
            "0",
            "-1",
            "1.005",
            "0.0099999999999999999999999999999999999",
            "10000000000000",
        ] {
            assert!(
                serde_json::from_str::<Amount>(input)?.parse().is_err(),
                "{input}"
            );
        }
        for input in ["9999999999999.99", "0.01", "1e-2"] {
            assert!(
                serde_json::from_str::<Amount>(input)?.parse().is_ok(),
                "{input}"
            );
        }
        Ok(())
    }
}
