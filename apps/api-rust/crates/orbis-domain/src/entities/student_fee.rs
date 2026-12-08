use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeeStatus {
    Pending,
    PartiallyPaid,
    Paid,
    Overdue,
    Cancelled,
    Refunded,
}

impl std::fmt::Display for FeeStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FeeStatus::Pending => write!(f, "pending"),
            FeeStatus::PartiallyPaid => write!(f, "partially_paid"),
            FeeStatus::Paid => write!(f, "paid"),
            FeeStatus::Overdue => write!(f, "overdue"),
            FeeStatus::Cancelled => write!(f, "cancelled"),
            FeeStatus::Refunded => write!(f, "refunded"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentFee {
    pub id: Uuid,
    pub org_id: Uuid,
    pub period_id: Uuid,
    pub student_id: Uuid,
    pub enrollment_id: Option<Uuid>,
    pub fee_template_id: Uuid,
    pub original_amount: Decimal,
    pub discount_amount: Decimal,
    #[serde(default)]
    pub subtotal_amount: Decimal,
    #[serde(default)]
    pub tax_rate: Decimal,
    #[serde(default)]
    pub tax_amount: Decimal,
    pub net_amount: Decimal,
    pub paid_amount: Decimal,
    pub balance_due: Decimal,
    pub status: FeeStatus,
    pub due_date: NaiveDate,
    pub discount_details: Option<serde_json::Value>,
    pub installment_number: Option<u32>,
    #[serde(default, skip_serializing)]
    pub billing_key: Option<String>,
    pub notes: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct StudentFeeCurrencySummary {
    pub currency: String,
    pub due: Decimal,
    pub paid: Decimal,
    pub balance: Decimal,
}

#[derive(Debug, Clone)]
pub struct FinanceCurrencyOverview {
    pub currency: String,
    pub due: Decimal,
    pub paid: Decimal,
    pub balance: Decimal,
    pub receipts_total: Decimal,
    pub collection_rate: u32,
}

#[derive(Debug, Clone)]
pub struct BranchReceivableOverview {
    pub id: Uuid,
    pub name: String,
    pub name_ar: Option<String>,
    pub balance: Decimal,
    pub currency: String,
}

#[derive(Debug, Clone)]
pub struct OverdueDebtorOverview {
    pub student_id: Uuid,
    pub student_number: Option<String>,
    pub student_name: String,
    pub student_name_ar: Option<String>,
    pub class_name: Option<String>,
    pub class_name_ar: Option<String>,
    pub remaining: Decimal,
    pub days_late: i64,
    pub due_date: String,
    pub currency: String,
}

#[derive(Debug, Clone, Default, serde::Serialize, utoipa::ToSchema)]
pub struct TreasuryMovement {
    pub debits: Decimal,
    pub credits: Decimal,
    pub net: Decimal,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct TreasuryPeriod {
    pub date: String,
    pub movement: TreasuryMovement,
}

#[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
pub struct TreasuryCurrencyOverview {
    pub currency: String,
    pub totals: TreasuryMovement,
    pub periods: Vec<TreasuryPeriod>,
    pub daily: bool,
    pub chart_max: Decimal,
}

#[derive(Debug, Clone, Default)]
pub struct FinanceOverviewSummary {
    pub treasury: Vec<TreasuryCurrencyOverview>,
    pub summaries_by_currency: Vec<FinanceCurrencyOverview>,
    pub branch_receivables: Vec<BranchReceivableOverview>,
    pub overdue_debtors: Vec<OverdueDebtorOverview>,
}

impl StudentFee {
    pub fn apply_payment(&mut self, payment_amount: Decimal) {
        self.paid_amount += payment_amount;
        if self.paid_amount >= self.net_amount {
            self.balance_due = Decimal::ZERO;
            self.status = FeeStatus::Paid;
        } else if self.paid_amount > Decimal::ZERO {
            self.balance_due = self.net_amount - self.paid_amount;
            self.status = FeeStatus::PartiallyPaid;
        }
        self.updated_at = Utc::now();
    }
}
