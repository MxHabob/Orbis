use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeeFrequency {
    Once,
    PerTerm,
    Monthly,
    Annual,
}

impl std::fmt::Display for FeeFrequency {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FeeFrequency::Once => write!(f, "once"),
            FeeFrequency::PerTerm => write!(f, "per_term"),
            FeeFrequency::Monthly => write!(f, "monthly"),
            FeeFrequency::Annual => write!(f, "annual"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeeTemplate {
    pub id: Uuid,
    pub org_id: Uuid,
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub category: String,
    pub default_amount: Decimal,
    pub currency_code: String,
    pub revenue_account_id: Uuid,
    pub receivable_account_id: Uuid,
    pub applicable_levels: Option<Vec<String>>,
    pub applicable_study_modes: Option<Vec<String>>,
    pub frequency: FeeFrequency,
    pub is_mandatory: bool,
    pub is_active: bool,
    #[serde(default)]
    pub tax_rate: Decimal,
    #[serde(default)]
    pub is_tax_inclusive: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Computes `(subtotal_amount, tax_amount, net_amount)` rounded to 2 decimal places.
/// When `is_tax_inclusive` is true, `net_amount = original_amount - discount_amount`
/// and tax is extracted from the discounted gross price.
pub fn calculate_fee_tax_breakdown(
    original_amount: Decimal,
    discount_amount: Decimal,
    tax_rate: Decimal,
    is_tax_inclusive: bool,
) -> (Decimal, Decimal, Decimal) {
    let base_after_discount = (original_amount - discount_amount).max(Decimal::ZERO);
    if tax_rate <= Decimal::ZERO || base_after_discount == Decimal::ZERO {
        let rounded = base_after_discount.round_dp(2);
        return (rounded, Decimal::ZERO, rounded);
    }
    let hundred = Decimal::from(100);
    if is_tax_inclusive {
        let gross = base_after_discount.round_dp(2);
        let divisor = Decimal::ONE + (tax_rate / hundred);
        let subtotal = (gross / divisor).round_dp(2);
        let tax = gross - subtotal;
        (subtotal, tax, gross)
    } else {
        let subtotal = base_after_discount.round_dp(2);
        let tax = (subtotal * tax_rate / hundred).round_dp(2);
        (subtotal, tax, subtotal + tax)
    }
}

#[cfg(test)]
mod tests {
    use super::calculate_fee_tax_breakdown;
    use rust_decimal::Decimal;

    #[test]
    fn yemen_zero_tax_leaves_net_unchanged() {
        let (sub, tax, net) = calculate_fee_tax_breakdown(
            Decimal::from(50_000),
            Decimal::from(5_000),
            Decimal::ZERO,
            false,
        );
        assert_eq!(sub, Decimal::from(45_000));
        assert_eq!(tax, Decimal::ZERO);
        assert_eq!(net, Decimal::from(45_000));
    }

    #[test]
    fn saudi_15_percent_exclusive_vat() {
        let (sub, tax, net) = calculate_fee_tax_breakdown(
            Decimal::from(1000),
            Decimal::from(100),
            Decimal::from(15),
            false,
        );
        assert_eq!(sub, Decimal::from(900));
        assert_eq!(tax, Decimal::from(135));
        assert_eq!(net, Decimal::from(1035));
    }

    #[test]
    fn saudi_15_percent_inclusive_vat_extracts_tax() {
        let (sub, tax, net) = calculate_fee_tax_breakdown(
            Decimal::from(1150),
            Decimal::ZERO,
            Decimal::from(15),
            true,
        );
        assert_eq!(sub, Decimal::from(1000));
        assert_eq!(tax, Decimal::from(150));
        assert_eq!(net, Decimal::from(1150));
    }

    #[test]
    fn egypt_14_percent_exclusive_vat() {
        let (sub, tax, net) = calculate_fee_tax_breakdown(
            Decimal::from(2000),
            Decimal::ZERO,
            Decimal::from(14),
            false,
        );
        assert_eq!(sub, Decimal::from(2000));
        assert_eq!(tax, Decimal::from(280));
        assert_eq!(net, Decimal::from(2280));
    }
}
