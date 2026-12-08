use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountBalance {
    pub id: Uuid,
    pub org_id: Uuid,
    pub account_id: Uuid,
    pub calendar_id: Option<Uuid>,
    pub org_unit_id: Option<Uuid>,
    pub cost_center_id: Option<Uuid>,
    pub currency_code: String,
    pub balance_key: String,
    pub opening_debit: Decimal,
    pub opening_credit: Decimal,
    pub period_debit: Decimal,
    pub period_credit: Decimal,
    pub base_opening_debit: Decimal,
    pub base_opening_credit: Decimal,
    pub base_period_debit: Decimal,
    pub base_period_credit: Decimal,
    pub updated_at: DateTime<Utc>,
}

impl AccountBalance {
    pub fn make_key(
        calendar_id: Option<Uuid>,
        org_unit_id: Option<Uuid>,
        cost_center_id: Option<Uuid>,
        currency_code: &str,
    ) -> String {
        let cal = calendar_id
            .map(|id| id.to_string())
            .unwrap_or_else(|| "ALL".to_string());
        let ou = org_unit_id
            .map(|id| id.to_string())
            .unwrap_or_else(|| "ALL".to_string());
        let cc = cost_center_id
            .map(|id| id.to_string())
            .unwrap_or_else(|| "ALL".to_string());
        format!("{}:{}:{}:{}", cal, ou, cc, currency_code.to_uppercase())
    }

    pub fn total_debit(&self) -> Decimal {
        self.opening_debit + self.period_debit
    }

    pub fn total_credit(&self) -> Decimal {
        self.opening_credit + self.period_credit
    }

    pub fn net_balance(&self) -> Decimal {
        self.total_debit() - self.total_credit()
    }

    pub fn base_total_debit(&self) -> Decimal {
        self.base_opening_debit + self.base_period_debit
    }

    pub fn base_total_credit(&self) -> Decimal {
        self.base_opening_credit + self.base_period_credit
    }

    pub fn base_net_balance(&self) -> Decimal {
        self.base_total_debit() - self.base_total_credit()
    }
}
