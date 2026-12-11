use crate::context::RequestContext;
use crate::ports::gateways::{NotificationPort, PaymentGatewayPort};
use crate::ports::iam::PermissionCheckerPort;
use crate::ports::repositories::{
    AcademicCalendarRepository, AcademicPeriodRepository, AccountBalanceRepository,
    AccountRepository, CostCenterRepository, CurrencyRepository, DiscountTemplateRepository,
    EmployeeFilter, EmployeeRepository, EnrollmentRepository, FeeTemplateRepository,
    GatewayPaymentPlan, JournalEntryRepository, OrgUnitRepository, OrganizationRepository,
    PaymentRepository, PolicyRepository, StudentFeeRepository, StudentRepository,
};
use chrono::{NaiveDate, TimeZone, Utc};
use orbis_domain::entities::academic_calendar::AcademicCalendarStatus;
use orbis_domain::entities::account::{Account, AccountType};
use orbis_domain::entities::account_balance::AccountBalance;
use orbis_domain::entities::cost_center::CostCenter;
use orbis_domain::entities::discount_template::{DiscountTemplate, DiscountType};
use orbis_domain::entities::enrollment::{EnrollmentStatus, StudyMode};
use orbis_domain::entities::fee_template::{FeeFrequency, FeeTemplate};
use orbis_domain::entities::journal_entry::{JournalEntry, JournalEntryLine, JournalPostingStatus};
use orbis_domain::entities::payment::{Payment, PaymentMethod};
use orbis_domain::entities::student_fee::{FeeStatus, StudentFee};
use orbis_domain::errors::DomainError;
use orbis_domain::iam::permission::Permission;
use orbis_domain::queries::filters::{PaginatedList, PaymentFilter, StudentFeeFilter};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};
use uuid::Uuid;

fn gateway_amount(amount: Decimal) -> Result<f64, DomainError> {
    rust_decimal::prelude::ToPrimitive::to_f64(&amount).ok_or_else(|| {
        DomainError::Validation("Payment amount cannot be represented by the gateway".into())
    })
}

fn payment_day_start(
    date: NaiveDate,
    timezone: chrono_tz::Tz,
) -> Result<chrono::DateTime<Utc>, DomainError> {
    let midnight = date.and_hms_opt(0, 0, 0).expect("midnight is a valid time");
    if let Some(start) = timezone.from_local_datetime(&midnight).earliest() {
        return Ok(start.with_timezone(&Utc));
    }
    // Some timezones advance the clock at midnight, skipping the start of the day.
    chrono_tz::GapInfo::new(&midnight, &timezone)
        .and_then(|gap| gap.end)
        .map(|start| start.with_timezone(&Utc))
        .ok_or_else(|| {
            DomainError::Validation("Invalid payment date in organization timezone".into())
        })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TreasuryKind {
    Cash,
    Bank,
}

fn treasury_kind(account: &Account) -> Option<TreasuryKind> {
    if account.account_type != AccountType::Asset {
        return None;
    }
    match account.sub_type.as_deref() {
        Some(kind) if kind.eq_ignore_ascii_case("cash") => Some(TreasuryKind::Cash),
        Some(kind) if kind.eq_ignore_ascii_case("bank") => Some(TreasuryKind::Bank),
        _ => match account.code.as_str() {
            "110101" => Some(TreasuryKind::Cash),
            "110102" | "110103" | "110104" => Some(TreasuryKind::Bank),
            _ => None,
        },
    }
}

fn is_cash_or_bank_treasury(account: &Account, org_id: Uuid) -> bool {
    account.org_id == org_id && account.is_active && treasury_kind(account).is_some()
}

fn validate_treasury_method(account: &Account, method: PaymentMethod) -> Result<(), DomainError> {
    let required = match method {
        PaymentMethod::Cash => TreasuryKind::Cash,
        PaymentMethod::BankTransfer
        | PaymentMethod::Check
        | PaymentMethod::CreditCard
        | PaymentMethod::Mada
        | PaymentMethod::ApplePay => TreasuryKind::Bank,
        PaymentMethod::Other => return Ok(()),
    };
    if treasury_kind(account) != Some(required) {
        return Err(DomainError::Validation(
            "The selected treasury does not match the payment method".into(),
        ));
    }
    Ok(())
}

fn assigned_cash_account(
    settings: &orbis_domain::entities::settings::FinanceSettings,
    ctx: &RequestContext,
) -> Option<Uuid> {
    settings
        .cashier_cash_accounts
        .as_ref()?
        .get(&ctx.user_id()?)
        .copied()
}

fn validate_account_identity(code: &str, name: &str) -> Result<(), DomainError> {
    if code.is_empty() || code.contains('/') || name.is_empty() {
        return Err(DomainError::Validation(
            "Account requires a valid code and name".into(),
        ));
    }
    Ok(())
}

fn validate_new_account_parent(
    parent: &Account,
    fixed_account_ids: &HashSet<Uuid>,
) -> Result<(), DomainError> {
    if !parent.is_active
        || fixed_account_ids.contains(&parent.id)
        || parent.entity_id.is_some()
        || parent.entity_type.is_some()
        || matches!(
            parent.sub_type.as_deref(),
            Some("cash" | "bank" | "gateway_clearing")
        )
    {
        return Err(DomainError::Validation(
            "Select an active parent that is not reserved for posting".into(),
        ));
    }
    Ok(())
}

fn validate_account_subtype(
    account_type: AccountType,
    subtype: Option<&str>,
) -> Result<(), DomainError> {
    let expected = match subtype {
        Some("cash" | "bank" | "customer" | "gateway_clearing") => AccountType::Asset,
        Some("supplier") => AccountType::Liability,
        Some("owner") => AccountType::Equity,
        Some("gateway_fee") => AccountType::Expense,
        _ => return Ok(()),
    };
    if account_type != expected {
        return Err(DomainError::Validation(format!(
            "Account subtype requires the {} category",
            expected
        )));
    }
    Ok(())
}

fn validate_cashier_account(
    account: &Account,
    assignment: Option<Uuid>,
) -> Result<(), DomainError> {
    if treasury_kind(account) == Some(TreasuryKind::Cash)
        && assignment.is_some_and(|assigned| assigned != account.id)
    {
        return Err(DomainError::Unauthorized(
            "You may only post to your assigned cash account".into(),
        ));
    }
    Ok(())
}

fn is_gateway_clearing_account(account: &Account) -> bool {
    account.account_type == AccountType::Asset
        && (account.code == "110107" || account.sub_type.as_deref() == Some("gateway_clearing"))
}

fn account_accepts_currency(account: &Account, currency_code: &str) -> bool {
    if account.allow_multi_currency {
        return true;
    }
    match account.currency_code.as_deref() {
        Some(c) if !c.trim().is_empty() => c.eq_ignore_ascii_case(currency_code),
        _ => true,
    }
}

fn resolve_account_currency(account: &Account, fallback: &str) -> String {
    account
        .currency_code
        .as_deref()
        .filter(|c| !c.trim().is_empty())
        .unwrap_or(fallback)
        .to_string()
}

fn is_receivable_account(account: &Account, org_id: Uuid, currency_code: &str) -> bool {
    account.org_id == org_id
        && account.is_active
        && !is_cash_or_bank_treasury(account, org_id)
        && account_accepts_currency(account, currency_code)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FeeAssessment {
    Registration,
    Recurring,
    Current,
}

pub(crate) fn fee_template_matches(
    template: &FeeTemplate,
    section_level: Option<&str>,
    study_mode: StudyMode,
) -> bool {
    template.applicable_levels.as_ref().is_none_or(|levels| {
        levels.is_empty()
            || section_level.is_some_and(|level| {
                levels
                    .iter()
                    .any(|allowed| allowed.trim().eq_ignore_ascii_case(level.trim()))
            })
    }) && template
        .applicable_study_modes
        .as_ref()
        .is_none_or(|modes| {
            modes.is_empty()
                || modes
                    .iter()
                    .any(|allowed| allowed.trim().eq_ignore_ascii_case(&study_mode.to_string()))
        })
}

fn fee_cycle(
    frequency: FeeFrequency,
    year: Option<Uuid>,
    period_id: Uuid,
    periods: &[orbis_domain::entities::academic_period::AcademicPeriod],
    at: chrono::DateTime<Utc>,
    month: &str,
) -> Option<String> {
    Some(match frequency {
        FeeFrequency::Once => "once".into(),
        FeeFrequency::Monthly => format!("month:{month}"),
        FeeFrequency::Annual => year.map_or_else(
            || format!("period:{period_id}"),
            |year| format!("year:{year}"),
        ),
        FeeFrequency::PerTerm => {
            let anchor = periods.iter().find(|period| period.id == period_id);
            let term = anchor
                .filter(|period| period.period_type.is_term())
                .or_else(|| {
                    let parent = anchor.and_then(|period| period.parent_id);
                    periods
                        .iter()
                        .find(|period| period.period_type.is_term() && Some(period.id) == parent)
                })
                .or_else(|| {
                    periods
                        .iter()
                        .filter(|period| {
                            period.period_type.is_term()
                                && period.start_date <= at
                                && at <= period.end_date
                        })
                        .max_by_key(|period| (period.start_date, period.id))
                })?;
            format!("period:{}", term.id)
        }
    })
}

fn already_in_fee_cycle(
    fee: &StudentFee,
    key: &str,
    cycle: &str,
    enrollment_period: Uuid,
    periods: &[orbis_domain::entities::academic_period::AcademicPeriod],
    timezone: chrono_tz::Tz,
) -> bool {
    // Once a cycle was billed, retries must not revive a cancelled or refunded invoice.
    if fee.billing_key.as_deref() == Some(key) || cycle == "once" {
        return true;
    }
    if fee.installment_number.is_some_and(|number| number != 1) {
        return false;
    }
    if let Some(month) = cycle.strip_prefix("month:") {
        return !fee
            .billing_key
            .as_deref()
            .is_some_and(|key| key.contains(":month:"))
            && fee
                .created_at
                .with_timezone(&timezone)
                .format("%Y-%m")
                .to_string()
                == month;
    }
    if cycle.starts_with("year:") {
        return fee.period_id == enrollment_period
            || periods.iter().any(|period| period.id == fee.period_id);
    }
    let Some(term) = cycle
        .strip_prefix("period:")
        .and_then(|id| Uuid::parse_str(id).ok())
    else {
        return false;
    };
    if let Some(billed_term) = fee
        .billing_key
        .as_deref()
        .and_then(|key| key.rsplit_once(":period:"))
        .and_then(|(_, id)| Uuid::parse_str(id).ok())
        && periods
            .iter()
            .any(|period| period.id == billed_term && period.period_type.is_term())
    {
        return billed_term == term;
    }
    fee.billing_key.is_none() && fee.period_id == term
        || periods.iter().any(|period| {
            period.id == term
                && period.start_date <= fee.created_at
                && fee.created_at <= period.end_date
                && (fee.period_id == enrollment_period
                    || period.id == fee.period_id
                    || periods.iter().any(|subperiod| {
                        subperiod.id == fee.period_id && subperiod.parent_id == Some(term)
                    }))
        })
}

fn parse_fee_frequency(value: &str) -> Result<FeeFrequency, DomainError> {
    match value.trim().to_ascii_lowercase().as_str() {
        "once" => Ok(FeeFrequency::Once),
        "monthly" => Ok(FeeFrequency::Monthly),
        "termly" | "per_term" => Ok(FeeFrequency::PerTerm),
        "yearly" | "annual" => Ok(FeeFrequency::Annual),
        _ => Err(DomainError::Validation(format!(
            "Unsupported fee frequency '{}'",
            value
        ))),
    }
}

async fn validate_fee_template_accounts(
    accounts: &dyn AccountRepository,
    template: &FeeTemplate,
) -> Result<(), DomainError> {
    let receivable = accounts
        .find_by_id(template.receivable_account_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Receivable account not found".into()))?;
    let revenue = accounts
        .find_by_id(template.revenue_account_id)
        .await?
        .ok_or_else(|| DomainError::NotFound("Revenue account not found".into()))?;
    if receivable.org_id != template.org_id
        || receivable.account_type != AccountType::Asset
        || !receivable.is_active
        || !account_accepts_currency(&receivable, &template.currency_code)
    {
        return Err(DomainError::Validation(
            "The receivable account must be active, an asset, and accept the fee currency in this organization".into(),
        ));
    }
    if revenue.org_id != template.org_id
        || revenue.account_type != AccountType::Revenue
        || !revenue.is_active
        || !account_accepts_currency(&revenue, &template.currency_code)
    {
        return Err(DomainError::Validation(
            "The revenue account must be active, revenue, and accept the fee currency in this organization".into()));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountPurpose {
    MainCashbox,                 // 110101
    MainBank,                    // 110102
    PettyCash,                   // 110108
    ElectronicGatewayClearing,   // 110107
    StudentReceivableTuition,    // 110301
    StudentReceivableTransport,  // 110302
    StudentReceivableActivities, // 110304
    CorporateReceivable,         // 110305
    EmployeeAdvance,             // 110306
    VatInputRecoverable,         // 110401
    VendorPayable,               // 210101
    ServiceContractorPayable,    // 210102
    GeneralSupplierPayable,      // 210103
    SalariesPayable,             // 210201
    AllowancesPayable,           // 210202
    SocialInsuranceGosiPayable,  // 210203
    EndOfServiceProvision,       // 210204
    UnearnedTuition,             // 210601
    VatOutputPayable,            // 210401
    TuitionRevenue,              // 410101
    TransportRevenue,            // 410201
    BooksRevenue,                // 410202
    RegistrationRevenue,         // 410203
    SiblingDiscount,             // 410301
    MeritScholarship,            // 410302
    StaffChildDiscount,          // 410303
    EarlyPaymentDiscount,        // 410304
    AcademicSalariesExpense,     // 510101
    AdminSalariesExpense,        // 520101
    BankGatewayFeesExpense,      // 590108
}

impl AccountPurpose {
    const ALL: [Self; 30] = [
        Self::MainCashbox,
        Self::MainBank,
        Self::PettyCash,
        Self::ElectronicGatewayClearing,
        Self::StudentReceivableTuition,
        Self::StudentReceivableTransport,
        Self::StudentReceivableActivities,
        Self::CorporateReceivable,
        Self::EmployeeAdvance,
        Self::VatInputRecoverable,
        Self::VendorPayable,
        Self::ServiceContractorPayable,
        Self::GeneralSupplierPayable,
        Self::SalariesPayable,
        Self::AllowancesPayable,
        Self::SocialInsuranceGosiPayable,
        Self::EndOfServiceProvision,
        Self::UnearnedTuition,
        Self::VatOutputPayable,
        Self::TuitionRevenue,
        Self::TransportRevenue,
        Self::BooksRevenue,
        Self::RegistrationRevenue,
        Self::SiblingDiscount,
        Self::MeritScholarship,
        Self::StaffChildDiscount,
        Self::EarlyPaymentDiscount,
        Self::AcademicSalariesExpense,
        Self::AdminSalariesExpense,
        Self::BankGatewayFeesExpense,
    ];
}

fn resolve_default_account_from_accounts(
    accounts: &[Account],
    purpose: AccountPurpose,
) -> Option<&Account> {
    let parent_account_ids: HashSet<Uuid> = accounts
        .iter()
        .filter_map(|account| account.parent_id)
        .collect();
    let posting_accounts: Vec<&Account> = accounts
        .iter()
        .filter(|account| {
            account.is_active
                && account.entity_id.is_none()
                && !account.code.contains("-STU-")
                && !account.is_control_account
                && !parent_account_ids.contains(&account.id)
        })
        .collect();

    match purpose {
        AccountPurpose::MainCashbox => posting_accounts.iter().copied().find(|account| {
            account.code == "110101"
                || account.code.starts_with("1101")
                || account.sub_type.as_deref() == Some("cash")
        }),
        AccountPurpose::MainBank => posting_accounts.iter().copied().find(|account| {
            account.code == "110102" || account.sub_type.as_deref() == Some("bank")
        }),
        AccountPurpose::PettyCash => posting_accounts
            .iter()
            .copied()
            .find(|account| account.code == "110108"),
        AccountPurpose::ElectronicGatewayClearing => posting_accounts
            .iter()
            .copied()
            .find(|account| is_gateway_clearing_account(account)),
        AccountPurpose::StudentReceivableTuition => posting_accounts
            .iter()
            .copied()
            .filter(|account| {
                account.account_type == AccountType::Asset && account.code.starts_with("1103")
            })
            .min_by_key(|account| match account.code.as_str() {
                "110301" => (0, account.code.as_str()),
                "1103" => (1, account.code.as_str()),
                _ => (2, account.code.as_str()),
            }),
        AccountPurpose::StudentReceivableTransport => posting_accounts
            .iter()
            .copied()
            .find(|account| account.code == "110302" || account.code == "110301"),
        AccountPurpose::StudentReceivableActivities => posting_accounts
            .iter()
            .copied()
            .find(|account| account.code == "110304" || account.code == "110301"),
        AccountPurpose::CorporateReceivable => posting_accounts
            .iter()
            .copied()
            .find(|account| account.code == "110305" || account.code == "110301"),
        AccountPurpose::EmployeeAdvance => posting_accounts
            .iter()
            .copied()
            .find(|account| account.code == "110306"),
        AccountPurpose::VatInputRecoverable => posting_accounts.iter().copied().find(|account| {
            matches!(account.code.as_str(), "110401" | "1108" | "110501")
                || (account.account_type == AccountType::Asset
                    && account.sub_type.as_deref() == Some("vat_input"))
        }),
        AccountPurpose::VendorPayable => posting_accounts.iter().copied().find(|account| {
            account.code == "210101"
                || account.code == "2101"
                || (account.account_type == AccountType::Liability
                    && account.code.starts_with("2101"))
        }),
        AccountPurpose::ServiceContractorPayable => posting_accounts
            .iter()
            .copied()
            .find(|account| account.code == "210102" || account.code == "210101"),
        AccountPurpose::GeneralSupplierPayable => posting_accounts
            .iter()
            .copied()
            .find(|account| account.code == "210103" || account.code == "210101"),
        AccountPurpose::SalariesPayable => posting_accounts
            .iter()
            .copied()
            .filter(|account| account.account_type == AccountType::Liability)
            .filter(|account| matches!(account.code.as_str(), "210201" | "2102"))
            .max_by_key(|account| account.code.len()),
        AccountPurpose::AllowancesPayable => posting_accounts
            .iter()
            .copied()
            .find(|account| account.code == "210202" || account.code == "210201"),
        AccountPurpose::SocialInsuranceGosiPayable => posting_accounts
            .iter()
            .copied()
            .find(|account| account.code == "210203"),
        AccountPurpose::EndOfServiceProvision => posting_accounts
            .iter()
            .copied()
            .find(|account| account.code == "210204" || account.code == "210201"),
        AccountPurpose::UnearnedTuition => posting_accounts.iter().copied().find(|account| {
            account.code == "210601" && account.account_type == AccountType::Liability
        }),
        AccountPurpose::VatOutputPayable => posting_accounts
            .iter()
            .copied()
            .filter(|account| {
                matches!(account.code.as_str(), "210501" | "210401" | "210506")
                    || (account.account_type == AccountType::Liability
                        && account.sub_type.as_deref() == Some("vat_output"))
            })
            .min_by_key(|account| match account.code.as_str() {
                "210501" => 0,
                "210506" => 1,
                "210401" => 2,
                _ => 3,
            }),
        AccountPurpose::TuitionRevenue => posting_accounts.iter().copied().find(|account| {
            account.code == "410101"
                || account.code == "4101"
                || (account.account_type == AccountType::Revenue
                    && account.code.starts_with("4101"))
        }),
        AccountPurpose::TransportRevenue => posting_accounts
            .iter()
            .copied()
            .find(|account| account.code == "410201" || account.code == "410101"),
        AccountPurpose::BooksRevenue => posting_accounts
            .iter()
            .copied()
            .find(|account| account.code == "410202" || account.code == "410101"),
        AccountPurpose::RegistrationRevenue => posting_accounts
            .iter()
            .copied()
            .find(|account| account.code == "410203" || account.code == "410101"),
        AccountPurpose::SiblingDiscount => posting_accounts
            .iter()
            .copied()
            .find(|account| account.code == "410301" || account.code.starts_with("4103")),
        AccountPurpose::MeritScholarship => posting_accounts
            .iter()
            .copied()
            .find(|account| account.code == "410302" || account.code == "410301"),
        AccountPurpose::StaffChildDiscount => posting_accounts
            .iter()
            .copied()
            .find(|account| account.code == "410303" || account.code == "410301"),
        AccountPurpose::EarlyPaymentDiscount => posting_accounts
            .iter()
            .copied()
            .find(|account| account.code == "410304" || account.code == "410301"),
        AccountPurpose::AcademicSalariesExpense => {
            posting_accounts.iter().copied().find(|account| {
                account.code == "510101"
                    || account.code == "5101"
                    || (account.account_type == AccountType::Expense
                        && account.code.starts_with("51"))
            })
        }
        AccountPurpose::AdminSalariesExpense => posting_accounts.iter().copied().find(|account| {
            account.code == "520101"
                || account.code == "5201"
                || (account.account_type == AccountType::Expense && account.code.starts_with("52"))
        }),
        AccountPurpose::BankGatewayFeesExpense => {
            posting_accounts.iter().copied().find(|account| {
                account.account_type == AccountType::Expense
                    && (account.code == "590108"
                        || account.sub_type.as_deref() == Some("gateway_fee"))
            })
        }
    }
}

fn resolved_purpose_account_ids(accounts: &[Account]) -> Vec<Option<Uuid>> {
    AccountPurpose::ALL
        .iter()
        .map(|purpose| {
            resolve_default_account_from_accounts(accounts, *purpose).map(|account| account.id)
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceiptAllocationInput {
    pub account_id: Uuid,
    pub amount: Decimal,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisbursementLineInput {
    pub beneficiary_account_id: Uuid,
    pub amount: Decimal,
    pub notes: Option<String>,
    #[serde(default)]
    pub cost_center_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisbursementInput {
    #[serde(default)]
    pub additional_lines: Vec<DisbursementLineInput>,
    pub treasury_account_id: Uuid,
    pub beneficiary_account_id: Uuid,
    pub amount: Decimal,
    pub currency_code: Option<String>,
    pub payment_method: PaymentMethod,
    pub reference: Option<String>,
    pub beneficiary_name: Option<String>,
    pub beneficiary_type: Option<String>, // e.g. "vendor", "employee", "student", "general"
    pub beneficiary_id: Option<Uuid>,
    pub notes: Option<String>,
    pub voucher_date: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub org_unit_id: Option<Uuid>,
    #[serde(default)]
    pub cost_center_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateSubAccountInput {
    pub parent_id: Option<Uuid>,
    pub parent_code: Option<String>,
    pub code: Option<String>,
    pub name: String,
    pub name_ar: Option<String>,
    pub entity_type: Option<String>, // "student", "vendor", "employee", "sponsor", "cashbox", "bank"
    pub entity_id: Option<Uuid>,
    pub currency_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatementFilter {
    pub account_id: Option<Uuid>,
    pub entity_type: Option<String>,
    pub entity_id: Option<Uuid>,
    pub start_date: Option<chrono::NaiveDate>,
    pub end_date: Option<chrono::NaiveDate>,
    pub currency_code: Option<String>,
    #[serde(default)]
    pub all_currencies: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatementTransactionItem {
    pub id: Uuid,
    pub date: chrono::NaiveDate,
    pub reference_number: String,
    pub source_type: String,
    pub source_id: Option<Uuid>,
    pub description: String,
    pub description_ar: Option<String>,
    pub debit: Decimal,
    pub credit: Decimal,
    pub running_balance: Decimal,
    pub contra_account_name: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StatementCurrencyBreakdown {
    pub currency: String,
    pub opening_balance: Decimal,
    pub total_debit: Decimal,
    pub total_credit: Decimal,
    pub closing_balance: Decimal,
    pub transactions: Vec<StatementTransactionItem>,
}

impl StatementCurrencyBreakdown {
    fn record_movement(&mut self, debit: Decimal, credit: Decimal, before_start: bool) {
        let movement = debit - credit;
        self.closing_balance += movement;
        if before_start {
            self.opening_balance += movement;
        } else {
            self.total_debit += debit;
            self.total_credit += credit;
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatementResponse {
    pub account_id: Option<Uuid>,
    pub account_code: Option<String>,
    pub account_name: Option<String>,
    pub account_name_ar: Option<String>,
    pub entity_type: Option<String>,
    pub entity_id: Option<Uuid>,
    pub currency: String,
    pub opening_balance: Decimal,
    pub total_debit: Decimal,
    pub total_credit: Decimal,
    pub closing_balance: Decimal,
    pub transactions: Vec<StatementTransactionItem>,
    pub currency_breakdown: Option<Vec<StatementCurrencyBreakdown>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayrollItemInput {
    pub employee_id: Uuid,
    pub employee_name: String,
    pub is_academic: bool,
    pub base_salary: Decimal,
    pub allowances: Decimal,
    pub deductions: Decimal,
    #[serde(default)]
    pub other_withholdings: Decimal,
    pub gosi_deduction: Decimal,
    pub net_salary: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostPayrollInput {
    pub payroll_period: String, // e.g. "2026-10"
    pub accounting_date: chrono::NaiveDate,
    pub items: Vec<PayrollItemInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettleGatewayPayoutInput {
    pub clearing_account_id: Option<Uuid>,
    pub bank_account_id: Uuid,
    pub gross_amount: Decimal,
    pub fee_amount: Decimal,
    pub net_amount: Decimal,
    pub payout_reference: String,
    pub accounting_date: Option<chrono::NaiveDate>,
}

fn parse_payroll_month(value: &str) -> Result<NaiveDate, DomainError> {
    NaiveDate::parse_from_str(&format!("{value}-01"), "%Y-%m-%d")
        .ok()
        .filter(|date| date.format("%Y-%m").to_string() == value)
        .ok_or_else(|| DomainError::Validation("Payroll period must use YYYY-MM".into()))
}

// The primary key makes retries and simultaneous postings compete for one
// insert. A replacement after a reversal receives a new deterministic key.
fn finance_record_id(scope: &[u8], keys: &[&[u8]], mut reversed_ids: Vec<Uuid>) -> Uuid {
    let mut digest = Sha256::new();
    digest.update(scope);
    for key in keys {
        digest.update((key.len() as u64).to_be_bytes());
        digest.update(key);
    }
    reversed_ids.sort_unstable();
    for id in reversed_ids {
        digest.update(id.as_bytes());
    }
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&digest.finalize()[..16]);
    uuid::Builder::from_custom_bytes(bytes).into_uuid()
}

/// Legacy vouchers omitted employee allocations. Treat a voucher as fully
/// allocated only when one accrual and one voucher prove the exact split.
fn legacy_payroll_statement_line(
    entries: &[JournalEntry],
    voucher: &JournalEntry,
    employee_id: Uuid,
) -> Option<JournalEntryLine> {
    let period = voucher.reference_number.strip_prefix("PAYROLL-DISB-")?;
    let posted = |entry: &JournalEntry| {
        !entry.is_reversed
            && matches!(
                entry.status,
                JournalPostingStatus::Posted | JournalPostingStatus::Reconciled
            )
    };
    if voucher.source_type != "disbursement_voucher" || !posted(voucher) {
        return None;
    }
    if voucher.lines.len() != 2 || voucher.debit_account_id == voucher.credit_account_id {
        return None;
    }
    let payable = voucher
        .lines
        .iter()
        .find(|line| line.account_id == voucher.debit_account_id)?;
    let treasury = voucher
        .lines
        .iter()
        .find(|line| line.account_id == voucher.credit_account_id)?;
    if payable.entity_type.as_deref() != Some("employee_payroll")
        || payable.entity_id.is_some()
        || payable.account_id != voucher.debit_account_id
        || payable.debit_amount != voucher.amount
        || payable.credit_amount != Decimal::ZERO
        || treasury.account_id != voucher.credit_account_id
        || treasury.credit_amount != voucher.amount
        || treasury.debit_amount != Decimal::ZERO
    {
        return None;
    }

    let accrual_reference = format!("PAYROLL-{period}");
    let mut accruals = entries.iter().filter(|entry| {
        entry.source_type == "payroll_accrual" && entry.reference_number == accrual_reference
    });
    let accrual = accruals.next()?;
    if accruals.next().is_some()
        || !posted(accrual)
        || accrual.accounting_date > voucher.accounting_date
        || !accrual
            .currency_code
            .eq_ignore_ascii_case(&voucher.currency_code)
        || accrual.credit_account_id != payable.account_id
        || entries.iter().any(|entry| {
            entry.id != voucher.id
                && entry.source_type == "disbursement_voucher"
                && (entry.reference_number == voucher.reference_number
                    || entry.source_id == Some(accrual.id))
        })
    {
        return None;
    }
    let mut allocations = BTreeMap::new();
    for line in accrual
        .lines
        .iter()
        .filter(|line| line.account_id == payable.account_id)
    {
        if line.debit_amount != Decimal::ZERO
            || line.entity_type.as_deref() != Some("employee")
            || !line
                .description
                .as_deref()
                .is_some_and(|description| description.starts_with("Net salary payable: "))
        {
            return None;
        }
        if line.credit_amount > Decimal::ZERO
            && allocations
                .insert(line.entity_id?, line.credit_amount)
                .is_some()
        {
            return None;
        }
    }
    if allocations
        .values()
        .copied()
        .try_fold(Decimal::ZERO, |sum, amount| sum.checked_add(amount))?
        != voucher.amount
    {
        return None;
    }
    Some(JournalEntryLine {
        id: finance_record_id(
            b"orbis/legacy-payroll/statement",
            &[voucher.id.as_bytes(), employee_id.as_bytes()],
            Vec::new(),
        ),
        account_id: payable.account_id,
        debit_amount: *allocations.get(&employee_id)?,
        credit_amount: Decimal::ZERO,
        currency_code: Some(voucher.currency_code.clone()),
        exchange_rate: voucher.exchange_rate,
        base_debit_amount: *allocations.get(&employee_id)? * voucher.exchange_rate,
        base_credit_amount: Decimal::ZERO,
        org_unit_id: voucher.org_unit_id,
        cost_center_id: None,
        line_index: 0,
        description: None,
        entity_type: Some("employee".into()),
        entity_id: Some(employee_id),
    })
}

struct PayrollSettlement {
    accrual_id: Uuid,
    voucher_id: Uuid,
    employee_amounts: Vec<(Uuid, Uuid, Decimal)>,
}

pub struct FinanceService {
    pub payment_repo: Arc<dyn PaymentRepository>,
    pub journal_repo: Arc<dyn JournalEntryRepository>,
    pub student_fee_repo: Arc<dyn StudentFeeRepository>,
    pub fee_template_repo: Arc<dyn FeeTemplateRepository>,
    pub discount_template_repo: Arc<dyn DiscountTemplateRepository>,
    pub account_repo: Arc<dyn AccountRepository>,
    pub organization_repo: Arc<dyn OrganizationRepository>,
    pub currency_repo: Arc<dyn CurrencyRepository>,
    pub policy_repo: Arc<dyn PolicyRepository>,
    pub payment_gateway: Arc<dyn PaymentGatewayPort>,
    pub notification_gateway: Arc<dyn NotificationPort>,
    pub permission_checker: Arc<dyn PermissionCheckerPort>,
    pub student_repo: Option<Arc<dyn StudentRepository>>,
    enrollment_repo: Option<Arc<dyn EnrollmentRepository>>,
    employee_repo: Option<Arc<dyn EmployeeRepository>>,
    period_repo: Option<Arc<dyn AcademicPeriodRepository>>,
    pub cost_center_repo: Option<Arc<dyn CostCenterRepository>>,
    pub calendar_repo: Option<Arc<dyn AcademicCalendarRepository>>,
    pub account_balance_repo: Option<Arc<dyn AccountBalanceRepository>>,
    pub org_unit_repo: Option<Arc<dyn OrgUnitRepository>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentFeeSummary {
    pub currency: String,
    pub due: Decimal,
    pub paid: Decimal,
    pub balance: Decimal,
}

enum PaymentExecutionMode {
    Standard {
        source: Option<String>,
    },
    CheckoutLink {
        description: String,
        success_url: String,
        cancel_url: String,
    },
}

enum PaymentExecutionOutcome {
    Posted(Payment),
    CheckoutLink(orbis_domain::entities::integration_pipeline::CheckoutLinkResult),
}

impl FinanceService {
    pub(crate) async fn open_registration_account(
        &self,
        ctx: &RequestContext,
        person: &orbis_domain::entities::person::Person,
        entity_type: &str,
        entity_id: Uuid,
    ) -> Result<(), DomainError> {
        let purpose = match entity_type {
            "employee" => AccountPurpose::SalariesPayable,
            "student" => AccountPurpose::StudentReceivableTuition,
            _ => {
                return Err(DomainError::Validation(
                    "Unsupported person account type".into(),
                ));
            }
        };
        let base = match self.resolve_default_account(ctx.tenant_id, purpose).await {
            Ok(base) => base,
            Err(DomainError::NotFound(_)) => return Ok(()),
            Err(error) => return Err(error),
        };
        self.person_posting_account(
            ctx,
            &base,
            entity_type,
            entity_id,
            person.full_name(),
            person.full_name_ar(),
        )
        .await?;
        Ok(())
    }

    async fn person_posting_account(
        &self,
        ctx: &RequestContext,
        base: &Account,
        entity_type: &str,
        entity_id: Uuid,
        name: String,
        name_ar: Option<String>,
    ) -> Result<Account, DomainError> {
        if base.org_id != ctx.tenant_id
            || !base.is_active
            || is_cash_or_bank_treasury(base, ctx.tenant_id)
        {
            return Err(DomainError::Validation(
                "Person accounts require an active ledger account".into(),
            ));
        }
        let id = finance_record_id(
            b"orbis/person-ledger/account",
            &[
                base.org_id.as_bytes(),
                base.id.as_bytes(),
                entity_type.as_bytes(),
                entity_id.as_bytes(),
            ],
            Vec::new(),
        );
        let matches = |account: &Account| {
            account.org_id == base.org_id
                && account.entity_id == Some(entity_id)
                && account.entity_type.as_deref() == Some(entity_type)
                && account.account_type == base.account_type
                && base
                    .currency_code
                    .as_deref()
                    .is_none_or(|c| account_accepts_currency(account, c))
                && account.is_active
        };
        if let Some(existing) = self.account_repo.find_by_id(id).await? {
            return if matches(&existing) {
                Ok(existing)
            } else {
                Err(DomainError::Validation(
                    "Linked person account is unavailable".into(),
                ))
            };
        }
        let prefix = if entity_type == "student" {
            "STU"
        } else {
            "EMP"
        };
        let code = format!("{prefix}-{}", id.simple());
        let now = Utc::now();
        let account = Account {
            id,
            org_id: base.org_id,
            code: code.clone(),
            name,
            name_ar,
            account_type: base.account_type,
            sub_type: Some(
                if entity_type == "student" {
                    "customer"
                } else {
                    "employee"
                }
                .into(),
            ),
            parent_id: base.parent_id,
            path: format!("/{code}/"),
            depth: base.depth,
            currency_code: base.currency_code.clone(),
            allow_multi_currency: true,
            org_unit_id: None,
            entity_type: Some(entity_type.into()),
            entity_id: Some(entity_id),
            is_control_account: false,
            is_system_account: false,
            is_active: true,
            balances: serde_json::json!({}),
            created_by: ctx.user_id(),
            updated_by: ctx.user_id(),
            version: 1,
            created_at: now,
            updated_at: now,
        };
        if let Err(error) = self.account_repo.save(ctx, &account).await {
            return self
                .account_repo
                .find_by_id(id)
                .await?
                .filter(matches)
                .ok_or(error);
        }
        Ok(account)
    }

    async fn gateway_clearing_account(
        &self,
        org_id: Uuid,
        currency: &str,
    ) -> Result<Account, DomainError> {
        self.account_repo
            .find_by_org(org_id)
            .await?
            .into_iter()
            .find(|account| {
                is_gateway_clearing_account(account)
                    && is_receivable_account(account, org_id, currency)
            })
            .ok_or_else(|| {
                DomainError::Validation(
                    "Configure an active online payment clearing account in this currency".into(),
                )
            })
    }

    async fn rate_to_base(
        &self,
        org_id: Uuid,
        currency: &str,
        base: &str,
        accounting_date: chrono::NaiveDate,
    ) -> Result<Decimal, DomainError> {
        if currency.eq_ignore_ascii_case(base) {
            return Ok(Decimal::ONE);
        }
        if let Some(rate) = self
            .currency_repo
            .get_exchange_rate_on(org_id, currency, base, accounting_date)
            .await?
        {
            if rate.rate > Decimal::ZERO {
                return Ok(rate.rate);
            }
        }
        if let Some(rate) = self
            .currency_repo
            .get_exchange_rate_on(org_id, base, currency, accounting_date)
            .await?
        {
            if rate.rate > Decimal::ZERO {
                if let Some(inverse) = Decimal::ONE.checked_div(rate.rate) {
                    return Ok(inverse);
                }
            }
        }
        Err(DomainError::Validation(format!(
            "No valid exchange rate from {currency} to {base}"
        )))
    }

    async fn validate_cashier_posting_accounts(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        account_ids: impl IntoIterator<Item = Uuid>,
    ) -> Result<(), DomainError> {
        let settings = self.policy_repo.get_settings(org_id).await?;
        if let Some(assigned) = assigned_cash_account(&settings.finance, ctx) {
            for id in account_ids.into_iter().collect::<HashSet<_>>() {
                if let Some(account) = self.account_repo.find_by_id(id).await? {
                    validate_cashier_account(&account, Some(assigned))?;
                }
            }
        }
        Ok(())
    }

    pub(crate) async fn organization_timezone(
        &self,
        org_id: Uuid,
    ) -> Result<chrono_tz::Tz, DomainError> {
        let organization = self
            .organization_repo
            .find_by_id(org_id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("Organization {} not found", org_id)))?;
        organization.timezone.parse::<chrono_tz::Tz>().map_err(|_| {
            DomainError::Validation(format!(
                "Invalid organization timezone '{}'",
                organization.timezone
            ))
        })
    }

    pub async fn current_financial_date(&self, org_id: Uuid) -> Result<NaiveDate, DomainError> {
        let timezone = self.organization_timezone(org_id).await?;
        Ok(Utc::now().with_timezone(&timezone).date_naive())
    }

    async fn resolve_and_validate_transaction_date(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        requested_date: Option<NaiveDate>,
        now: chrono::DateTime<Utc>,
    ) -> Result<(NaiveDate, chrono_tz::Tz), DomainError> {
        let timezone = self.organization_timezone(org_id).await?;
        let today = now.with_timezone(&timezone).date_naive();
        let accounting_date = requested_date.unwrap_or(today);

        if accounting_date < today {
            self.permission_checker
                .check(ctx, Permission::FinanceBackdate)
                .await?;
        } else if accounting_date > today {
            self.permission_checker
                .check(ctx, Permission::FinanceFutureDate)
                .await?;
        }

        Ok((accounting_date, timezone))
    }

    pub fn new(
        payment_repo: Arc<dyn PaymentRepository>,
        journal_repo: Arc<dyn JournalEntryRepository>,
        student_fee_repo: Arc<dyn StudentFeeRepository>,
        fee_template_repo: Arc<dyn FeeTemplateRepository>,
        discount_template_repo: Arc<dyn DiscountTemplateRepository>,
        account_repo: Arc<dyn AccountRepository>,
        organization_repo: Arc<dyn OrganizationRepository>,
        currency_repo: Arc<dyn CurrencyRepository>,
        policy_repo: Arc<dyn PolicyRepository>,
        payment_gateway: Arc<dyn PaymentGatewayPort>,
        notification_gateway: Arc<dyn NotificationPort>,
        permission_checker: Arc<dyn PermissionCheckerPort>,
    ) -> Self {
        Self {
            payment_repo,
            journal_repo,
            student_fee_repo,
            fee_template_repo,
            discount_template_repo,
            account_repo,
            organization_repo,
            currency_repo,
            policy_repo,
            payment_gateway,
            notification_gateway,
            permission_checker,
            student_repo: None,
            enrollment_repo: None,
            employee_repo: None,
            period_repo: None,
            cost_center_repo: None,
            calendar_repo: None,
            account_balance_repo: None,
            org_unit_repo: None,
        }
    }

    pub fn with_cost_center_repo(mut self, repo: Arc<dyn CostCenterRepository>) -> Self {
        self.cost_center_repo = Some(repo);
        self
    }

    pub fn with_calendar_repo(mut self, repo: Arc<dyn AcademicCalendarRepository>) -> Self {
        self.calendar_repo = Some(repo);
        self
    }

    pub fn with_account_balance_repo(mut self, repo: Arc<dyn AccountBalanceRepository>) -> Self {
        self.account_balance_repo = Some(repo);
        self
    }

    pub fn with_org_unit_repo(mut self, repo: Arc<dyn OrgUnitRepository>) -> Self {
        self.org_unit_repo = Some(repo);
        self
    }

    pub fn with_student_repo(mut self, student_repo: Arc<dyn StudentRepository>) -> Self {
        self.student_repo = Some(student_repo);
        self
    }

    pub fn with_enrollment_repo(mut self, repo: Arc<dyn EnrollmentRepository>) -> Self {
        self.enrollment_repo = Some(repo);
        self
    }

    pub fn with_employee_repo(mut self, repo: Arc<dyn EmployeeRepository>) -> Self {
        self.employee_repo = Some(repo);
        self
    }

    pub fn with_period_repo(mut self, repo: Arc<dyn AcademicPeriodRepository>) -> Self {
        self.period_repo = Some(repo);
        self
    }

    async fn resolve_student_org_unit_id(
        &self,
        org_id: Uuid,
        student_id: Option<Uuid>,
    ) -> Option<Uuid> {
        let student_id = student_id?;
        let repo = self.student_repo.as_ref()?;
        repo.find_by_id(student_id)
            .await
            .ok()
            .flatten()
            .filter(|student| student.org_id == org_id && !student.is_deleted)
            .and_then(|student| student.org_unit_id)
    }

    fn resolve_discount_purpose(discount_code: Option<&str>) -> AccountPurpose {
        let Some(code) = discount_code else {
            return AccountPurpose::SiblingDiscount;
        };
        let upper = code.trim().to_ascii_uppercase();
        if upper.contains("MERIT") || upper.contains("SCHOLAR") {
            AccountPurpose::MeritScholarship
        } else if upper.contains("STAFF") || upper.contains("EMP") {
            AccountPurpose::StaffChildDiscount
        } else if upper.contains("EARLY") {
            AccountPurpose::EarlyPaymentDiscount
        } else {
            AccountPurpose::SiblingDiscount
        }
    }

    /// Process student payment with double-entry balanced accounting ledger entry
    pub async fn process_payment(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        fee_id: Option<Uuid>,
        student_id: Option<Uuid>,
        enrollment_id: Option<Uuid>,
        account_id: Uuid,
        receivable_account_id: Option<Uuid>,
        amount: Decimal,
        additional_allocations: Vec<ReceiptAllocationInput>,
        method: PaymentMethod,
        payer_name: Option<String>,
        payer_phone: Option<String>,
        reference: Option<String>,
        source: Option<String>,
        receipt_number: Option<String>,
        payment_date: Option<NaiveDate>,
        notes: Option<String>,
        idempotency_key: Option<Uuid>,
    ) -> Result<Payment, DomainError> {
        self.process_payment_with_dimensions(
            ctx,
            org_id,
            fee_id,
            student_id,
            enrollment_id,
            account_id,
            receivable_account_id,
            amount,
            additional_allocations,
            method,
            payer_name,
            payer_phone,
            reference,
            source,
            receipt_number,
            payment_date,
            notes,
            idempotency_key,
            None,
            None,
            None,
        )
        .await
    }

    pub async fn create_checkout_link_payment(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        fee_id: Option<Uuid>,
        student_id: Option<Uuid>,
        enrollment_id: Option<Uuid>,
        account_id: Uuid,
        receivable_account_id: Option<Uuid>,
        amount: Decimal,
        additional_allocations: Vec<ReceiptAllocationInput>,
        method: PaymentMethod,
        payer_name: Option<String>,
        payer_phone: Option<String>,
        notes: Option<String>,
        requested_currency: Option<String>,
        description: String,
        success_url: String,
        cancel_url: String,
    ) -> Result<orbis_domain::entities::integration_pipeline::CheckoutLinkResult, DomainError> {
        match self
            .execute_payment_flow(
                ctx,
                org_id,
                fee_id,
                student_id,
                enrollment_id,
                account_id,
                receivable_account_id,
                amount,
                additional_allocations,
                method,
                payer_name,
                payer_phone,
                None,
                None,
                None,
                notes,
                Some(Uuid::new_v4()),
                requested_currency,
                None,
                None,
                PaymentExecutionMode::CheckoutLink {
                    description,
                    success_url,
                    cancel_url,
                },
            )
            .await?
        {
            PaymentExecutionOutcome::CheckoutLink(link) => Ok(link),
            PaymentExecutionOutcome::Posted(_) => Err(DomainError::Internal(
                "Unexpected posted payment for checkout link".into(),
            )),
        }
    }

    pub async fn process_payment_with_dimensions(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        fee_id: Option<Uuid>,
        student_id: Option<Uuid>,
        enrollment_id: Option<Uuid>,
        account_id: Uuid,
        receivable_account_id: Option<Uuid>,
        amount: Decimal,
        additional_allocations: Vec<ReceiptAllocationInput>,
        method: PaymentMethod,
        payer_name: Option<String>,
        payer_phone: Option<String>,
        reference: Option<String>,
        source: Option<String>,
        receipt_number: Option<String>,
        payment_date: Option<NaiveDate>,
        notes: Option<String>,
        idempotency_key: Option<Uuid>,
        requested_currency: Option<String>,
        requested_org_unit_id: Option<Uuid>,
        requested_cost_center_id: Option<Uuid>,
    ) -> Result<Payment, DomainError> {
        match self
            .execute_payment_flow(
                ctx,
                org_id,
                fee_id,
                student_id,
                enrollment_id,
                account_id,
                receivable_account_id,
                amount,
                additional_allocations,
                method,
                payer_name,
                payer_phone,
                reference,
                receipt_number,
                payment_date,
                notes,
                idempotency_key,
                requested_currency,
                requested_org_unit_id,
                requested_cost_center_id,
                PaymentExecutionMode::Standard { source },
            )
            .await?
        {
            PaymentExecutionOutcome::Posted(payment) => Ok(payment),
            PaymentExecutionOutcome::CheckoutLink(_) => Err(DomainError::Internal(
                "Unexpected checkout link for standard payment".into(),
            )),
        }
    }

    async fn execute_payment_flow(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        fee_id: Option<Uuid>,
        student_id: Option<Uuid>,
        enrollment_id: Option<Uuid>,
        account_id: Uuid,
        receivable_account_id: Option<Uuid>,
        amount: Decimal,
        additional_allocations: Vec<ReceiptAllocationInput>,
        method: PaymentMethod,
        payer_name: Option<String>,
        payer_phone: Option<String>,
        reference: Option<String>,
        receipt_number: Option<String>,
        payment_date: Option<NaiveDate>,
        notes: Option<String>,
        idempotency_key: Option<Uuid>,
        requested_currency: Option<String>,
        requested_org_unit_id: Option<Uuid>,
        requested_cost_center_id: Option<Uuid>,
        mode: PaymentExecutionMode,
    ) -> Result<PaymentExecutionOutcome, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ProcessPayment)
            .await?;

        if org_id != ctx.tenant_id {
            return Err(DomainError::Unauthorized(
                "Payment organization mismatch".into(),
            ));
        }

        if amount <= Decimal::ZERO {
            return Err(DomainError::Validation(
                "Payment amount must be greater than zero".into(),
            ));
        }

        if !additional_allocations.is_empty()
            && (receivable_account_id.is_none() || fee_id.is_some())
        {
            return Err(DomainError::Validation(
                "Additional allocations require a direct account receipt".into(),
            ));
        }
        let first_amount = amount;
        let amount = additional_allocations
            .iter()
            .try_fold(amount, |total, line| {
                if line.amount <= Decimal::ZERO {
                    return Err(DomainError::Validation(
                        "Receipt allocation must be greater than zero".into(),
                    ));
                }
                total
                    .checked_add(line.amount)
                    .ok_or_else(|| DomainError::Validation("Receipt total is too large".into()))
            })?;

        let now = Utc::now();
        let (accounting_date, timezone) = self
            .resolve_and_validate_transaction_date(ctx, org_id, payment_date, now)
            .await?;
        let paid_at = if payment_date.is_some() {
            payment_day_start(accounting_date, timezone)?
        } else {
            now
        };
        let has_gateway_source = match &mode {
            PaymentExecutionMode::Standard { source } => source
                .as_deref()
                .is_some_and(|value| !value.trim().is_empty()),
            PaymentExecutionMode::CheckoutLink { .. } => false,
        };
        let is_checkout_link = matches!(mode, PaymentExecutionMode::CheckoutLink { .. });
        let requires_gateway = is_checkout_link
            || (has_gateway_source
                && matches!(
                    method,
                    PaymentMethod::CreditCard
                        | PaymentMethod::Mada
                        | PaymentMethod::ApplePay
                        | PaymentMethod::Other
                ));
        let payment_id = match idempotency_key {
            Some(id) => id,
            None if requires_gateway => {
                return Err(DomainError::Validation(
                    "Electronic payments require an idempotency_key UUID".into(),
                ));
            }
            None => Uuid::new_v4(),
        };
        let journal_entry_id = Uuid::new_v4();

        // 1. Fetch org settings to determine base currency
        let org_settings = self.policy_repo.get_settings(org_id).await?;
        let assignment = assigned_cash_account(&org_settings.finance, ctx);
        let base_currency = org_settings.finance.currency;

        // 2. Fetch target account to determine transaction currency
        let account = self
            .account_repo
            .find_by_id(account_id)
            .await?
            .ok_or_else(|| DomainError::Validation(format!("Account {} not found", account_id)))?;
        if account.org_id != org_id {
            return Err(DomainError::Unauthorized(
                "Payment account belongs to another organization".into(),
            ));
        }
        if !is_cash_or_bank_treasury(&account, org_id) {
            return Err(DomainError::Validation(
                "Payment account must be an active cash or bank treasury account".into(),
            ));
        }
        validate_treasury_method(&account, method)?;
        validate_cashier_account(&account, assignment)?;
        let settings = self.policy_repo.get_settings(org_id).await?;
        let transaction_currency = requested_currency
            .filter(|c| !c.trim().is_empty())
            .map(|c| c.to_uppercase())
            .unwrap_or_else(|| resolve_account_currency(&account, &settings.finance.currency));
        if !account_accepts_currency(&account, &transaction_currency) {
            return Err(DomainError::Validation(format!(
                "Treasury account {} does not accept currency {}",
                account.code, transaction_currency
            )));
        }

        if let Some(existing) = self.payment_repo.find_by_id(payment_id).await? {
            if existing.org_id != org_id {
                return Err(DomainError::Unauthorized(
                    "Payment idempotency key belongs to another organization".into(),
                ));
            }
            let request_matches = existing.created_by == ctx.user_id()
                && existing.fee_id == fee_id
                && existing.account_id == account_id
                && existing.amount == amount
                && existing.method == method
                && existing.currency_code == transaction_currency
                && student_id.map_or(true, |id| existing.student_id == Some(id))
                && enrollment_id.map_or(true, |id| existing.enrollment_id == Some(id))
                && payer_name == existing.payer_name
                && payer_phone == existing.payer_phone
                && notes == existing.notes
                && receipt_number.as_ref().map_or(true, |number| {
                    existing.receipt_number.as_ref() == Some(number)
                });
            if request_matches {
                let matches_allocations = if let (Some(receivable), Some(journal_id)) =
                    (receivable_account_id, existing.journal_entry_id)
                {
                    let stored = self.journal_repo.find_by_id(journal_id).await?;
                    let mut requested = vec![(receivable, first_amount)];
                    requested.extend(
                        additional_allocations
                            .iter()
                            .map(|line| (line.account_id, line.amount)),
                    );
                    requested.sort_unstable();
                    stored.is_some_and(|entry| {
                        let mut recorded: Vec<_> = entry
                            .lines
                            .iter()
                            .filter(|line| line.credit_amount > Decimal::ZERO)
                            .map(|line| (line.account_id, line.credit_amount))
                            .collect();
                        recorded.sort_unstable();
                        recorded == requested
                    })
                } else {
                    additional_allocations.is_empty()
                };
                if matches_allocations {
                    return Ok(PaymentExecutionOutcome::Posted(existing));
                }
            }
            return Err(DomainError::ConcurrencyConflict(
                "Idempotency key was already used with a different payment request".into(),
            ));
        }

        if receivable_account_id.is_some() && fee_id.is_some() {
            return Err(DomainError::Validation(
                "A direct receivable account cannot be combined with a student fee".into(),
            ));
        }

        let direct_receivable_account = if let Some(receivable_id) = receivable_account_id {
            if receivable_id == account_id {
                return Err(DomainError::Validation(
                    "Receiving and receivable accounts must be different".into(),
                ));
            }
            let receivable = self
                .account_repo
                .find_by_id(receivable_id)
                .await?
                .ok_or_else(|| {
                    DomainError::Validation(format!(
                        "Receivable account {} not found",
                        receivable_id
                    ))
                })?;
            if receivable.org_id != org_id {
                return Err(DomainError::Unauthorized(
                    "Receivable account belongs to another organization".into(),
                ));
            }
            if !is_receivable_account(&receivable, org_id, &transaction_currency) {
                return Err(DomainError::Validation(
                    "Receivable account must be an active, non-treasury account in the same organization and currency".into(),
                ));
            }
            Some(receivable.id)
        } else {
            None
        };

        let exchange_rate_value = self
            .rate_to_base(
                org_id,
                &transaction_currency,
                &base_currency,
                accounting_date,
            )
            .await?;

        // 3. Validate and prepare StudentFee update if fee_id is provided,
        // or FIFO auto-allocate open student fees for direct student account receipts.
        let mut receivable_acct = direct_receivable_account;
        let mut student_resolved_id = student_id;
        let mut enrollment_resolved_id = enrollment_id;
        let mut fee_updates: Vec<(StudentFee, StudentFee)> = Vec::new();

        if let Some(f_id) = fee_id {
            let mut fee = self
                .student_fee_repo
                .find_by_id(f_id)
                .await?
                .ok_or_else(|| DomainError::NotFound(format!("Student fee {} not found", f_id)))?;
            if fee.org_id != org_id {
                return Err(DomainError::Unauthorized(
                    "Fee belongs to another organization".into(),
                ));
            }
            if fee.status == FeeStatus::Cancelled
                || (fee.status == FeeStatus::Refunded && fee.balance_due <= Decimal::ZERO)
            {
                return Err(DomainError::Validation(format!(
                    "Cannot apply payment to a {} fee",
                    fee.status
                )));
            }
            if amount > fee.balance_due {
                return Err(DomainError::Validation(format!(
                    "Payment amount ({}) exceeds fee balance due ({})",
                    amount, fee.balance_due
                )));
            }
            if !org_settings.finance.allow_partial_payments && amount < fee.balance_due {
                return Err(DomainError::Validation(format!(
                    "Partial payments are not permitted by organization policy. Full balance of {} is required.",
                    fee.balance_due
                )));
            }
            student_resolved_id = Some(fee.student_id);
            enrollment_resolved_id = fee.enrollment_id;
            let previous_fee = fee.clone();
            fee.apply_payment(amount);
            fee_updates.push((previous_fee, fee.clone()));

            let (invoice_account_id, invoice_currency) = self
                .fee_receivable_account_and_currency(org_id, &fee)
                .await?;

            if !invoice_currency.eq_ignore_ascii_case(&transaction_currency) {
                return Err(DomainError::Validation(
                    "Fee and payment account currency must match".into(),
                ));
            }
            if assignment.is_some() {
                let receivable = self
                    .account_repo
                    .find_by_id(invoice_account_id)
                    .await?
                    .ok_or_else(|| {
                        DomainError::NotFound("Fee receivable account not found".into())
                    })?;
                validate_cashier_account(&receivable, assignment)?;
            }
            receivable_acct = Some(invoice_account_id);
        }

        let receivable_acct = match receivable_acct {
            Some(id) if id != account_id => id,
            _ if fee_id.is_none() && student_resolved_id.is_some() => {
                let advance = self
                    .resolve_default_account(org_id, AccountPurpose::UnearnedTuition)
                    .await?;
                if !account_accepts_currency(&advance, &transaction_currency) {
                    return Err(DomainError::Validation(
                        "Student advance account must accept the payment currency".into(),
                    ));
                }
                advance.id
            }
            _ => {
                return Err(DomainError::Validation(
                    "Payment requires a distinct counterpart account".into(),
                ));
            }
        };

        let mut allocation_lines = Vec::with_capacity(additional_allocations.len());
        let mut direct_account_credits = Vec::with_capacity(1 + additional_allocations.len());
        if direct_receivable_account.is_some() {
            direct_account_credits.push((receivable_acct, first_amount));
        }
        for allocation in additional_allocations {
            let account = self
                .get_account(org_id, allocation.account_id)
                .await?
                .ok_or_else(|| {
                    DomainError::NotFound("Receipt allocation account not found".into())
                })?;
            if !is_receivable_account(&account, org_id, &transaction_currency) {
                return Err(DomainError::Validation("Receipt allocation requires an active, non-treasury account in the receipt currency".into()));
            }
            if direct_receivable_account.is_some() {
                direct_account_credits.push((account.id, allocation.amount));
            }
            allocation_lines.push(JournalEntryLine {
                id: Uuid::new_v4(),
                account_id: account.id,
                debit_amount: Decimal::ZERO,
                credit_amount: allocation.amount,
                currency_code: Some(transaction_currency.clone()),
                exchange_rate: exchange_rate_value,
                base_debit_amount: Decimal::ZERO,
                base_credit_amount: allocation.amount * exchange_rate_value,
                org_unit_id: requested_org_unit_id,
                cost_center_id: requested_cost_center_id,
                line_index: 0,
                description: allocation.notes,
                entity_type: None,
                entity_id: None,
            });
        }
        if fee_id.is_none() && !direct_account_credits.is_empty() {
            let (auto_updates, resolved_student) = self
                .auto_allocate_student_fees_fifo(
                    org_id,
                    &direct_account_credits,
                    &transaction_currency,
                    org_settings.finance.allow_partial_payments,
                )
                .await?;
            if student_resolved_id.is_none() {
                student_resolved_id = resolved_student;
            }
            if !requires_gateway {
                fee_updates = auto_updates;
            }
        }

        let posting_treasury_id = if requires_gateway {
            let clearing = self
                .gateway_clearing_account(org_id, &transaction_currency)
                .await?;
            if clearing.id == receivable_acct
                || allocation_lines
                    .iter()
                    .any(|line| line.account_id == clearing.id)
            {
                return Err(DomainError::Validation(
                    "Online payment clearing cannot be its own counterpart".into(),
                ));
            }
            clearing.id
        } else {
            account_id
        };
        let base_amount = amount * exchange_rate_value;

        // 5. Construct balanced multi-line double entry voucher
        let is_account_receipt = direct_receivable_account.is_some();
        let entity_type = student_resolved_id.map(|_| "student".to_string());
        let receipt_description = if is_account_receipt {
            "General account receipt"
        } else {
            "Payment Receipt for Student"
        };
        let receipt_description_ar = if is_account_receipt {
            "سند قبض على حساب"
        } else {
            "إيصال قبض دفعة رسوم دراسية"
        };
        let mut lines = vec![
            JournalEntryLine {
                id: Uuid::new_v4(),
                account_id: posting_treasury_id,
                debit_amount: amount,
                credit_amount: Decimal::ZERO,
                currency_code: Some(transaction_currency.clone()),
                exchange_rate: exchange_rate_value,
                base_debit_amount: base_amount,
                base_credit_amount: Decimal::ZERO,
                org_unit_id: requested_org_unit_id,
                cost_center_id: requested_cost_center_id,
                line_index: 1,
                description: Some(receipt_description.into()),
                entity_type: entity_type.clone(),
                entity_id: student_resolved_id,
            },
            JournalEntryLine {
                id: Uuid::new_v4(),
                account_id: receivable_acct, // Credit Accounts Receivable / Revenue
                debit_amount: Decimal::ZERO,
                credit_amount: first_amount,
                currency_code: Some(transaction_currency.clone()),
                exchange_rate: exchange_rate_value,
                base_debit_amount: Decimal::ZERO,
                base_credit_amount: first_amount * exchange_rate_value,
                org_unit_id: requested_org_unit_id,
                cost_center_id: requested_cost_center_id,
                line_index: 2,
                description: Some(
                    if is_account_receipt {
                        "General account receipt"
                    } else {
                        "AR settlement"
                    }
                    .into(),
                ),
                entity_type,
                entity_id: student_resolved_id,
            },
        ];

        lines.extend(allocation_lines);

        let resolved_org_unit_id = match requested_org_unit_id {
            Some(ou) => Some(ou),
            None => {
                self.resolve_student_org_unit_id(org_id, student_resolved_id)
                    .await
            }
        };
        let calendar_id = self
            .validate_and_resolve_calendar(org_id, accounting_date)
            .await?;

        let entry = JournalEntry {
            id: journal_entry_id,
            org_id,
            reference_number: format!(
                "PAY-{}",
                payment_id.to_string().chars().take(8).collect::<String>()
            ),
            accounting_date,
            amount,
            currency_code: transaction_currency.clone(),
            exchange_rate: exchange_rate_value,
            base_amount,
            debit_account_id: posting_treasury_id,
            credit_account_id: receivable_acct,
            description: receipt_description.into(),
            description_ar: Some(receipt_description_ar.into()),
            source_type: if is_account_receipt {
                "account_receipt".into()
            } else {
                "student_payment".into()
            },
            source_id: Some(payment_id),
            status: JournalPostingStatus::Posted,
            lines,
            is_reversed: false,
            reversed_by: None,
            reversal_reason: None,
            created_by: ctx.user_id(),
            created_at: now,
            updated_at: now,
            updated_by: ctx.user_id(),
            org_unit_id: resolved_org_unit_id,
            calendar_id,
            period_id: None,
            document_type: Some(if is_account_receipt {
                "account_receipt".into()
            } else {
                "receipt".into()
            }),
            version: 1,
        };

        if let Err(e) = entry.validate_balance() {
            return Err(DomainError::Validation(e));
        }

        // 6. Create Payment Record
        let payment = Payment {
            id: payment_id,
            org_id,
            fee_id,
            enrollment_id: enrollment_resolved_id,
            student_id: student_resolved_id,
            account_id,
            amount,
            currency_code: transaction_currency,
            exchange_rate: exchange_rate_value,
            base_amount,
            method,
            reference: reference.clone(),
            receipt_number: Some(receipt_number.unwrap_or_else(|| {
                format!(
                    "REC-{}",
                    payment_id.to_string().chars().take(8).collect::<String>()
                )
            })),
            journal_entry_id: Some(journal_entry_id),
            payer_name,
            payer_phone,
            notes,
            paid_at,
            created_by: ctx.user_id(),
            created_at: now,
            updated_at: now,
            org_unit_id: resolved_org_unit_id,
        };
        if requires_gateway {
            let descriptor = serde_json::json!({
                "actor": ctx.user_id(), "fee": fee_id, "account": account_id,
                "student": student_id, "enrollment": enrollment_id, "amount": amount,
                "method": method, "currency": payment.currency_code, "day": payment_date,
                "payer_name": payment.payer_name, "payer_phone": payment.payer_phone,
                "notes": payment.notes, "receipt": payment.receipt_number,
                "revenue_allocations": entry.lines.iter().skip(1).map(|line|
                    (&line.account_id, &line.credit_amount, &line.description)).collect::<Vec<_>>(),
            });
            let fingerprint = hex::encode(Sha256::digest(descriptor.to_string().as_bytes()));
            let gateway_account_scope = self.payment_gateway.account_scope(ctx).await?;
            let plan = self
                .payment_repo
                .reserve_gateway_payment(&GatewayPaymentPlan {
                    payment,
                    journal: entry,
                    request_fingerprint: fingerprint,
                    gateway_account_scope,
                })
                .await?;
            match mode {
                PaymentExecutionMode::CheckoutLink {
                    description,
                    success_url,
                    cancel_url,
                } => {
                    let link = self
                        .payment_gateway
                        .create_checkout_session(
                            ctx,
                            gateway_amount(plan.payment.amount)?,
                            &plan.payment.currency_code,
                            &description,
                            &success_url,
                            &cancel_url,
                            plan.payment.id,
                        )
                        .await?;
                    return Ok(PaymentExecutionOutcome::CheckoutLink(link));
                }
                PaymentExecutionMode::Standard { source } => {
                    let source = source
                        .filter(|source| !source.trim().is_empty())
                        .ok_or_else(|| {
                            DomainError::Validation(
                                "Electronic payment source token is required".into(),
                            )
                        })?;
                    let gateway_reference = self
                        .payment_gateway
                        .process_payment(
                            ctx,
                            gateway_amount(plan.payment.amount)?,
                            &plan.payment.currency_code,
                            &source,
                            plan.payment.id,
                            &plan.gateway_account_scope,
                        )
                        .await?;
                    let posted = self
                        .post_confirmed_gateway_payment(ctx, plan, gateway_reference)
                        .await?;
                    return Ok(PaymentExecutionOutcome::Posted(posted));
                }
            }
        }

        self.payment_repo
            .save_payment_posting(ctx, &payment, &entry, &fee_updates)
            .await?;

        Ok(PaymentExecutionOutcome::Posted(payment))
    }

    pub async fn gateway_payment_status(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<Option<String>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ProcessPayment)
            .await?;
        let actor_id = ctx
            .user_id()
            .ok_or_else(|| DomainError::Forbidden("Payment status requires a user".into()))?;
        self.payment_repo
            .gateway_payment_status(ctx.tenant_id, actor_id, id)
            .await
    }

    /// Reconcile only through a read of the original gateway operation.
    pub async fn recover_gateway_payment(
        &self,
        org_id: Uuid,
        id: Uuid,
        plan: GatewayPaymentPlan,
    ) -> Result<(), DomainError> {
        if plan.payment.org_id != org_id
            || plan.payment.id != id
            || plan.journal.org_id != org_id
            || plan.journal.source_id != Some(id)
        {
            return Err(DomainError::Validation(
                "Gateway recovery plan does not match the payment".into(),
            ));
        }
        if let Some(posted) = self.payment_repo.find_by_id(id).await? {
            return if posted.org_id == org_id
                && posted.method == plan.payment.method
                && posted.reference.as_deref() == Some(&id.to_string())
            {
                Ok(())
            } else {
                Err(DomainError::Conflict(
                    "Gateway payment conflicts with a recorded receipt".into(),
                ))
            };
        }
        let ctx = RequestContext {
            tenant_id: org_id,
            actor: plan.payment.created_by.map_or(
                orbis_domain::iam::actor::Actor::System,
                orbis_domain::iam::actor::Actor::User,
            ),
            request_id: id.to_string(),
            source: crate::context::ActionSource::System,
            org_unit_path: None,
        };
        let reference = self
            .payment_gateway
            .lookup_paid_payment(
                &ctx,
                gateway_amount(plan.payment.amount)?,
                &plan.payment.currency_code,
                id,
                &plan.gateway_account_scope,
            )
            .await?
            .ok_or_else(|| {
                DomainError::Conflict("Gateway has not confirmed this payment".into())
            })?;
        self.post_confirmed_gateway_payment(&ctx, plan, reference)
            .await?;
        Ok(())
    }

    async fn post_confirmed_gateway_payment(
        &self,
        ctx: &RequestContext,
        mut plan: GatewayPaymentPlan,
        reference: String,
    ) -> Result<Payment, DomainError> {
        let payment = &mut plan.payment;
        payment.reference = Some(reference);
        if let Some(existing) = self.payment_repo.find_by_id(payment.id).await? {
            return if existing.org_id == payment.org_id && existing.reference == payment.reference {
                Ok(existing)
            } else {
                Err(DomainError::Conflict(
                    "Gateway payment conflicts with a recorded receipt".into(),
                ))
            };
        }
        let updates = if let Some(fee_id) = payment.fee_id {
            let fee = self
                .student_fee_repo
                .find_by_id(fee_id)
                .await?
                .filter(|fee| {
                    fee.org_id == payment.org_id && Some(fee.student_id) == payment.student_id
                })
                .ok_or_else(|| {
                    DomainError::Conflict(
                        "Confirmed gateway payment requires fee reconciliation".into(),
                    )
                })?;
            if fee.balance_due < payment.amount || fee.status == FeeStatus::Cancelled {
                return Err(DomainError::Conflict(
                    "Confirmed gateway payment requires fee reconciliation".into(),
                ));
            }
            let mut updated = fee.clone();
            updated.apply_payment(payment.amount);
            vec![(fee, updated)]
        } else {
            let org_settings = self.policy_repo.get_settings(payment.org_id).await?;
            let credit_lines: Vec<(Uuid, Decimal)> = plan
                .journal
                .lines
                .iter()
                .filter(|line| line.credit_amount > Decimal::ZERO)
                .map(|line| (line.account_id, line.credit_amount))
                .collect();
            let (auto_updates, _) = self
                .auto_allocate_student_fees_fifo(
                    payment.org_id,
                    &credit_lines,
                    &payment.currency_code,
                    org_settings.finance.allow_partial_payments,
                )
                .await?;
            auto_updates
        };
        let result = self
            .payment_repo
            .save_payment_posting(ctx, payment, &plan.journal, &updates)
            .await;
        if let Err(error) = result {
            if let Some(existing) =
                self.payment_repo
                    .find_by_id(payment.id)
                    .await?
                    .filter(|entry| {
                        entry.org_id == payment.org_id && entry.reference == payment.reference
                    })
            {
                return Ok(existing);
            }
            return Err(error);
        }
        Ok(plan.payment)
    }

    async fn fee_receivable_account_and_currency(
        &self,
        org_id: Uuid,
        fee: &StudentFee,
    ) -> Result<(Uuid, String), DomainError> {
        let invoice_fee_id = fee
            .discount_details
            .as_ref()
            .and_then(|details| details.get("invoice_fee_id"))
            .and_then(serde_json::Value::as_str)
            .and_then(|value| Uuid::parse_str(value).ok())
            .unwrap_or(fee.id);
        let invoice = self
            .journal_repo
            .find_by_source(org_id, "student_fee_invoice", invoice_fee_id)
            .await?
            .into_iter()
            .find(|entry| {
                !entry.is_reversed
                    && matches!(
                        entry.status,
                        JournalPostingStatus::Posted | JournalPostingStatus::Reconciled
                    )
            });
        if let Some(invoice) = invoice {
            Ok((invoice.debit_account_id, invoice.currency_code))
        } else {
            let template = self
                .fee_template_repo
                .find_by_id(fee.fee_template_id)
                .await?
                .filter(|template| template.org_id == org_id)
                .ok_or_else(|| DomainError::NotFound("Fee template not found".into()))?;
            Ok((template.receivable_account_id, template.currency_code))
        }
    }

    async fn fee_matches_student_account(
        &self,
        org_id: Uuid,
        fee: &StudentFee,
        student_account: &Account,
        currency_code: &str,
    ) -> Result<bool, DomainError> {
        let (fee_acct_id, fee_currency) = self
            .fee_receivable_account_and_currency(org_id, fee)
            .await?;
        if !fee_currency.eq_ignore_ascii_case(currency_code) {
            return Ok(false);
        }
        if fee_acct_id == student_account.id || student_account.parent_id == Some(fee_acct_id) {
            return Ok(true);
        }
        let Some(fee_acct) = self.account_repo.find_by_id(fee_acct_id).await? else {
            return Ok(false);
        };
        Ok(fee_acct.org_id == org_id && fee_acct.entity_type.as_deref() != Some("student"))
    }

    async fn auto_allocate_student_fees_fifo(
        &self,
        org_id: Uuid,
        account_credits: &[(Uuid, Decimal)],
        currency_code: &str,
        allow_partial_payments: bool,
    ) -> Result<(Vec<(StudentFee, StudentFee)>, Option<Uuid>), DomainError> {
        let mut by_account: BTreeMap<Uuid, Decimal> = BTreeMap::new();
        for (acct_id, amt) in account_credits {
            if *amt > Decimal::ZERO {
                *by_account.entry(*acct_id).or_insert(Decimal::ZERO) += *amt;
            }
        }
        let mut updates = Vec::new();
        let mut resolved_student = None;
        for (acct_id, mut remaining) in by_account {
            let Some(account) = self.account_repo.find_by_id(acct_id).await? else {
                continue;
            };
            if account.org_id != org_id || account.entity_type.as_deref() != Some("student") {
                continue;
            }
            let Some(student_id) = account.entity_id else {
                continue;
            };
            if resolved_student.is_none() {
                resolved_student = Some(student_id);
            }
            let mut open_fees: Vec<StudentFee> = self
                .student_fee_repo
                .find_by_student(student_id)
                .await?
                .into_iter()
                .filter(|fee| {
                    fee.org_id == org_id
                        && fee.balance_due > Decimal::ZERO
                        && matches!(
                            fee.status,
                            FeeStatus::Pending | FeeStatus::PartiallyPaid | FeeStatus::Overdue
                        )
                })
                .collect();
            open_fees.sort_by(|a, b| {
                a.due_date
                    .cmp(&b.due_date)
                    .then_with(|| a.created_at.cmp(&b.created_at))
                    .then_with(|| a.id.cmp(&b.id))
            });
            for fee in open_fees {
                if remaining <= Decimal::ZERO {
                    break;
                }
                if !self
                    .fee_matches_student_account(org_id, &fee, &account, currency_code)
                    .await?
                {
                    continue;
                }
                let apply_amt = remaining.min(fee.balance_due);
                if !allow_partial_payments && apply_amt < fee.balance_due {
                    continue;
                }
                let mut updated = fee.clone();
                updated.apply_payment(apply_amt);
                updates.push((fee, updated));
                remaining -= apply_amt;
            }
        }
        Ok((updates, resolved_student))
    }

    async fn reverse_student_fees_lifo(
        &self,
        org_id: Uuid,
        account_credits: &[(Uuid, Decimal)],
        currency_code: &str,
    ) -> Result<Vec<(StudentFee, StudentFee)>, DomainError> {
        let mut by_account: BTreeMap<Uuid, Decimal> = BTreeMap::new();
        for (acct_id, amt) in account_credits {
            if *amt > Decimal::ZERO {
                *by_account.entry(*acct_id).or_insert(Decimal::ZERO) += *amt;
            }
        }
        let mut updates = Vec::new();
        for (acct_id, mut remaining) in by_account {
            let Some(account) = self.account_repo.find_by_id(acct_id).await? else {
                continue;
            };
            if account.org_id != org_id || account.entity_type.as_deref() != Some("student") {
                continue;
            }
            let Some(student_id) = account.entity_id else {
                continue;
            };
            let mut paid_fees: Vec<StudentFee> = self
                .student_fee_repo
                .find_by_student(student_id)
                .await?
                .into_iter()
                .filter(|fee| {
                    fee.org_id == org_id
                        && fee.paid_amount > Decimal::ZERO
                        && !matches!(fee.status, FeeStatus::Cancelled | FeeStatus::Refunded)
                })
                .collect();
            paid_fees.sort_by(|a, b| {
                b.due_date
                    .cmp(&a.due_date)
                    .then_with(|| b.created_at.cmp(&a.created_at))
                    .then_with(|| b.id.cmp(&a.id))
            });
            for fee in paid_fees {
                if remaining <= Decimal::ZERO {
                    break;
                }
                if !self
                    .fee_matches_student_account(org_id, &fee, &account, currency_code)
                    .await?
                {
                    continue;
                }
                let reverse_amt = remaining.min(fee.paid_amount);
                let mut updated = fee.clone();
                updated.paid_amount -= reverse_amt;
                updated.balance_due = (updated.net_amount - updated.paid_amount).max(Decimal::ZERO);
                updated.status = if updated.paid_amount == Decimal::ZERO {
                    FeeStatus::Pending
                } else {
                    FeeStatus::PartiallyPaid
                };
                updated.updated_at = Utc::now();
                updates.push((fee, updated));
                remaining -= reverse_amt;
            }
        }
        Ok(updates)
    }

    /// Generate fee invoice for student
    pub async fn generate_student_fee(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        period_id: Uuid,
        student_id: Uuid,
        enrollment_id: Option<Uuid>,
        template_id: Uuid,
        discount_amount: Option<Decimal>,
        due_date: Option<chrono::NaiveDate>,
    ) -> Result<StudentFee, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        if org_id != ctx.tenant_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        if let Some(repo) = &self.student_repo {
            repo.find_by_id(student_id)
                .await?
                .filter(|student| student.org_id == org_id && !student.is_deleted)
                .ok_or_else(|| DomainError::NotFound("Student not found".into()))?;
        }
        if let Some(id) = enrollment_id {
            let repo = self.enrollment_repo.as_ref().ok_or_else(|| {
                DomainError::Internal("Enrollment repository is unavailable".into())
            })?;
            let enrollment = repo
                .find_by_id(id)
                .await?
                .filter(|row| row.org_id == org_id)
                .ok_or_else(|| DomainError::NotFound("Enrollment not found".into()))?;
            if enrollment.student_id != student_id
                || enrollment.period_id != period_id
                || enrollment.status != EnrollmentStatus::Active
            {
                return Err(DomainError::Validation(
                    "Fee requires an active enrollment for this student and academic period".into(),
                ));
            }
        }

        let template = self
            .fee_template_repo
            .find_by_id(template_id)
            .await?
            .filter(|t| t.org_id == org_id)
            .ok_or_else(|| {
                DomainError::NotFound(format!("Fee Template {} not found", template_id))
            })?;

        let (year, periods) = self.fee_billing_periods(org_id, period_id).await?;
        let timezone = self.organization_timezone(org_id).await?;
        let now = Utc::now();
        self.bill_selected_template(
            ctx,
            period_id,
            student_id,
            enrollment_id,
            &template,
            discount_amount,
            due_date,
            year,
            &periods,
            now,
            timezone,
            None,
        )
        .await
        .map(|(fee, _)| fee)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn bill_selected_template(
        &self,
        ctx: &RequestContext,
        period_id: Uuid,
        student_id: Uuid,
        enrollment_id: Option<Uuid>,
        template: &FeeTemplate,
        discount_amount: Option<Decimal>,
        due_date: Option<NaiveDate>,
        year: Option<Uuid>,
        periods: &[orbis_domain::entities::academic_period::AcademicPeriod],
        now: chrono::DateTime<Utc>,
        timezone: chrono_tz::Tz,
        org_unit_id: Option<Uuid>,
    ) -> Result<(StudentFee, bool), DomainError> {
        let org_id = ctx.tenant_id;
        let month = now.with_timezone(&timezone).format("%Y-%m").to_string();
        let cycle = fee_cycle(template.frequency, year, period_id, periods, now, &month)
            .ok_or_else(|| DomainError::Validation("Choose a term for this fee".into()))?;
        let key = format!("mandatory:{}:student:{}:{cycle}", template.id, student_id);
        if let Some(existing) = self
            .student_fee_repo
            .find_by_student(student_id)
            .await?
            .into_iter()
            .find(|fee| {
                fee.org_id == org_id
                    && fee.fee_template_id == template.id
                    && already_in_fee_cycle(fee, &key, &cycle, period_id, periods, timezone)
            })
        {
            return Ok((existing, false));
        }

        self.create_fee_invoice_from_template(
            ctx,
            org_id,
            period_id,
            student_id,
            enrollment_id,
            template,
            discount_amount,
            None,
            due_date,
            None,
            Some(key),
            None,
            org_unit_id,
        )
        .await
    }

    pub(crate) async fn validate_registration_optional_fees(
        &self,
        ctx: &RequestContext,
        fees: &BTreeMap<Uuid, Decimal>,
    ) -> Result<(), DomainError> {
        if fees.is_empty() {
            return Ok(());
        }
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;
        let templates = self.fee_template_repo.find_by_org(ctx.tenant_id).await?;
        for (id, amount) in fees {
            if *amount <= Decimal::ZERO
                || !templates.iter().any(|template| {
                    template.id == *id
                        && template.org_id == ctx.tenant_id
                        && template.is_active
                        && !template.is_mandatory
                })
            {
                return Err(DomainError::Validation(
                    "Each selected optional fee must be active and have a positive amount".into(),
                ));
            }
        }
        Ok(())
    }

    pub(crate) async fn assess_registration_optional_fees(
        &self,
        ctx: &RequestContext,
        enrollment: &orbis_domain::entities::enrollment::Enrollment,
        org_unit_id: Option<Uuid>,
    ) -> Result<Vec<StudentFee>, DomainError> {
        let Some(selection) = enrollment.meta.get("registration_optional_fees") else {
            return Ok(Vec::new());
        };
        if enrollment.org_id != ctx.tenant_id || enrollment.status != EnrollmentStatus::Active {
            return Err(DomainError::Validation(
                "Optional fees require an active enrollment".into(),
            ));
        }
        let selection: BTreeMap<Uuid, Decimal> = serde_json::from_value(selection.clone())
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let existing = self
            .student_fee_repo
            .find_by_student(enrollment.student_id)
            .await?;
        let templates: Vec<FeeTemplate> = match enrollment.meta.get("registration_fee_templates") {
            Some(snapshot) => serde_json::from_value(snapshot.clone())
                .map_err(|error| DomainError::Internal(error.to_string()))?,
            None => self.fee_template_repo.find_by_org(ctx.tenant_id).await?,
        };
        let (year, periods) = self
            .fee_billing_periods(ctx.tenant_id, enrollment.period_id)
            .await?;
        let timezone = self.organization_timezone(ctx.tenant_id).await?;
        let month = enrollment
            .meta
            .get("registration_billing_month")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| {
                enrollment
                    .enrolled_at
                    .with_timezone(&timezone)
                    .format("%Y-%m")
                    .to_string()
            });
        let mut fees = Vec::new();
        for (template_id, amount) in selection {
            let mut template = templates
                .iter()
                .find(|template| {
                    template.id == template_id
                        && template.org_id == ctx.tenant_id
                        && !template.is_mandatory
                        && template.is_active
                })
                .cloned()
                .ok_or_else(|| {
                    DomainError::NotFound("Selected optional fee template is unavailable".into())
                })?;
            template.default_amount = amount;
            let cycle = fee_cycle(
                template.frequency,
                year,
                enrollment.period_id,
                &periods,
                enrollment.enrolled_at,
                &month,
            )
            .or_else(|| {
                periods
                    .iter()
                    .filter(|period| {
                        period.period_type.is_term() && period.start_date > enrollment.enrolled_at
                    })
                    .min_by_key(|period| (period.start_date, period.id))
                    .map(|period| format!("period:{}", period.id))
            })
            .ok_or_else(|| {
                DomainError::Validation("Selected fee requires a configured academic term".into())
            })?;
            let key = format!(
                "mandatory:{}:student:{}:{cycle}",
                template.id, enrollment.student_id
            );
            if existing.iter().any(|fee| {
                fee.org_id == ctx.tenant_id
                    && fee.fee_template_id == template_id
                    && already_in_fee_cycle(
                        fee,
                        &key,
                        &cycle,
                        enrollment.period_id,
                        &periods,
                        timezone,
                    )
            }) {
                continue;
            }
            let (fee, inserted) = self
                .create_fee_invoice_from_template(
                    ctx,
                    ctx.tenant_id,
                    enrollment.period_id,
                    enrollment.student_id,
                    Some(enrollment.id),
                    &template,
                    None,
                    None,
                    None,
                    None,
                    Some(key),
                    None,
                    org_unit_id,
                )
                .await?;
            if inserted {
                fees.push(fee);
            }
        }
        Ok(fees)
    }

    pub(crate) async fn snapshot_registration_templates(
        &self,
        org_id: Uuid,
        section_level: Option<&str>,
        study_mode: StudyMode,
        mandatory: bool,
        optional: &BTreeMap<Uuid, Decimal>,
    ) -> Result<serde_json::Value, DomainError> {
        let mut templates = if mandatory {
            self.mandatory_templates(org_id, section_level, study_mode)
                .await?
        } else {
            Vec::new()
        };
        if !optional.is_empty() {
            templates.extend(
                self.fee_template_repo
                    .find_by_org(org_id)
                    .await?
                    .into_iter()
                    .filter(|template| {
                        template.org_id == org_id
                            && template.is_active
                            && !template.is_mandatory
                            && optional.contains_key(&template.id)
                    }),
            );
        }
        serde_json::to_value(templates).map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn mandatory_templates(
        &self,
        org_id: Uuid,
        section_level: Option<&str>,
        study_mode: StudyMode,
    ) -> Result<Vec<FeeTemplate>, DomainError> {
        let mut templates: Vec<_> = self
            .fee_template_repo
            .find_by_org(org_id)
            .await?
            .into_iter()
            .filter(|template| {
                template.org_id == org_id
                    && template.is_mandatory
                    && template.is_active
                    && fee_template_matches(template, section_level, study_mode)
            })
            .collect();
        templates.sort_unstable_by(|a, b| a.code.cmp(&b.code).then(a.id.cmp(&b.id)));
        Ok(templates)
    }

    pub(crate) async fn prepare_registration_discount(
        &self,
        ctx: &RequestContext,
        section_level: Option<&str>,
        study_mode: StudyMode,
        discount_template_id: Option<Uuid>,
        discount_amount: Option<Decimal>,
    ) -> Result<serde_json::Value, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;
        let (kind, amount, code) = match (discount_template_id, discount_amount) {
            (Some(id), None) => {
                let template = self
                    .discount_template_repo
                    .find_by_id(id)
                    .await?
                    .filter(|template| template.org_id == ctx.tenant_id && template.is_active)
                    .ok_or_else(|| DomainError::NotFound("Discount template not found".into()))?;
                if template.is_approval_required || template.eligibility_rules.is_some() {
                    return Err(DomainError::BusinessRule(
                        "Use the finance workflow for discounts with approval or eligibility rules"
                            .into(),
                    ));
                }
                (template.discount_type, template.value, Some(template.code))
            }
            (None, Some(amount)) => (DiscountType::FixedAmount, amount, None),
            _ => {
                return Err(DomainError::Validation(
                    "Select one registration discount".into(),
                ));
            }
        };
        if amount <= Decimal::ZERO
            || (kind == DiscountType::Percentage && amount > Decimal::from(100))
        {
            return Err(DomainError::Validation(
                "Invalid registration discount amount".into(),
            ));
        }
        let templates = self
            .mandatory_templates(ctx.tenant_id, section_level, study_mode)
            .await?;
        if templates.is_empty() {
            return Err(DomainError::Validation(
                "No eligible mandatory fees for this discount".into(),
            ));
        }

        let mut allocations = BTreeMap::new();
        if kind == DiscountType::FixedAmount {
            if templates
                .iter()
                .any(|template| template.currency_code != templates[0].currency_code)
            {
                return Err(DomainError::Validation(
                    "Fixed discounts require fees in one currency".into(),
                ));
            }
            let mut remaining = amount;
            for template in templates {
                let allocation = remaining.min(template.default_amount);
                allocations.insert(template.id, allocation);
                remaining -= allocation;
            }
            if remaining > Decimal::ZERO {
                return Err(DomainError::Validation(
                    "Discount exceeds the eligible mandatory fees".into(),
                ));
            }
        } else {
            for template in templates {
                let precision = self
                    .currency_repo
                    .find_by_code(ctx.tenant_id, &template.currency_code)
                    .await?
                    .map_or(2, |currency| currency.decimal_places.min(28));
                let allocation = (template.default_amount * amount / Decimal::from(100))
                    .round_dp(precision)
                    .min(template.default_amount);
                allocations.insert(template.id, allocation);
            }
        }
        Ok(serde_json::json!({"code": code, "allocations": allocations}))
    }

    async fn fee_billing_periods(
        &self,
        org_id: Uuid,
        period_id: Uuid,
    ) -> Result<
        (
            Option<Uuid>,
            Vec<orbis_domain::entities::academic_period::AcademicPeriod>,
        ),
        DomainError,
    > {
        let Some(repo) = &self.period_repo else {
            return Ok((None, Vec::new()));
        };
        let period = repo
            .find_by_id(period_id)
            .await?
            .filter(|period| period.org_id == org_id)
            .ok_or_else(|| DomainError::NotFound("Academic period not found".into()))?;
        let periods = repo
            .find_by_year(period.year_id)
            .await?
            .into_iter()
            .filter(|period| period.org_id == org_id)
            .collect();
        Ok((Some(period.year_id), periods))
    }

    /// Assess and post all mandatory fee templates applicable to a student's enrollment.
    /// Guarantees double-entry accounting integrity and idempotency per period/template.
    pub async fn assess_enrollment_fees(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        period_id: Uuid,
        student_id: Uuid,
        enrollment_id: Uuid,
        section_level: Option<&str>,
        study_mode: StudyMode,
        org_unit_id: Option<Uuid>,
    ) -> Result<Vec<StudentFee>, DomainError> {
        self.assess_mandatory_fees(
            ctx,
            org_id,
            period_id,
            student_id,
            enrollment_id,
            section_level,
            study_mode,
            org_unit_id,
            FeeAssessment::Registration,
        )
        .await
    }

    pub(crate) async fn assess_mandatory_fees(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        period_id: Uuid,
        student_id: Uuid,
        enrollment_id: Uuid,
        section_level: Option<&str>,
        study_mode: StudyMode,
        org_unit_id: Option<Uuid>,
        assessment: FeeAssessment,
    ) -> Result<Vec<StudentFee>, DomainError> {
        if org_id != ctx.tenant_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }

        let enrollment = match &self.enrollment_repo {
            Some(repo) => repo
                .find_by_id(enrollment_id)
                .await?
                .filter(|row| row.org_id == org_id && row.student_id == student_id),
            None => None,
        };
        let snapshot = enrollment
            .as_ref()
            .filter(|_| assessment == FeeAssessment::Registration)
            .and_then(|row| row.meta.get("registration_fee_templates"));
        let templates: Vec<FeeTemplate> = match snapshot {
            Some(snapshot) => serde_json::from_value::<Vec<FeeTemplate>>(snapshot.clone())
                .map_err(|error| DomainError::Internal(error.to_string()))?
                .into_iter()
                .filter(|template| template.is_mandatory && template.org_id == org_id)
                .collect(),
            None => {
                self.mandatory_templates(org_id, section_level, study_mode)
                    .await?
            }
        };
        if templates.is_empty() {
            return Ok(Vec::new());
        }
        let timezone = self.organization_timezone(org_id).await?;
        let billing_time = if snapshot.is_some() {
            enrollment
                .as_ref()
                .map(|row| row.enrolled_at)
                .unwrap_or_else(Utc::now)
        } else {
            Utc::now()
        };
        let billing_month = enrollment
            .as_ref()
            .filter(|_| snapshot.is_some())
            .and_then(|row| row.meta.get("registration_billing_month"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| {
                billing_time
                    .with_timezone(&timezone)
                    .format("%Y-%m")
                    .to_string()
            });
        let existing_fees = self.student_fee_repo.find_by_student(student_id).await?;
        let registration_discount = enrollment
            .as_ref()
            .and_then(|row| row.meta.get("registration_discount"));
        let (academic_year, periods) = self.fee_billing_periods(org_id, period_id).await?;
        let mut created_fees = Vec::new();
        for template in templates.into_iter().filter(|template| {
            assessment != FeeAssessment::Recurring
                || matches!(
                    template.frequency,
                    FeeFrequency::Monthly | FeeFrequency::PerTerm
                )
        }) {
            let Some(cycle) = fee_cycle(
                template.frequency,
                academic_year,
                period_id,
                &periods,
                billing_time,
                &billing_month,
            ) else {
                continue;
            };
            let key = format!("mandatory:{}:student:{}:{cycle}", template.id, student_id);
            if existing_fees.iter().any(|fee| {
                fee.org_id == org_id
                    && fee.fee_template_id == template.id
                    && already_in_fee_cycle(fee, &key, &cycle, period_id, &periods, timezone)
            }) {
                continue;
            }

            let first_bill = !existing_fees.iter().any(|fee| {
                fee.enrollment_id == Some(enrollment_id) && fee.fee_template_id == template.id
            });
            let discount = registration_discount.filter(|_| first_bill);
            let discount_amount = discount
                .and_then(|plan| plan.get("allocations")?.get(template.id.to_string()))
                .map(|value| serde_json::from_value::<Decimal>(value.clone()))
                .transpose()
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            let discount_code = discount.and_then(|plan| plan.get("code")?.as_str());

            let (fee, inserted) = self
                .create_fee_invoice_from_template(
                    ctx,
                    org_id,
                    period_id,
                    student_id,
                    Some(enrollment_id),
                    &template,
                    discount_amount,
                    discount_code,
                    None,
                    None,
                    Some(key),
                    Some(format!("Auto-assigned mandatory fee: {}", template.name)),
                    org_unit_id,
                )
                .await?;
            if inserted {
                created_fees.push(fee);
            }
        }

        Ok(created_fees)
    }

    #[allow(clippy::too_many_arguments)]
    async fn create_fee_invoice_from_template(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        period_id: Uuid,
        student_id: Uuid,
        enrollment_id: Option<Uuid>,
        template: &FeeTemplate,
        discount_amount: Option<Decimal>,
        discount_code: Option<&str>,
        due_date: Option<chrono::NaiveDate>,
        installment_number: Option<u32>,
        billing_key: Option<String>,
        notes: Option<String>,
        org_unit_id: Option<Uuid>,
    ) -> Result<(StudentFee, bool), DomainError> {
        if template.org_id != org_id {
            return Err(DomainError::Unauthorized(
                "Fee template belongs to another organization".into(),
            ));
        }
        if !template.is_active {
            return Err(DomainError::Validation(format!(
                "Fee template '{}' is inactive",
                template.name
            )));
        }

        let discount = discount_amount.unwrap_or(Decimal::ZERO);
        if discount < Decimal::ZERO {
            return Err(DomainError::Validation(
                "Discount amount cannot be negative".into(),
            ));
        }
        if discount > template.default_amount {
            return Err(DomainError::Validation(format!(
                "Discount ({}) cannot exceed fee amount ({})",
                discount, template.default_amount
            )));
        }
        let (subtotal_amount, tax_amount, net_amount) =
            orbis_domain::entities::fee_template::calculate_fee_tax_breakdown(
                template.default_amount,
                discount,
                template.tax_rate,
                template.is_tax_inclusive,
            );

        let now = Utc::now();
        let current_date = self.current_financial_date(org_id).await?;
        let accounting_calendar = self
            .validate_and_resolve_calendar(org_id, current_date)
            .await?;
        let fee_id = Uuid::new_v4();

        let org_settings = self.policy_repo.get_settings(org_id).await?;
        let due_days = if org_settings.finance.invoice_due_days > 0 {
            org_settings.finance.invoice_due_days as i64
        } else {
            30
        };

        let resolved_org_unit_id = match org_unit_id {
            Some(id) => Some(id),
            None => {
                self.resolve_student_org_unit_id(org_id, Some(student_id))
                    .await
            }
        };

        let fee = StudentFee {
            id: fee_id,
            org_id,
            period_id,
            student_id,
            enrollment_id,
            fee_template_id: template.id,
            original_amount: template.default_amount,
            discount_amount: discount,
            subtotal_amount,
            tax_rate: template.tax_rate,
            tax_amount,
            net_amount,
            paid_amount: Decimal::ZERO,
            balance_due: net_amount,
            status: if net_amount == Decimal::ZERO {
                FeeStatus::Paid
            } else {
                FeeStatus::Pending
            },
            due_date: due_date.unwrap_or_else(|| current_date + chrono::Duration::days(due_days)),
            discount_details: None,
            installment_number,
            billing_key,
            notes,
            created_by: ctx.user_id(),
            created_at: now,
            updated_at: now,
        };

        let exchange_rate = self
            .rate_to_base(
                org_id,
                &template.currency_code,
                &org_settings.finance.currency,
                current_date,
            )
            .await?;

        let receivable_account_id = if let Some(repo) = &self.student_repo {
            let student = repo
                .find_detail_by_id(student_id)
                .await?
                .filter(|detail| detail.student.org_id == org_id && !detail.student.is_deleted)
                .ok_or_else(|| DomainError::NotFound("Student not found".into()))?;
            let base = self
                .get_account(org_id, template.receivable_account_id)
                .await?
                .filter(|account| {
                    account.account_type == AccountType::Asset
                        && is_receivable_account(account, org_id, &template.currency_code)
                })
                .ok_or_else(|| {
                    DomainError::Validation("Fee receivable account is unavailable".into())
                })?;
            self.person_posting_account(
                ctx,
                &base,
                "student",
                student_id,
                student.person.full_name(),
                student.person.full_name_ar(),
            )
            .await?
            .id
        } else {
            template.receivable_account_id
        };

        // Double-entry ledger accrual for student fee invoice (قيد استحقاق الرسوم)
        let journal_entry_id = Uuid::new_v4();
        let mut lines = Vec::new();
        if net_amount > Decimal::ZERO {
            lines.push(JournalEntryLine {
                id: Uuid::new_v4(),
                account_id: receivable_account_id,
                debit_amount: net_amount,
                credit_amount: Decimal::ZERO,
                currency_code: Some(template.currency_code.clone()),
                exchange_rate,
                base_debit_amount: net_amount * exchange_rate,
                base_credit_amount: Decimal::ZERO,
                org_unit_id: resolved_org_unit_id,
                cost_center_id: None,
                line_index: 1,
                description: Some(format!("Student fee invoice: {}", template.name)),
                entity_type: Some("student".into()),
                entity_id: Some(student_id),
            });
        }

        if discount > Decimal::ZERO {
            let purpose = Self::resolve_discount_purpose(discount_code);
            let discount_acct = self
                .resolve_default_account(org_id, purpose)
                .await
                .map(|a| a.id)
                .unwrap_or(template.revenue_account_id);

            lines.push(JournalEntryLine {
                id: Uuid::new_v4(),
                account_id: discount_acct,
                debit_amount: discount,
                credit_amount: Decimal::ZERO,
                currency_code: Some(template.currency_code.clone()),
                exchange_rate,
                base_debit_amount: discount * exchange_rate,
                base_credit_amount: Decimal::ZERO,
                org_unit_id: resolved_org_unit_id,
                cost_center_id: None,
                line_index: 2,
                description: Some("Fee concession / discount applied".into()),
                entity_type: Some("student".into()),
                entity_id: Some(student_id),
            });
        }

        let revenue_credit_amount = subtotal_amount + discount;
        lines.push(JournalEntryLine {
            id: Uuid::new_v4(),
            account_id: template.revenue_account_id,
            debit_amount: Decimal::ZERO,
            credit_amount: revenue_credit_amount,
            currency_code: Some(template.currency_code.clone()),
            exchange_rate,
            base_debit_amount: Decimal::ZERO,
            base_credit_amount: revenue_credit_amount * exchange_rate,
            org_unit_id: resolved_org_unit_id,
            cost_center_id: None,
            line_index: 3,
            description: Some(format!("Educational revenue: {}", template.name)),
            entity_type: Some("student".into()),
            entity_id: Some(student_id),
        });

        if tax_amount > Decimal::ZERO {
            let vat_acct = self
                .resolve_default_account(org_id, AccountPurpose::VatOutputPayable)
                .await?
                .id;
            lines.push(JournalEntryLine {
                id: Uuid::new_v4(),
                account_id: vat_acct,
                debit_amount: Decimal::ZERO,
                credit_amount: tax_amount,
                currency_code: Some(template.currency_code.clone()),
                exchange_rate,
                base_debit_amount: Decimal::ZERO,
                base_credit_amount: tax_amount * exchange_rate,
                org_unit_id: resolved_org_unit_id,
                cost_center_id: None,
                line_index: 4,
                description: Some(format!(
                    "VAT ({}%) on fee: {}",
                    template.tax_rate, template.name
                )),
                entity_type: Some("student".into()),
                entity_id: Some(student_id),
            });
        }

        let gross_entry_amount = net_amount + discount;
        let invoice_entry = JournalEntry {
            id: journal_entry_id,
            org_id,
            reference_number: format!(
                "INV-{}",
                fee_id.to_string().chars().take(8).collect::<String>()
            ),
            accounting_date: current_date,
            amount: gross_entry_amount,
            currency_code: template.currency_code.clone(),
            exchange_rate,
            base_amount: gross_entry_amount * exchange_rate,
            debit_account_id: receivable_account_id,
            credit_account_id: template.revenue_account_id,
            description: format!("Tuition fee invoice for student: {}", template.name),
            description_ar: Some(format!(
                "فاتورة رسوم دراسية: {}",
                template
                    .name_ar
                    .clone()
                    .unwrap_or_else(|| template.name.clone())
            )),
            source_type: "student_fee_invoice".into(),
            source_id: Some(fee_id),
            status: JournalPostingStatus::Posted,
            lines,
            is_reversed: false,
            reversed_by: None,
            reversal_reason: None,
            created_by: ctx.user_id(),
            created_at: now,
            updated_at: now,
            updated_by: ctx.user_id(),
            org_unit_id: resolved_org_unit_id,
            calendar_id: accounting_calendar,
            period_id: None,
            document_type: Some("student_fee".into()),
            version: 1,
        };

        let saved_fee = self
            .student_fee_repo
            .save_fee_invoice(ctx, &fee, &invoice_entry)
            .await?;
        let inserted = saved_fee.id == fee.id;
        Ok((saved_fee, inserted))
    }

    pub async fn create_fee_template(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        code: Option<String>,
        name: String,
        name_ar: Option<String>,
        category: Option<String>,
        amount: Decimal,
        currency_code: String,
        receivable_account_id: Option<Uuid>,
        revenue_account_id: Option<Uuid>,
        applicable_levels: Option<Vec<String>>,
        frequency: Option<String>,
        is_mandatory: Option<bool>,
        tax_rate: Option<Decimal>,
        is_tax_inclusive: Option<bool>,
    ) -> Result<FeeTemplate, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        if name.trim().is_empty() {
            return Err(DomainError::Validation(
                "Fee template name is required".into(),
            ));
        }
        if amount <= Decimal::ZERO {
            return Err(DomainError::Validation(
                "Fee template amount must be greater than zero".into(),
            ));
        }

        let category = category.unwrap_or_else(|| "tuition".to_string());
        let receivable_purpose = match category.as_str() {
            "transport" => AccountPurpose::StudentReceivableTransport,
            "activity" => AccountPurpose::StudentReceivableActivities,
            _ => AccountPurpose::StudentReceivableTuition,
        };
        let revenue_purpose = match category.as_str() {
            "registration" => AccountPurpose::RegistrationRevenue,
            "transport" => AccountPurpose::TransportRevenue,
            "books" => AccountPurpose::BooksRevenue,
            _ => AccountPurpose::TuitionRevenue,
        };
        let receivable_account_id = match receivable_account_id {
            Some(id) => id,
            None => {
                self.resolve_default_account_for_currency(
                    org_id,
                    receivable_purpose,
                    &currency_code,
                )
                .await?
                .id
            }
        };
        let revenue_account_id = match revenue_account_id {
            Some(id) => id,
            None => {
                self.resolve_default_account_for_currency(org_id, revenue_purpose, &currency_code)
                    .await?
                    .id
            }
        };
        let frequency = parse_fee_frequency(frequency.as_deref().unwrap_or("yearly"))?;
        let tax_rate = tax_rate.unwrap_or(Decimal::ZERO);
        if tax_rate < Decimal::ZERO || tax_rate > Decimal::from(100) {
            return Err(DomainError::Validation(
                "Tax rate must be between 0 and 100".into(),
            ));
        }
        let now = Utc::now();
        let tmpl_id = Uuid::new_v4();

        let tmpl = FeeTemplate {
            id: tmpl_id,
            org_id,
            code: code.unwrap_or_else(|| {
                format!(
                    "FEE-{}",
                    tmpl_id.to_string().chars().take(6).collect::<String>()
                )
            }),
            name,
            name_ar,
            category,
            default_amount: amount,
            currency_code,
            frequency,
            receivable_account_id,
            revenue_account_id,
            applicable_levels,
            applicable_study_modes: None,
            is_mandatory: is_mandatory.unwrap_or(true),
            is_active: true,
            tax_rate,
            is_tax_inclusive: is_tax_inclusive.unwrap_or(false),
            created_at: now,
            updated_at: now,
        };

        validate_fee_template_accounts(self.account_repo.as_ref(), &tmpl).await?;
        self.fee_template_repo.save(ctx, &tmpl).await?;
        Ok(tmpl)
    }

    /// List fee templates
    pub async fn list_fee_templates(&self, org_id: Uuid) -> Result<Vec<FeeTemplate>, DomainError> {
        self.fee_template_repo.find_by_org(org_id).await
    }

    /// Get fee template
    pub async fn get_fee_template(
        &self,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<Option<FeeTemplate>, DomainError> {
        let tmpl = self.fee_template_repo.find_by_id(id).await?;
        if let Some(ref t) = tmpl {
            if t.org_id != org_id {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            }
        }
        Ok(tmpl)
    }

    /// Update fee template
    pub async fn update_fee_template(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        id: Uuid,
        code: Option<String>,
        name: String,
        name_ar: Option<String>,
        category: Option<String>,
        default_amount: Decimal,
        currency_code: Option<String>,
        revenue_account_id: Option<Uuid>,
        receivable_account_id: Option<Uuid>,
        applicable_levels: Option<Vec<String>>,
        frequency: Option<String>,
        is_mandatory: Option<bool>,
        is_active: Option<bool>,
        tax_rate: Option<Decimal>,
        is_tax_inclusive: Option<bool>,
    ) -> Result<FeeTemplate, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        let mut tmpl = self
            .fee_template_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("Fee template {} not found", id)))?;

        if tmpl.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        if default_amount <= Decimal::ZERO {
            return Err(DomainError::Validation(
                "Fee template amount must be greater than zero".into(),
            ));
        }

        tmpl.name = name;
        tmpl.name_ar = name_ar;
        if let Some(c) = code {
            if !c.trim().is_empty() {
                tmpl.code = c;
            }
        }
        if let Some(cat) = category {
            tmpl.category = cat;
        }
        tmpl.default_amount = default_amount;
        if let Some(cur) = currency_code {
            tmpl.currency_code = cur;
        }
        if let Some(rev) = revenue_account_id {
            tmpl.revenue_account_id = rev;
        }
        if let Some(rec) = receivable_account_id {
            tmpl.receivable_account_id = rec;
        }
        if let Some(freq) = frequency {
            tmpl.frequency = parse_fee_frequency(&freq)?;
        }
        if let Some(mand) = is_mandatory {
            tmpl.is_mandatory = mand;
        }
        if let Some(act) = is_active {
            tmpl.is_active = act;
        }
        if let Some(rate) = tax_rate {
            if rate < Decimal::ZERO || rate > Decimal::from(100) {
                return Err(DomainError::Validation(
                    "Tax rate must be between 0 and 100".into(),
                ));
            }
            tmpl.tax_rate = rate;
        }
        if let Some(incl) = is_tax_inclusive {
            tmpl.is_tax_inclusive = incl;
        }
        tmpl.applicable_levels = applicable_levels;
        tmpl.updated_at = Utc::now();

        validate_fee_template_accounts(self.account_repo.as_ref(), &tmpl).await?;
        self.fee_template_repo.save(ctx, &tmpl).await?;

        Ok(tmpl)
    }

    /// Delete fee template
    pub async fn delete_fee_template(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        let tmpl = self
            .fee_template_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("Fee template {} not found", id)))?;

        if tmpl.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }

        self.fee_template_repo.delete(ctx, &tmpl).await?;

        Ok(())
    }

    /// Create general ledger account
    pub async fn create_account(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        code: String,
        name: String,
        name_ar: Option<String>,
        account_type: orbis_domain::entities::account::AccountType,
        sub_type: Option<String>,
        currency_code: Option<String>,
        parent_id: Option<Uuid>,
    ) -> Result<Account, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        validate_account_subtype(account_type, sub_type.as_deref())?;
        let code = code.trim().to_owned();
        let name = name.trim().to_owned();
        validate_account_identity(&code, &name)?;
        if self
            .account_repo
            .find_by_code(org_id, &code)
            .await?
            .is_some()
        {
            return Err(DomainError::Validation(
                "An account with this code already exists".into(),
            ));
        }
        let (path, depth) = if let Some(parent_id) = parent_id {
            let parent = self
                .get_account(org_id, parent_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Parent account not found".into()))?;
            validate_new_account_parent(&parent, &self.fixed_finance_account_ids(org_id).await?)?;
            if parent.account_type != account_type {
                return Err(DomainError::Validation(
                    "Select an active parent in the same account category".into(),
                ));
            }
            (
                format!("{}/{}/", parent.path.trim_end_matches('/'), code),
                parent.depth + 1,
            )
        } else {
            (format!("/{}/", code), 0)
        };
        let now = Utc::now();
        let account = Account {
            id: Uuid::new_v4(),
            org_id,
            code,
            name,
            name_ar,
            account_type,
            sub_type,
            parent_id,
            path,
            depth,
            currency_code: currency_code.clone(),
            allow_multi_currency: currency_code.is_none(),
            org_unit_id: None,
            entity_type: None,
            entity_id: None,
            is_control_account: false,
            is_system_account: false,
            is_active: true,
            balances: serde_json::json!({}),
            created_by: ctx.user_id(),
            updated_by: ctx.user_id(),
            version: 1,
            created_at: now,
            updated_at: now,
        };

        self.account_repo.save(ctx, &account).await?;
        Ok(account)
    }

    /// Get general ledger account
    pub async fn get_account(
        &self,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<Option<Account>, DomainError> {
        let acct = self.account_repo.find_by_id(id).await?;
        if let Some(ref a) = acct {
            if a.org_id != org_id {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            }
        }
        Ok(acct)
    }

    /// Update general ledger account
    pub async fn update_account(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        id: Uuid,
        code: String,
        name: String,
        name_ar: Option<String>,
        account_type: orbis_domain::entities::account::AccountType,
        sub_type: Option<String>,
        parent_id: Option<Uuid>,
        currency_code: Option<String>,
        is_active: bool,
    ) -> Result<Account, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        let mut account = self
            .account_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("Account {} not found", id)))?;

        if account.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }

        self.validate_cashier_posting_accounts(ctx, org_id, [id])
            .await?;
        let code = code.trim().to_owned();
        let name = name.trim().to_owned();
        if account.code != code || account.name != name {
            validate_account_identity(&code, &name)?;
        }
        let all_accounts = self.account_repo.find_by_org(org_id).await?;
        let current_purpose_ids = resolved_purpose_account_ids(&all_accounts);
        let fixed_account_ids: HashSet<Uuid> =
            current_purpose_ids.iter().flatten().copied().collect();
        if account.account_type != account_type || account.sub_type != sub_type {
            validate_account_subtype(account_type, sub_type.as_deref())?;
        }
        let currency_code = currency_code.filter(|c| !c.trim().is_empty());
        let changes_posting_structure = account.code != code
            || account.account_type != account_type
            || account.sub_type != sub_type
            || account.parent_id != parent_id
            || account.currency_code != currency_code
            || account.is_active != is_active;
        let has_children = all_accounts
            .iter()
            .any(|candidate| candidate.parent_id == Some(id));

        if (fixed_account_ids.contains(&id)
            || account.is_system_account
            || account.is_control_account)
            && changes_posting_structure
        {
            return Err(DomainError::Validation(
                "This account is used by a fixed finance purpose; its code, type, parent, currency, and active status cannot be changed".into(),
            ));
        }
        if has_children && changes_posting_structure {
            return Err(DomainError::Validation(
                "An account with child accounts cannot have its posting structure changed".into(),
            ));
        }

        let parent = match parent_id {
            Some(parent_id) => {
                let parent = all_accounts
                    .iter()
                    .find(|candidate| candidate.id == parent_id)
                    .ok_or_else(|| {
                        DomainError::NotFound(format!("Parent account {} not found", parent_id))
                    })?;
                if account.parent_id != Some(parent_id) {
                    validate_new_account_parent(parent, &fixed_account_ids)?;
                }
                if (account.parent_id != Some(parent_id) || account.account_type != account_type)
                    && parent.account_type != account_type
                {
                    return Err(DomainError::Validation(
                        "Select a parent in the same account category".into(),
                    ));
                }

                let mut ancestor = Some(parent_id);
                let mut visited = HashSet::new();
                while let Some(ancestor_id) = ancestor {
                    if ancestor_id == id || !visited.insert(ancestor_id) {
                        return Err(DomainError::Validation(
                            "The account hierarchy cannot contain a cycle".into(),
                        ));
                    }
                    ancestor = all_accounts
                        .iter()
                        .find(|candidate| candidate.id == ancestor_id)
                        .and_then(|candidate| candidate.parent_id);
                }
                Some(parent)
            }
            None => None,
        };

        let mut proposed_accounts = all_accounts.clone();
        if let Some(proposed) = proposed_accounts
            .iter_mut()
            .find(|candidate| candidate.id == id)
        {
            proposed.code = code.clone();
            proposed.account_type = account_type;
            proposed.sub_type = sub_type.clone();
            proposed.parent_id = parent_id;
            proposed.currency_code = currency_code.clone();
            proposed.is_active = is_active;
        }
        let proposed_purpose_ids = resolved_purpose_account_ids(&proposed_accounts);
        if current_purpose_ids
            .iter()
            .zip(&proposed_purpose_ids)
            .any(|(current, proposed)| current.is_some() && current != proposed)
        {
            return Err(DomainError::Validation(
                "This change would redirect a fixed finance purpose to another account".into(),
            ));
        }

        account.code = code.clone();
        account.name = name;
        account.name_ar = name_ar;
        account.account_type = account_type;
        account.sub_type = sub_type;
        account.parent_id = parent_id;
        account.path = match parent {
            Some(parent) => format!("{}{}/", parent.path.trim_end_matches('/'), code),
            None => format!("/{}/", code),
        };
        account.depth = parent.map_or(0, |parent| parent.depth + 1);
        account.currency_code = currency_code;
        account.allow_multi_currency = account.currency_code.is_none();
        account.is_active = is_active;
        account.updated_by = ctx.user_id();
        account.updated_at = Utc::now();
        account.version += 1;

        self.account_repo.save(ctx, &account).await?;

        Ok(account)
    }

    /// Delete general ledger account
    pub async fn delete_account(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        let account = self
            .account_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("Account {} not found", id)))?;

        if account.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }

        self.validate_cashier_posting_accounts(ctx, org_id, [id])
            .await?;
        let all_accounts = self.account_repo.find_by_org(org_id).await?;
        let fixed_account_ids: HashSet<Uuid> = resolved_purpose_account_ids(&all_accounts)
            .into_iter()
            .flatten()
            .collect();
        if account.is_system_account
            || account.is_control_account
            || fixed_account_ids.contains(&id)
        {
            return Err(DomainError::Validation(
                "Cannot delete a system, control, or fixed finance purpose account".into(),
            ));
        }
        if all_accounts
            .iter()
            .any(|candidate| candidate.parent_id == Some(id))
        {
            return Err(DomainError::Validation(
                "Cannot delete an account that has child accounts".into(),
            ));
        }

        if self
            .journal_repo
            .find_by_org(org_id)
            .await?
            .iter()
            .any(|entry| {
                entry.debit_account_id == id
                    || entry.credit_account_id == id
                    || entry.lines.iter().any(|line| line.account_id == id)
            })
        {
            return Err(DomainError::Validation(
                "An account with journal activity cannot be deleted".into(),
            ));
        }
        self.account_repo.delete(ctx, &account).await?;

        Ok(())
    }

    /// List general ledger accounts
    pub async fn list_accounts(&self, org_id: Uuid) -> Result<Vec<Account>, DomainError> {
        let date = self.current_financial_date(org_id).await?;
        let (mut accounts, mut balances) = tokio::try_join!(
            self.account_repo.find_by_org(org_id),
            self.journal_repo.account_balances_at(org_id, date)
        )?;
        for account in &mut accounts {
            let mut amounts = balances.remove(&account.id).unwrap_or_default();
            if matches!(
                account.account_type,
                AccountType::Liability | AccountType::Equity | AccountType::Revenue
            ) {
                for amount in amounts.values_mut() {
                    *amount = -*amount;
                }
            }
            if !amounts.is_empty() {
                account.balances = serde_json::to_value(amounts)
                    .map_err(|error| DomainError::Internal(error.to_string()))?;
            }
        }
        Ok(accounts)
    }

    /// List student fees
    pub async fn list_student_fees(
        &self,
        org_id: Uuid,
        mut filter: StudentFeeFilter,
    ) -> Result<PaginatedList<StudentFee>, DomainError> {
        if filter.is_overdue == Some(true) {
            let yesterday = self
                .current_financial_date(org_id)
                .await?
                .pred_opt()
                .ok_or_else(|| DomainError::Validation("Invalid overdue date".into()))?;
            filter.to_date = Some(filter.to_date.map_or(yesterday, |date| date.min(yesterday)));
        }
        self.student_fee_repo.list(org_id, filter).await
    }

    pub async fn summarize_student_fees(
        &self,
        org_id: Uuid,
        filter: StudentFeeFilter,
    ) -> Result<Vec<StudentFeeSummary>, DomainError> {
        self.student_fee_repo
            .summarize_by_currency(org_id, filter)
            .await
            .map(|summaries| {
                summaries
                    .into_iter()
                    .map(|summary| StudentFeeSummary {
                        currency: summary.currency,
                        due: summary.due,
                        paid: summary.paid,
                        balance: summary.balance,
                    })
                    .collect()
            })
    }

    pub async fn get_finance_overview(
        &self,
        org_id: Uuid,
        filter: StudentFeeFilter,
    ) -> Result<orbis_domain::entities::student_fee::FinanceOverviewSummary, DomainError> {
        let today = self.current_financial_date(org_id).await?;
        self.student_fee_repo
            .finance_overview(org_id, today, filter)
            .await
    }

    /// List payments
    pub async fn list_payments(
        &self,
        org_id: Uuid,
        mut filter: PaymentFilter,
        from_date: Option<NaiveDate>,
        to_date: Option<NaiveDate>,
    ) -> Result<PaginatedList<Payment>, DomainError> {
        if from_date.is_some_and(|from| to_date.is_some_and(|to| from > to)) {
            return Err(DomainError::Validation("Invalid payment date range".into()));
        }
        if from_date.is_some() || to_date.is_some() {
            let timezone = self.organization_timezone(org_id).await?;
            filter.from_date = from_date
                .map(|date| payment_day_start(date, timezone))
                .transpose()?;
            filter.to_date_exclusive = to_date
                .map(|date| {
                    let next_day = date.succ_opt().ok_or_else(|| {
                        DomainError::Validation("Invalid payment end date".into())
                    })?;
                    payment_day_start(next_day, timezone)
                })
                .transpose()?;
        }
        self.payment_repo.list(org_id, filter).await
    }

    /// Reverse an existing posted journal entry
    pub async fn reverse_journal_entry(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        entry_id: Uuid,
        reason: String,
    ) -> Result<JournalEntry, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        let reason = reason.trim();
        if reason.is_empty() || reason.chars().count() > 500 {
            return Err(DomainError::Validation(
                "Enter a reversal reason between 1 and 500 characters".into(),
            ));
        }

        let original_entry = self
            .journal_repo
            .find_by_id(entry_id)
            .await?
            .ok_or_else(|| {
                DomainError::NotFound(format!("Journal entry {} not found", entry_id))
            })?;

        if original_entry.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }

        if matches!(
            original_entry.source_type.as_str(),
            "student_payment"
                | "payment"
                | "account_receipt"
                | "student_fee_invoice"
                | "student_fee_refund"
                | "receipt_correction"
                | "closing"
                | "reversal"
                | "journal_reversal"
        ) {
            return Err(DomainError::Validation(
                "Manage this entry from its source document".into(),
            ));
        }
        if original_entry.is_reversed || original_entry.status != JournalPostingStatus::Posted {
            return Err(DomainError::Validation(
                "Only posted, unreconciled journal entries can be reversed".into(),
            ));
        }

        if original_entry.source_type == "payroll_accrual" {
            let period = original_entry
                .reference_number
                .strip_prefix("PAYROLL-")
                .unwrap_or("");
            let voucher_reference = format!("PAYROLL-DISB-{period}");
            if self
                .journal_repo
                .find_by_org(org_id)
                .await?
                .iter()
                .any(|entry| {
                    entry.source_type == "disbursement_voucher"
                        && (entry.source_id == Some(original_entry.id)
                            || entry.reference_number == voucher_reference)
                        && !entry.is_reversed
                        && matches!(
                            entry.status,
                            JournalPostingStatus::Posted | JournalPostingStatus::Reconciled
                        )
                })
            {
                return Err(DomainError::Conflict(
                    "Reverse the payroll disbursement before reversing the accrual".into(),
                ));
            }
        }

        self.validate_cashier_posting_accounts(
            ctx,
            org_id,
            original_entry
                .lines
                .iter()
                .map(|line| line.account_id)
                .chain([
                    original_entry.debit_account_id,
                    original_entry.credit_account_id,
                ]),
        )
        .await?;

        let date = self.current_financial_date(org_id).await?;
        let calendar_id = self.validate_and_resolve_calendar(org_id, date).await?;
        let mut reversing_entry = Self::reversal_entry(ctx, original_entry, date, reason);
        reversing_entry.calendar_id = calendar_id;
        reversing_entry.period_id = None;
        self.journal_repo
            .save_reversal(ctx, &reversing_entry, entry_id, reason, None)
            .await?;
        Ok(reversing_entry)
    }

    fn reversal_entry(
        ctx: &RequestContext,
        original_entry: JournalEntry,
        current_date: NaiveDate,
        reason: &str,
    ) -> JournalEntry {
        let now = Utc::now();
        let org_id = original_entry.org_id;
        let user_id = ctx.user_id().unwrap_or(Uuid::nil());
        // Create opposing reversing entry
        let reversal_id = Uuid::new_v4();
        let reversal_lines: Vec<JournalEntryLine> = original_entry
            .lines
            .into_iter()
            .map(|l| JournalEntryLine {
                id: Uuid::new_v4(),
                account_id: l.account_id,
                debit_amount: l.credit_amount,
                credit_amount: l.debit_amount,
                currency_code: l.currency_code,
                exchange_rate: l.exchange_rate,
                base_debit_amount: l.base_credit_amount,
                base_credit_amount: l.base_debit_amount,
                org_unit_id: l.org_unit_id,
                cost_center_id: l.cost_center_id,
                line_index: l.line_index,
                description: Some(format!("Reversal: {}", l.description.unwrap_or_default())),
                entity_type: l.entity_type,
                entity_id: l.entity_id,
            })
            .collect();

        JournalEntry {
            id: reversal_id,
            org_id,
            reference_number: format!("REV-{}", original_entry.reference_number),
            accounting_date: current_date,
            amount: original_entry.amount,
            currency_code: original_entry.currency_code,
            exchange_rate: original_entry.exchange_rate,
            base_amount: original_entry.base_amount,
            debit_account_id: original_entry.credit_account_id,
            credit_account_id: original_entry.debit_account_id,
            description: format!(
                "Reversal of {}: {}",
                original_entry.reference_number, reason
            ),
            description_ar: None,
            source_type: "reversal".into(),
            source_id: Some(original_entry.id),
            status: JournalPostingStatus::Posted,
            lines: reversal_lines,
            is_reversed: false,
            reversed_by: None,
            reversal_reason: None,
            created_by: Some(user_id),
            created_at: now,
            updated_at: now,
            updated_by: Some(user_id),
            org_unit_id: original_entry.org_unit_id,
            calendar_id: original_entry.calendar_id,
            period_id: original_entry.period_id,
            document_type: Some("reversal".into()),
            version: 1,
        }
    }

    pub async fn edit_payment_reference(
        &self,
        ctx: &RequestContext,
        payment_id: Uuid,
        reference: String,
        reason: String,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::ProcessPayment)
            .await?;
        let reference = reference.trim();
        let reason = reason.trim();
        if reference.chars().count() > 200 || reason.is_empty() || reason.chars().count() > 500 {
            return Err(DomainError::Validation(
                "Invalid reference or edit reason".into(),
            ));
        }
        let payment = self
            .payment_repo
            .find_by_id(payment_id)
            .await?
            .filter(|payment| payment.org_id == ctx.tenant_id)
            .ok_or_else(|| DomainError::NotFound("Payment not found".into()))?;
        if !matches!(
            payment.method,
            PaymentMethod::Cash | PaymentMethod::BankTransfer | PaymentMethod::Check
        ) {
            return Err(DomainError::Validation(
                "Gateway payment references cannot be changed".into(),
            ));
        }
        self.validate_cashier_posting_accounts(ctx, ctx.tenant_id, [payment.account_id])
            .await?;
        self.payment_repo
            .update_payment_reference(
                ctx,
                &payment,
                (!reference.is_empty()).then(|| reference.to_owned()),
                reason,
            )
            .await
    }

    pub async fn correct_payment(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        payment_id: Uuid,
        reason: String,
    ) -> Result<JournalEntry, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ProcessPayment)
            .await?;
        let reason = reason.trim();
        if reason.is_empty() || reason.chars().count() > 500 {
            return Err(DomainError::Validation(
                "Enter a correction reason between 1 and 500 characters".into(),
            ));
        }
        let payment = self
            .payment_repo
            .find_by_id(payment_id)
            .await?
            .filter(|payment| payment.org_id == org_id)
            .ok_or_else(|| DomainError::NotFound("Payment not found".into()))?;
        if !matches!(
            payment.method,
            PaymentMethod::Cash | PaymentMethod::BankTransfer | PaymentMethod::Check
        ) {
            return Err(DomainError::Validation(
                "Only manual receipts can be corrected here".into(),
            ));
        }
        let original_id = payment
            .journal_entry_id
            .ok_or_else(|| DomainError::Validation("Payment has no posted journal entry".into()))?;
        let original = self
            .journal_repo
            .find_by_id(original_id)
            .await?
            .filter(|entry| {
                entry.org_id == org_id
                    && entry.source_id == Some(payment.id)
                    && matches!(
                        entry.source_type.as_str(),
                        "student_payment" | "account_receipt" | "payment"
                    )
            })
            .ok_or_else(|| DomainError::NotFound("Original receipt journal not found".into()))?;
        if original.is_reversed || original.status != JournalPostingStatus::Posted {
            return Err(DomainError::Conflict(
                "Receipt is already reversed or has been reconciled".into(),
            ));
        }
        self.validate_cashier_posting_accounts(
            ctx,
            org_id,
            original
                .lines
                .iter()
                .map(|line| line.account_id)
                .chain([payment.account_id]),
        )
        .await?;

        let date = self.current_financial_date(org_id).await?;
        let calendar_id = self.validate_and_resolve_calendar(org_id, date).await?;
        let fee_update = if let Some(fee_id) = payment.fee_id {
            let previous = self
                .student_fee_repo
                .find_by_id(fee_id)
                .await?
                .filter(|fee| {
                    fee.org_id == org_id
                        && fee.paid_amount >= payment.amount
                        && !matches!(fee.status, FeeStatus::Cancelled | FeeStatus::Refunded)
                })
                .ok_or_else(|| {
                    DomainError::Conflict("Original fee balance cannot be restored".into())
                })?;
            let mut updated = previous.clone();
            updated.paid_amount -= payment.amount;
            updated.balance_due = (updated.net_amount - updated.paid_amount).max(Decimal::ZERO);
            updated.status = if updated.paid_amount > Decimal::ZERO {
                FeeStatus::PartiallyPaid
            } else if updated.due_date < date {
                FeeStatus::Overdue
            } else {
                FeeStatus::Pending
            };
            updated.updated_at = Utc::now();
            Some((previous, updated))
        } else {
            // Legacy automatic allocations do not store a per-fee breakdown for the receipt.
            let accounts = self.account_repo.find_by_org(org_id).await?;
            let has_student_counterpart = original.lines.iter().any(|line| {
                line.credit_amount > Decimal::ZERO
                    && accounts.iter().any(|account| {
                        account.id == line.account_id
                            && account.entity_type.as_deref() == Some("student")
                    })
            });
            if payment.student_id.is_some() || has_student_counterpart {
                return Err(DomainError::Validation(
                    "This receipt has no exact per-fee allocation to reverse".into(),
                ));
            }
            None
        };
        let mut reversal = Self::reversal_entry(ctx, original, date, reason);
        reversal.source_type = "receipt_correction".into();
        reversal.document_type = Some("receipt_correction".into());
        reversal.calendar_id = calendar_id;
        reversal.period_id = None;
        self.journal_repo
            .save_reversal(
                ctx,
                &reversal,
                original_id,
                reason,
                Some((
                    payment.id,
                    fee_update
                        .as_ref()
                        .map(|(previous, updated)| (previous, updated)),
                )),
            )
            .await?;
        Ok(reversal)
    }

    /// Process a refund for a student fee
    pub async fn refund_student_fee(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        fee_id: Uuid,
        refund_amount: Decimal,
        payment_id: Option<Uuid>,
        notes: Option<String>,
    ) -> Result<StudentFee, DomainError> {
        self.permission_checker
            .check(ctx, Permission::ProcessPayment)
            .await?;

        let mut fee = self
            .student_fee_repo
            .find_by_id(fee_id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("Student fee {} not found", fee_id)))?;

        if fee.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }

        if refund_amount <= Decimal::ZERO || refund_amount > fee.paid_amount {
            return Err(DomainError::Validation(format!(
                "Invalid refund amount: {} (Paid: {})",
                refund_amount, fee.paid_amount
            )));
        }

        let payment = if let Some(id) = payment_id {
            self.payment_repo
                .find_by_id(id)
                .await?
                .filter(|payment| payment.org_id == org_id && payment.fee_id == Some(fee_id))
                .ok_or_else(|| {
                    DomainError::NotFound("Original payment not found for this fee".into())
                })?
        } else {
            let mut payments = self
                .payment_repo
                .find_by_student(fee.student_id)
                .await?
                .into_iter()
                .filter(|payment| payment.org_id == org_id && payment.fee_id == Some(fee_id));
            let payment = payments
                .next()
                .ok_or_else(|| DomainError::NotFound("Original payment not found".into()))?;
            if payments.next().is_some() {
                return Err(DomainError::Validation(
                    "Select the payment to refund".into(),
                ));
            }
            payment
        };
        if matches!(
            payment.method,
            PaymentMethod::CreditCard | PaymentMethod::Mada | PaymentMethod::ApplePay
        ) {
            return Err(DomainError::Validation(
                "Electronic payments require a gateway refund".into(),
            ));
        }
        let prior_refunds: Decimal = self
            .journal_repo
            .find_by_source(org_id, "student_fee_refund", payment.id)
            .await?
            .into_iter()
            .filter(|entry| !entry.is_reversed)
            .map(|entry| entry.amount)
            .sum();
        if refund_amount > payment.amount - prior_refunds {
            return Err(DomainError::Validation(
                "Refund exceeds the remaining balance of the original payment".into(),
            ));
        }
        let original_id = payment.journal_entry_id.ok_or_else(|| {
            DomainError::Validation("Original payment has no posted journal entry".into())
        })?;
        let original = self
            .journal_repo
            .find_by_id(original_id)
            .await?
            .filter(|entry| entry.org_id == org_id && !entry.is_reversed)
            .ok_or_else(|| {
                DomainError::Validation("Original payment journal is missing or reversed".into())
            })?;
        let treasury = self
            .get_account(org_id, payment.account_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Refund treasury account not found".into()))?;
        if !is_cash_or_bank_treasury(&treasury, org_id)
            || !account_accepts_currency(&treasury, &payment.currency_code)
        {
            return Err(DomainError::Validation(
                "Refund requires an active treasury accepting the original payment currency".into(),
            ));
        }
        self.validate_cashier_posting_accounts(
            ctx,
            org_id,
            [payment.account_id, original.credit_account_id],
        )
        .await?;
        let receivable = self
            .get_account(org_id, original.credit_account_id)
            .await?
            .filter(|account| is_receivable_account(account, org_id, &payment.currency_code))
            .ok_or_else(|| {
                DomainError::Validation("Original receivable account is unavailable".into())
            })?;
        let previous = fee.clone();
        let now = Utc::now();
        let id = Uuid::new_v4();
        let entry = JournalEntry {
            id,
            org_id,
            reference_number: format!("RFND-{}", id.simple()),
            accounting_date: self.current_financial_date(org_id).await?,
            amount: refund_amount,
            currency_code: payment.currency_code.clone(),
            exchange_rate: original.exchange_rate,
            base_amount: refund_amount * original.exchange_rate,
            debit_account_id: receivable.id,
            credit_account_id: treasury.id,
            description: notes.clone().unwrap_or_else(|| "Student fee refund".into()),
            description_ar: None,
            source_type: "student_fee_refund".into(),
            source_id: Some(payment.id),
            status: JournalPostingStatus::Posted,
            lines: [
                (receivable.id, refund_amount, Decimal::ZERO),
                (treasury.id, Decimal::ZERO, refund_amount),
            ]
            .into_iter()
            .map(
                |(account_id, debit_amount, credit_amount)| JournalEntryLine {
                    id: Uuid::new_v4(),
                    account_id,
                    debit_amount,
                    credit_amount,
                    currency_code: Some(payment.currency_code.clone()),
                    exchange_rate: original.exchange_rate,
                    base_debit_amount: debit_amount * original.exchange_rate,
                    base_credit_amount: credit_amount * original.exchange_rate,
                    org_unit_id: original.org_unit_id,
                    cost_center_id: None,
                    line_index: 0,
                    description: notes.clone(),
                    entity_type: Some("student".into()),
                    entity_id: Some(fee.student_id),
                },
            )
            .collect(),
            is_reversed: false,
            reversed_by: None,
            reversal_reason: None,
            created_by: ctx.user_id(),
            created_at: now,
            updated_at: now,
            updated_by: ctx.user_id(),
            org_unit_id: original.org_unit_id,
            calendar_id: original.calendar_id,
            period_id: original.period_id,
            document_type: Some("refund".into()),
            version: 1,
        };

        fee.paid_amount -= refund_amount;
        fee.balance_due += refund_amount;
        fee.status = if fee.paid_amount > Decimal::ZERO {
            FeeStatus::PartiallyPaid
        } else if fee.due_date < entry.accounting_date {
            FeeStatus::Overdue
        } else {
            FeeStatus::Pending
        };
        if let Some(n) = notes {
            fee.notes = Some(match fee.notes {
                Some(existing) => format!("{}; Refund note: {}", existing, n),
                None => format!("Refund note: {}", n),
            });
        }
        fee.updated_at = Utc::now();

        self.student_fee_repo
            .save_fee_refund(ctx, &previous, &fee, &entry)
            .await?;
        Ok(fee)
    }

    /// Split a single student fee into multiple installment schedule records
    pub async fn split_fee_into_installments(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        fee_id: Uuid,
        num_installments: u32,
        due_dates: Vec<chrono::NaiveDate>,
    ) -> Result<Vec<StudentFee>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        if num_installments < 2
            || due_dates.len() != num_installments as usize
            || due_dates.windows(2).any(|dates| dates[0] >= dates[1])
        {
            return Err(DomainError::Validation(
                "Provide strictly increasing due dates for at least two installments".into(),
            ));
        }

        let base_fee = self
            .student_fee_repo
            .find_by_id(fee_id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("Student fee {} not found", fee_id)))?;

        if base_fee.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }

        if base_fee.paid_amount > Decimal::ZERO {
            return Err(DomainError::Validation(
                "Cannot split fee that already has payments applied".into(),
            ));
        }

        if base_fee.installment_number.is_some()
            || !matches!(base_fee.status, FeeStatus::Pending | FeeStatus::Overdue)
        {
            return Err(DomainError::Validation(
                "Only open, unsplit fees can be scheduled into installments".into(),
            ));
        }
        let template = self
            .fee_template_repo
            .find_by_id(base_fee.fee_template_id)
            .await?
            .filter(|template| template.org_id == org_id)
            .ok_or_else(|| DomainError::NotFound("Fee template not found".into()))?;
        let precision = self
            .currency_repo
            .find_by_code(org_id, &template.currency_code)
            .await?
            .map_or(2, |currency| currency.decimal_places.min(28));
        let count = Decimal::from(num_installments);
        let mut allocated_net = Decimal::ZERO;
        let mut allocated_discount = Decimal::ZERO;
        let mut created_fees = Vec::new();
        let now = Utc::now();

        for (i, due_date) in due_dates.into_iter().enumerate() {
            let progress = Decimal::from((i + 1) as u32) / count;
            let last = i + 1 == num_installments as usize;
            let net_to_date = if last {
                base_fee.net_amount
            } else {
                (base_fee.net_amount * progress).round_dp(precision)
            };
            let discount_to_date = if last {
                base_fee.discount_amount
            } else {
                (base_fee.discount_amount * progress).round_dp(precision)
            };
            let installment_amount = net_to_date - allocated_net;
            let installment_discount = discount_to_date - allocated_discount;
            if installment_amount <= Decimal::ZERO {
                return Err(DomainError::Validation(
                    "Fee amount is too small for this installment count".into(),
                ));
            }
            allocated_net = net_to_date;
            allocated_discount = discount_to_date;
            let inst_fee = StudentFee {
                id: if i == 0 { base_fee.id } else { Uuid::new_v4() },
                org_id: base_fee.org_id,
                period_id: base_fee.period_id,
                student_id: base_fee.student_id,
                enrollment_id: base_fee.enrollment_id,
                fee_template_id: base_fee.fee_template_id,
                original_amount: installment_amount + installment_discount,
                discount_amount: installment_discount,
                subtotal_amount: installment_amount,
                tax_rate: base_fee.tax_rate,
                tax_amount: Decimal::ZERO,
                net_amount: installment_amount,
                paid_amount: Decimal::ZERO,
                balance_due: installment_amount,
                status: FeeStatus::Pending,
                due_date,
                discount_details: Some(serde_json::json!({"invoice_fee_id": base_fee.id})),
                installment_number: Some((i + 1) as u32),
                billing_key: if i == 0 {
                    base_fee.billing_key.clone()
                } else {
                    None
                },
                notes: Some(format!("Installment {} of {}", i + 1, num_installments)),
                created_by: ctx.user_id(),
                created_at: now,
                updated_at: now,
            };
            created_fees.push(inst_fee);
        }

        self.student_fee_repo
            .save_fee_installments(ctx, &base_fee, &created_fees)
            .await?;
        Ok(created_fees)
    }

    /// Create discount template
    pub async fn create_discount_template(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        code: Option<String>,
        name: String,
        name_ar: Option<String>,
        discount_type: orbis_domain::entities::discount_template::DiscountType,
        value: Decimal,
        eligibility_rules: Option<serde_json::Value>,
        is_approval_required: bool,
        is_auto_apply: bool,
        is_stackable: bool,
        priority: u32,
    ) -> Result<DiscountTemplate, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        let now = Utc::now();
        let tmpl_id = Uuid::new_v4();

        let tmpl = DiscountTemplate {
            id: tmpl_id,
            org_id,
            code: code.unwrap_or_else(|| {
                format!(
                    "DISC-{}",
                    tmpl_id.to_string().chars().take(6).collect::<String>()
                )
            }),
            name,
            name_ar,
            discount_type,
            value,
            eligibility_rules,
            is_approval_required,
            is_auto_apply,
            is_stackable,
            priority,
            is_active: true,
            created_at: now,
            updated_at: now,
        };

        self.discount_template_repo.save(ctx, &tmpl).await?;

        Ok(tmpl)
    }

    /// List discount templates
    pub async fn list_discount_templates(
        &self,
        org_id: Uuid,
    ) -> Result<Vec<DiscountTemplate>, DomainError> {
        self.discount_template_repo.find_by_org(org_id).await
    }

    /// Delete discount template
    pub async fn delete_discount_template(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        let tmpl = self
            .discount_template_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("Discount template {} not found", id)))?;

        if tmpl.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }

        self.discount_template_repo.delete(ctx, &tmpl).await?;

        Ok(())
    }

    /// Cancel or delete a student fee safely.
    /// If a posted invoice journal exists, performs an immutable reversal (preserving the audit trail).
    pub async fn delete_student_fee(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        let fee = self
            .student_fee_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("Student fee {} not found", id)))?;

        if fee.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }

        if fee.paid_amount > Decimal::ZERO {
            return Err(DomainError::Validation(
                "Cannot cancel or delete fee with applied payments. Refund or reverse payments first.".into(),
            ));
        }
        if fee.status == FeeStatus::Cancelled {
            return Err(DomainError::Validation("Fee is already cancelled".into()));
        }
        if fee.installment_number.is_some() {
            return Err(DomainError::Validation(
                "A fee that is part of an installment schedule cannot be cancelled directly".into(),
            ));
        }

        let invoice_journals = self
            .journal_repo
            .find_by_source(org_id, "student_fee_invoice", fee.id)
            .await?;
        if let Some(orig) = invoice_journals
            .into_iter()
            .find(|entry| !entry.is_reversed)
        {
            let now = Utc::now();
            let rev_id = Uuid::new_v4();
            let reason = "Student fee cancelled";
            let reversed_lines: Vec<JournalEntryLine> = orig
                .lines
                .iter()
                .map(|line| JournalEntryLine {
                    id: Uuid::new_v4(),
                    account_id: line.account_id,
                    debit_amount: line.credit_amount,
                    credit_amount: line.debit_amount,
                    currency_code: line.currency_code.clone(),
                    exchange_rate: line.exchange_rate,
                    base_debit_amount: line.base_credit_amount,
                    base_credit_amount: line.base_debit_amount,
                    org_unit_id: line.org_unit_id,
                    cost_center_id: line.cost_center_id,
                    line_index: line.line_index,
                    description: Some(format!(
                        "Reversal: {}",
                        line.description.clone().unwrap_or_default()
                    )),
                    entity_type: line.entity_type.clone(),
                    entity_id: line.entity_id,
                })
                .collect();
            let reversal_entry = JournalEntry {
                id: rev_id,
                org_id,
                reference_number: format!("REV-{}", orig.reference_number),
                accounting_date: self.current_financial_date(org_id).await?,
                amount: orig.amount,
                currency_code: orig.currency_code.clone(),
                exchange_rate: orig.exchange_rate,
                base_amount: orig.base_amount,
                debit_account_id: orig.credit_account_id,
                credit_account_id: orig.debit_account_id,
                description: format!("Reversal of {}: {}", orig.reference_number, reason),
                description_ar: orig
                    .description_ar
                    .as_ref()
                    .map(|ar| format!("عكس القيد: {ar}")),
                source_type: "journal_reversal".into(),
                source_id: Some(orig.id),
                status: JournalPostingStatus::Posted,
                lines: reversed_lines,
                is_reversed: false,
                reversed_by: None,
                reversal_reason: None,
                created_by: ctx.user_id(),
                created_at: now,
                updated_at: now,
                updated_by: ctx.user_id(),
                org_unit_id: orig.org_unit_id,
                calendar_id: orig.calendar_id,
                period_id: orig.period_id,
                document_type: Some("reversal".into()),
                version: 1,
            };

            let mut cancelled = fee.clone();
            cancelled.status = FeeStatus::Cancelled;
            cancelled.balance_due = Decimal::ZERO;
            cancelled.billing_key = None;
            cancelled.updated_at = now;

            self.student_fee_repo
                .save_fee_cancellation(
                    ctx,
                    &fee,
                    &cancelled,
                    &reversal_entry,
                    Some(orig.id),
                    reason,
                )
                .await?;
        } else {
            self.student_fee_repo.delete_fee_posting(ctx, &fee).await?;
        }

        Ok(())
    }

    /// Delete payment record
    pub async fn delete_payment(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::ProcessPayment)
            .await?;

        let payment = self
            .payment_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("Payment {} not found", id)))?;

        if payment.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }

        if payment.journal_entry_id.is_some() {
            return Err(DomainError::Validation(
                "Correct the posted receipt instead of deleting it".into(),
            ));
        }

        self.validate_cashier_posting_accounts(ctx, org_id, [payment.account_id])
            .await?;

        if matches!(
            payment.method,
            PaymentMethod::CreditCard | PaymentMethod::Mada | PaymentMethod::ApplePay
        ) {
            return Err(DomainError::Validation(
                "Electronic payments require a gateway refund".into(),
            ));
        }
        let fee_updates = if let Some(fee_id) = payment.fee_id {
            let fee = self
                .student_fee_repo
                .find_by_id(fee_id)
                .await?
                .filter(|fee| fee.org_id == org_id)
                .ok_or_else(|| DomainError::NotFound("Payment fee not found".into()))?;
            if fee.paid_amount < payment.amount {
                return Err(DomainError::Validation(
                    "Payment amount exceeds the recorded paid balance".into(),
                ));
            }
            let mut updated = fee.clone();
            updated.paid_amount -= payment.amount;
            updated.balance_due = (updated.net_amount - updated.paid_amount).max(Decimal::ZERO);
            updated.status = if updated.paid_amount == Decimal::ZERO {
                FeeStatus::Pending
            } else {
                FeeStatus::PartiallyPaid
            };
            updated.updated_at = Utc::now();
            vec![(fee, updated)]
        } else if let Some(journal_id) = payment.journal_entry_id {
            if let Some(entry) = self.journal_repo.find_by_id(journal_id).await? {
                let credit_lines: Vec<(Uuid, Decimal)> = entry
                    .lines
                    .iter()
                    .filter(|line| line.credit_amount > Decimal::ZERO)
                    .map(|line| (line.account_id, line.credit_amount))
                    .collect();
                self.reverse_student_fees_lifo(org_id, &credit_lines, &payment.currency_code)
                    .await?
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };
        self.payment_repo
            .delete_payment_posting(ctx, &payment, &fee_updates)
            .await?;

        Ok(())
    }

    /// Delete journal entry
    pub async fn delete_journal_entry(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        let entry = self
            .journal_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("Journal entry {} not found", id)))?;

        if entry.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }

        if matches!(
            entry.source_type.as_str(),
            "student_payment"
                | "payment"
                | "account_receipt"
                | "student_fee_invoice"
                | "student_fee_refund"
                | "receipt_correction"
                | "reversal"
        ) || entry.is_reversed
            || entry.status != JournalPostingStatus::Draft
        {
            return Err(DomainError::Validation(
                "This journal entry must be managed through its source or reversal history".into(),
            ));
        }
        self.validate_cashier_posting_accounts(
            ctx,
            org_id,
            entry
                .lines
                .iter()
                .map(|line| line.account_id)
                .chain([entry.debit_account_id, entry.credit_account_id]),
        )
        .await?;
        self.journal_repo.delete(ctx, &entry).await?;

        Ok(())
    }

    /// Resolve canonical account from the Chart of Accounts tree
    pub async fn resolve_default_account(
        &self,
        org_id: Uuid,
        purpose: AccountPurpose,
    ) -> Result<Account, DomainError> {
        let accounts = self.account_repo.find_by_org(org_id).await?;
        resolve_default_account_from_accounts(&accounts, purpose)
            .cloned()
            .ok_or_else(|| {
                DomainError::NotFound(format!(
                    "No matching account found in Chart of Accounts for purpose '{:?}'",
                    purpose
                ))
            })
    }

    pub async fn resolve_default_account_for_currency(
        &self,
        org_id: Uuid,
        purpose: AccountPurpose,
        currency_code: &str,
    ) -> Result<Account, DomainError> {
        let accounts = self.account_repo.find_by_org(org_id).await?;
        let currency_accounts: Vec<Account> = accounts
            .iter()
            .filter(|a| {
                a.currency_code
                    .as_deref()
                    .is_some_and(|c| c.eq_ignore_ascii_case(currency_code))
            })
            .cloned()
            .collect();
        if let Some(matched) = resolve_default_account_from_accounts(&currency_accounts, purpose) {
            return Ok(matched.clone());
        }
        resolve_default_account_from_accounts(&accounts, purpose)
            .cloned()
            .ok_or_else(|| {
                DomainError::NotFound(format!(
                    "No matching account found in Chart of Accounts for purpose '{:?}' and currency '{}'",
                    purpose, currency_code
                ))
            })
    }

    pub async fn fixed_finance_account_ids(
        &self,
        org_id: Uuid,
    ) -> Result<HashSet<Uuid>, DomainError> {
        let accounts = self.account_repo.find_by_org(org_id).await?;
        Ok(AccountPurpose::ALL
            .iter()
            .filter_map(|purpose| {
                resolve_default_account_from_accounts(&accounts, *purpose).map(|account| account.id)
            })
            .collect())
    }

    pub async fn create_manual_journal_entry(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        mut entry: JournalEntry,
    ) -> Result<JournalEntry, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        if entry.org_id != org_id || entry.lines.is_empty() {
            return Err(DomainError::Validation(
                "A manual journal entry must belong to the organization and contain lines".into(),
            ));
        }

        self.resolve_and_validate_transaction_date(
            ctx,
            org_id,
            Some(entry.accounting_date),
            Utc::now(),
        )
        .await?;

        let settings = self.policy_repo.get_settings(org_id).await?;
        let assignment = assigned_cash_account(&settings.finance, ctx);
        let mut total_debit = Decimal::ZERO;
        let mut total_credit = Decimal::ZERO;
        for line in &entry.lines {
            if line.debit_amount < Decimal::ZERO
                || line.credit_amount < Decimal::ZERO
                || (line.debit_amount > Decimal::ZERO && line.credit_amount > Decimal::ZERO)
            {
                return Err(DomainError::Validation(
                    "Each journal line must contain one non-negative debit or credit amount".into(),
                ));
            }

            let account = self
                .account_repo
                .find_by_id(line.account_id)
                .await?
                .ok_or_else(|| {
                    DomainError::Validation(format!(
                        "Journal account {} was not found",
                        line.account_id
                    ))
                })?;
            if account.org_id != org_id
                || !account.is_active
                || !account_accepts_currency(
                    &account,
                    line.currency_code
                        .as_deref()
                        .unwrap_or(&entry.currency_code),
                )
            {
                return Err(DomainError::Validation(
                    "Journal accounts must be active, belong to the same organization, and accept the line currency".into(),
                ));
            }

            validate_cashier_account(&account, assignment)?;
            total_debit += line.debit_amount;
            total_credit += line.credit_amount;
        }

        if total_debit <= Decimal::ZERO || total_debit != total_credit {
            return Err(DomainError::Validation(
                "Journal entry debits and credits must be equal and greater than zero".into(),
            ));
        }
        if entry.amount != total_debit {
            return Err(DomainError::Validation(
                "Journal entry amount must equal its total debit".into(),
            ));
        }
        if !entry.lines.iter().any(|line| {
            line.account_id == entry.debit_account_id && line.debit_amount > Decimal::ZERO
        }) || !entry.lines.iter().any(|line| {
            line.account_id == entry.credit_account_id && line.credit_amount > Decimal::ZERO
        }) {
            return Err(DomainError::Validation(
                "Journal debit and credit account ids must match their entry lines".into(),
            ));
        }

        let settings = self.policy_repo.get_settings(org_id).await?;
        entry.exchange_rate = self
            .rate_to_base(
                org_id,
                &entry.currency_code,
                &settings.finance.currency,
                entry.accounting_date,
            )
            .await?;
        entry.base_amount = entry.amount * entry.exchange_rate;

        entry.validate_balance().map_err(DomainError::Validation)?;
        self.journal_repo.save(ctx, &entry).await?;
        Ok(entry)
    }

    /// Process a disbursement voucher (سند صرف)
    pub async fn process_disbursement(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        input: DisbursementInput,
    ) -> Result<JournalEntry, DomainError> {
        self.post_disbursement(ctx, org_id, input, None).await
    }

    async fn post_disbursement(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        input: DisbursementInput,
        payroll: Option<PayrollSettlement>,
    ) -> Result<JournalEntry, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        if input.amount <= Decimal::ZERO {
            return Err(DomainError::Validation(
                "Disbursement amount must be greater than zero".into(),
            ));
        }

        let now = Utc::now();
        let (accounting_date, _) = self
            .resolve_and_validate_transaction_date(ctx, org_id, input.voucher_date, now)
            .await?;
        let journal_entry_id = payroll
            .as_ref()
            .map_or_else(Uuid::new_v4, |settlement| settlement.voucher_id);

        // 1. Fetch treasury (credit) and beneficiary (debit) accounts
        let treasury = self
            .account_repo
            .find_by_id(input.treasury_account_id)
            .await?
            .ok_or_else(|| {
                DomainError::NotFound(format!(
                    "Treasury account {} not found",
                    input.treasury_account_id
                ))
            })?;
        if !is_cash_or_bank_treasury(&treasury, org_id) {
            return Err(DomainError::Validation(
                "Disbursement source must be an active cash or bank treasury account".into(),
            ));
        }
        validate_treasury_method(&treasury, input.payment_method)?;
        let settings = self.policy_repo.get_settings(org_id).await?;
        validate_cashier_account(&treasury, assigned_cash_account(&settings.finance, ctx))?;
        let beneficiary = self
            .account_repo
            .find_by_id(input.beneficiary_account_id)
            .await?
            .ok_or_else(|| {
                DomainError::NotFound(format!(
                    "Beneficiary account {} not found",
                    input.beneficiary_account_id
                ))
            })?;

        if treasury.org_id != org_id || beneficiary.org_id != org_id {
            return Err(DomainError::Unauthorized(
                "Organization mismatch for accounts".into(),
            ));
        }
        validate_cashier_account(&beneficiary, assigned_cash_account(&settings.finance, ctx))?;
        if !beneficiary.is_active {
            return Err(DomainError::Validation(
                "Disbursement beneficiary account must be active".into(),
            ));
        }
        if treasury.id == beneficiary.id {
            return Err(DomainError::Validation(
                "Disbursement treasury and beneficiary accounts must be different".into(),
            ));
        }

        let currency = input
            .currency_code
            .unwrap_or_else(|| resolve_account_currency(&treasury, &settings.finance.currency));
        if !account_accepts_currency(&treasury, &currency)
            || !account_accepts_currency(&beneficiary, &currency)
        {
            return Err(DomainError::Validation(
                "Disbursement accounts must accept the voucher currency".into(),
            ));
        }

        let exchange_rate = self
            .rate_to_base(
                org_id,
                &currency,
                &settings.finance.currency,
                accounting_date,
            )
            .await?;

        // 2. Multi-line balanced entry
        let mut lines = vec![JournalEntryLine {
            id: Uuid::new_v4(),
            account_id: input.beneficiary_account_id,
            debit_amount: input.amount,
            credit_amount: Decimal::ZERO,
            currency_code: Some(currency.clone()),
            exchange_rate,
            base_debit_amount: input.amount * exchange_rate,
            base_credit_amount: Decimal::ZERO,
            org_unit_id: input.org_unit_id,
            cost_center_id: input.cost_center_id,
            line_index: 1,
            description: input
                .notes
                .clone()
                .or_else(|| Some("Disbursement - Beneficiary / Expense".into())),
            entity_type: input.beneficiary_type.clone(),
            entity_id: input.beneficiary_id,
        }];
        let mut amount = input.amount;
        for line in input.additional_lines {
            if line.amount <= Decimal::ZERO || line.beneficiary_account_id == treasury.id {
                return Err(DomainError::Validation("Invalid disbursement line".into()));
            }
            let account = self
                .get_account(org_id, line.beneficiary_account_id)
                .await?
                .ok_or_else(|| {
                    DomainError::NotFound("Disbursement beneficiary account not found".into())
                })?;
            if !account.is_active || !account_accepts_currency(&account, &currency) {
                return Err(DomainError::Validation(
                    "Disbursement requires active beneficiaries in the voucher currency".into(),
                ));
            }
            validate_cashier_account(&account, assigned_cash_account(&settings.finance, ctx))?;
            amount = amount
                .checked_add(line.amount)
                .ok_or_else(|| DomainError::Validation("Disbursement total is too large".into()))?;
            lines.push(JournalEntryLine {
                id: Uuid::new_v4(),
                account_id: account.id,
                debit_amount: line.amount,
                credit_amount: Decimal::ZERO,
                currency_code: Some(currency.clone()),
                exchange_rate,
                base_debit_amount: line.amount * exchange_rate,
                base_credit_amount: Decimal::ZERO,
                org_unit_id: input.org_unit_id,
                cost_center_id: line.cost_center_id.or(input.cost_center_id),
                line_index: 0,
                description: line.notes,
                entity_type: None,
                entity_id: None,
            });
        }
        if let Some(settlement) = &payroll {
            lines = settlement
                .employee_amounts
                .iter()
                .map(|(employee_id, account_id, debit_amount)| JournalEntryLine {
                    id: Uuid::new_v4(),
                    account_id: *account_id,
                    debit_amount: *debit_amount,
                    credit_amount: Decimal::ZERO,
                    currency_code: Some(currency.clone()),
                    exchange_rate,
                    base_debit_amount: *debit_amount * exchange_rate,
                    base_credit_amount: Decimal::ZERO,
                    org_unit_id: None,
                    cost_center_id: None,
                    line_index: 0,
                    description: input.notes.clone(),
                    entity_type: Some("employee".into()),
                    entity_id: Some(*employee_id),
                })
                .collect();
        }
        lines.push(JournalEntryLine {
            id: Uuid::new_v4(),
            account_id: input.treasury_account_id,
            debit_amount: Decimal::ZERO,
            credit_amount: amount,
            currency_code: Some(currency.clone()),
            exchange_rate,
            base_debit_amount: Decimal::ZERO,
            base_credit_amount: amount * exchange_rate,
            org_unit_id: None,
            cost_center_id: None,
            line_index: 0,
            description: Some("Disbursement - Treasury / Cashbox".into()),
            entity_type: Some("treasury".into()),
            entity_id: Some(input.treasury_account_id),
        });

        let ref_num = input.reference.unwrap_or_else(|| {
            format!(
                "DISB-{}",
                journal_entry_id
                    .to_string()
                    .chars()
                    .take(8)
                    .collect::<String>()
            )
        });

        let entry = JournalEntry {
            id: journal_entry_id,
            org_id,
            reference_number: ref_num,
            accounting_date,
            amount,
            currency_code: currency,
            exchange_rate,
            base_amount: amount * exchange_rate,
            debit_account_id: input.beneficiary_account_id,
            credit_account_id: input.treasury_account_id,
            description: input
                .notes
                .clone()
                .unwrap_or_else(|| format!("Disbursement to {}", beneficiary.name)),
            description_ar: Some(input.notes.unwrap_or_else(|| {
                format!(
                    "سند صرف إلى {}",
                    beneficiary.name_ar.unwrap_or(beneficiary.name)
                )
            })),
            source_type: "disbursement_voucher".into(),
            source_id: Some(payroll.map_or(journal_entry_id, |settlement| settlement.accrual_id)),
            status: JournalPostingStatus::Posted,
            lines,
            is_reversed: false,
            reversed_by: None,
            reversal_reason: None,
            created_by: ctx.user_id(),
            created_at: now,
            updated_at: now,
            updated_by: ctx.user_id(),
            org_unit_id: input.org_unit_id,
            calendar_id: self
                .validate_and_resolve_calendar(org_id, accounting_date)
                .await?,
            period_id: None,
            document_type: Some("disbursement".into()),
            version: 1,
        };

        if let Err(e) = entry.validate_balance() {
            return Err(DomainError::Validation(e));
        }

        self.journal_repo.save(ctx, &entry).await?;

        Ok(entry)
    }

    /// Settle electronic gateway payout to bank account (تسوية مبالغ بوابة الدفع)
    pub async fn settle_gateway_payout(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        input: SettleGatewayPayoutInput,
    ) -> Result<JournalEntry, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        if input.gross_amount <= Decimal::ZERO
            || input.net_amount < Decimal::ZERO
            || input.fee_amount < Decimal::ZERO
        {
            return Err(DomainError::Validation(
                "Settlement must have a positive gross amount and nonnegative net and fees".into(),
            ));
        }

        if input.net_amount.checked_add(input.fee_amount) != Some(input.gross_amount) {
            return Err(DomainError::Validation(format!(
                "Net amount ({}) + Fee amount ({}) != Gross amount ({})",
                input.net_amount, input.fee_amount, input.gross_amount
            )));
        }

        let now = Utc::now();
        let (accounting_date, _) = self
            .resolve_and_validate_transaction_date(ctx, org_id, input.accounting_date, now)
            .await?;
        let journal_entry_id = Uuid::new_v4();

        let bank = self
            .account_repo
            .find_by_id(input.bank_account_id)
            .await?
            .ok_or_else(|| {
                DomainError::NotFound(format!("Bank account {} not found", input.bank_account_id))
            })?;

        if !is_cash_or_bank_treasury(&bank, org_id)
            || treasury_kind(&bank) != Some(TreasuryKind::Bank)
        {
            return Err(DomainError::Validation(
                "Gateway settlements require an active organization bank account".into(),
            ));
        }

        let settings = self.policy_repo.get_settings(org_id).await?;
        let bank_currency = resolve_account_currency(&bank, &settings.finance.currency);
        let clearing = if let Some(id) = input.clearing_account_id {
            self.get_account(org_id, id)
                .await?
                .filter(|account| {
                    is_gateway_clearing_account(account)
                        && is_receivable_account(account, org_id, &bank_currency)
                })
                .ok_or_else(|| {
                    DomainError::Validation(
                        "Select an active online payment clearing account in the bank currency"
                            .into(),
                    )
                })?
        } else {
            self.gateway_clearing_account(org_id, &bank_currency)
                .await?
        };
        let exchange_rate = self
            .rate_to_base(
                org_id,
                &bank_currency,
                &settings.finance.currency,
                accounting_date,
            )
            .await?;

        let mut lines = vec![
            // Dr Bank Account (Net received)
            JournalEntryLine {
                id: Uuid::new_v4(),
                account_id: bank.id,
                debit_amount: input.net_amount,
                credit_amount: Decimal::ZERO,
                currency_code: Some(bank_currency.clone()),
                exchange_rate,
                base_debit_amount: input.net_amount * exchange_rate,
                base_credit_amount: Decimal::ZERO,
                org_unit_id: None,
                cost_center_id: None,
                line_index: 1,
                description: Some(format!(
                    "Gateway settlement deposit: {}",
                    input.payout_reference
                )),
                entity_type: Some("bank".into()),
                entity_id: Some(bank.id),
            },
        ];

        // Dr Fee Account if any
        if input.fee_amount > Decimal::ZERO {
            let fee_acct = self
                .resolve_default_account(org_id, AccountPurpose::BankGatewayFeesExpense)
                .await?;
            if !account_accepts_currency(&fee_acct, &bank_currency) {
                return Err(DomainError::Validation(
                    "Gateway fee account must accept the bank currency".into(),
                ));
            }
            lines.push(JournalEntryLine {
                id: Uuid::new_v4(),
                account_id: fee_acct.id,
                debit_amount: input.fee_amount,
                credit_amount: Decimal::ZERO,
                currency_code: Some(bank_currency.clone()),
                exchange_rate,
                base_debit_amount: input.fee_amount * exchange_rate,
                base_credit_amount: Decimal::ZERO,
                org_unit_id: None,
                cost_center_id: None,
                line_index: 2,
                description: Some(format!(
                    "Gateway processing commission: {}",
                    input.payout_reference
                )),
                entity_type: Some("gateway".into()),
                entity_id: None,
            });
        }

        // Cr Electronic Gateway Clearing Account (Gross collected)
        lines.push(JournalEntryLine {
            id: Uuid::new_v4(),
            account_id: clearing.id,
            debit_amount: Decimal::ZERO,
            credit_amount: input.gross_amount,
            currency_code: Some(bank_currency.clone()),
            exchange_rate,
            base_debit_amount: Decimal::ZERO,
            base_credit_amount: input.gross_amount * exchange_rate,
            org_unit_id: None,
            cost_center_id: None,
            line_index: 3,
            description: Some(format!(
                "Electronic clearing settlement: {}",
                input.payout_reference
            )),
            entity_type: Some("gateway_clearing".into()),
            entity_id: Some(clearing.id),
        });

        self.validate_cashier_posting_accounts(
            ctx,
            org_id,
            lines.iter().map(|line| line.account_id),
        )
        .await?;

        let entry = JournalEntry {
            id: journal_entry_id,
            org_id,
            reference_number: format!("PAYOUT-{}", input.payout_reference),
            accounting_date,
            amount: input.gross_amount,
            currency_code: bank_currency,
            exchange_rate,
            base_amount: input.gross_amount * exchange_rate,
            debit_account_id: bank.id,
            credit_account_id: clearing.id,
            description: format!(
                "Payment Gateway Payout Settlement: {}",
                input.payout_reference
            ),
            description_ar: Some(format!(
                "تسوية وإيداع مبالغ بوابة الدفع: {}",
                input.payout_reference
            )),
            source_type: "gateway_settlement".into(),
            source_id: Some(journal_entry_id),
            status: JournalPostingStatus::Posted,
            lines,
            is_reversed: false,
            reversed_by: None,
            reversal_reason: None,
            created_by: ctx.user_id(),
            created_at: now,
            updated_at: now,
            updated_by: ctx.user_id(),
            org_unit_id: None,
            calendar_id: None,
            period_id: None,
            document_type: Some("gateway_settlement".into()),
            version: 1,
        };

        if let Err(e) = entry.validate_balance() {
            return Err(DomainError::Validation(e));
        }

        self.journal_repo.save(ctx, &entry).await?;

        Ok(entry)
    }

    pub async fn preview_payroll(
        &self,
        ctx: &RequestContext,
        payroll_period: &str,
    ) -> Result<Vec<PayrollItemInput>, DomainError> {
        if ctx.org_unit_path.is_some() {
            return Err(DomainError::Forbidden(
                "Payroll requires organization-wide finance access".into(),
            ));
        }
        self.permission_checker
            .check(ctx, Permission::FinanceRead)
            .await?;
        let month = parse_payroll_month(payroll_period)?;
        let next_month = month
            .checked_add_months(chrono::Months::new(1))
            .ok_or_else(|| DomainError::Validation("Invalid payroll period".into()))?;
        let repo = self
            .employee_repo
            .as_ref()
            .ok_or_else(|| DomainError::Internal("Employee repository is unavailable".into()))?;
        let mut items = Vec::new();
        let mut offset = 0;
        loop {
            let page = repo
                .list(
                    ctx.tenant_id,
                    EmployeeFilter {
                        status: Some("active".into()),
                        limit: Some(100),
                        offset: Some(offset),
                        ..Default::default()
                    },
                )
                .await?;
            if page.items.is_empty() {
                break;
            }
            offset += page.items.len() as u64;
            for detail in page.items {
                let employee = detail.employee;
                if employee.hire_date >= next_month || employee.is_deleted {
                    continue;
                }
                let Some(compensation) = &employee.compensation else {
                    continue;
                };
                compensation.validate().map_err(DomainError::Validation)?;
                let allowances = compensation.allowances();
                if compensation.basic_salary + allowances == Decimal::ZERO {
                    continue;
                }
                items.push(PayrollItemInput {
                    employee_id: employee.id,
                    employee_name: detail
                        .person
                        .full_name_ar()
                        .unwrap_or_else(|| detail.person.full_name()),
                    is_academic: employee.is_teacher(),
                    base_salary: compensation.basic_salary,
                    allowances,
                    deductions: Decimal::ZERO,
                    other_withholdings: compensation.other_deductions,
                    gosi_deduction: compensation.gosi_deduction,
                    net_salary: compensation.net_salary(),
                });
            }
            if offset >= page.total_count {
                break;
            }
        }
        Ok(items)
    }

    async fn payroll_withholdings_account(
        &self,
        ctx: &RequestContext,
        payable: &Account,
    ) -> Result<Account, DomainError> {
        let code = "210205";
        let matches = |account: &Account| {
            account.org_id == ctx.tenant_id
                && account.is_active
                && account.account_type == AccountType::Liability
                && account.entity_id.is_none()
                && payable
                    .currency_code
                    .as_deref()
                    .is_none_or(|c| account_accepts_currency(account, c))
        };
        if let Some(account) = self.account_repo.find_by_code(ctx.tenant_id, code).await? {
            return if matches(&account) {
                Ok(account)
            } else {
                Err(DomainError::Validation(
                    "Payroll withholdings account is unavailable".into(),
                ))
            };
        }
        let now = Utc::now();
        let account = Account {
            id: finance_record_id(
                b"orbis/payroll/withholdings-account",
                &[ctx.tenant_id.as_bytes()],
                Vec::new(),
            ),
            org_id: ctx.tenant_id,
            code: code.into(),
            name: "Other payroll withholdings payable".into(),
            name_ar: Some("استقطاعات الرواتب الأخرى المستحقة".into()),
            account_type: AccountType::Liability,
            sub_type: None,
            parent_id: payable.parent_id,
            path: format!("/{code}/"),
            depth: payable.depth,
            currency_code: payable.currency_code.clone(),
            allow_multi_currency: payable.allow_multi_currency,
            org_unit_id: payable.org_unit_id,
            entity_type: None,
            entity_id: None,
            is_control_account: false,
            is_system_account: false,
            is_active: true,
            balances: serde_json::json!({}),
            created_by: ctx.user_id(),
            updated_by: ctx.user_id(),
            version: 1,
            created_at: now,
            updated_at: now,
        };
        if let Err(error) = self.account_repo.save(ctx, &account).await {
            return self
                .account_repo
                .find_by_code(ctx.tenant_id, code)
                .await?
                .filter(matches)
                .ok_or(error);
        }
        Ok(account)
    }

    /// Post monthly employee payroll journal entry (مسير استحقاق الرواتب والأجور)
    pub async fn post_payroll_journal(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        input: PostPayrollInput,
    ) -> Result<JournalEntry, DomainError> {
        if ctx.org_unit_path.is_some() {
            return Err(DomainError::Forbidden(
                "Payroll requires organization-wide finance access".into(),
            ));
        }
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        parse_payroll_month(&input.payroll_period)?;

        if input.items.is_empty() {
            return Err(DomainError::Validation(
                "Payroll must contain at least one employee item".into(),
            ));
        }

        let mut employees = HashSet::new();
        for item in &input.items {
            if !employees.insert(item.employee_id) {
                return Err(DomainError::Validation(format!(
                    "Employee {} appears more than once in the payroll",
                    item.employee_id
                )));
            }
            if let Some(repo) = &self.employee_repo {
                repo.find_by_id(item.employee_id)
                    .await?
                    .filter(|employee| employee.org_id == org_id && !employee.is_deleted)
                    .ok_or_else(|| DomainError::NotFound("Payroll employee not found".into()))?;
            }
            if [
                item.base_salary,
                item.allowances,
                item.gosi_deduction,
                item.deductions,
                item.other_withholdings,
                item.net_salary,
            ]
            .iter()
            .any(|amount| *amount < Decimal::ZERO)
                || item.base_salary + item.allowances
                    != item.net_salary
                        + item.gosi_deduction
                        + item.deductions
                        + item.other_withholdings
            {
                return Err(DomainError::Validation(format!(
                    "Payroll amounts are invalid or do not balance for employee {}",
                    item.employee_id
                )));
            }
        }

        self.resolve_and_validate_transaction_date(
            ctx,
            org_id,
            Some(input.accounting_date),
            Utc::now(),
        )
        .await?;

        let now = Utc::now();
        let payroll_reference = format!("PAYROLL-{}", input.payroll_period);
        let existing = self.journal_repo.find_by_org(org_id).await?;
        let related = existing.iter().filter(|entry| {
            entry.source_type == "payroll_accrual"
                && entry.reference_number == payroll_reference
                && entry.status != JournalPostingStatus::Draft
        });
        if related
            .clone()
            .any(|entry| !entry.is_reversed && entry.status != JournalPostingStatus::Reversed)
        {
            return Err(DomainError::Conflict(
                "Payroll accrual has already been posted for this period".into(),
            ));
        }
        let journal_entry_id = finance_record_id(
            b"orbis/payroll/accrual",
            &[org_id.as_bytes(), input.payroll_period.as_bytes()],
            related.map(|entry| entry.id).collect(),
        );

        let academic_expense = self
            .resolve_default_account(org_id, AccountPurpose::AcademicSalariesExpense)
            .await?;
        let admin_expense = self
            .resolve_default_account(org_id, AccountPurpose::AdminSalariesExpense)
            .await?;
        let salaries_payable = self
            .resolve_default_account(org_id, AccountPurpose::SalariesPayable)
            .await?;
        let gosi_payable = if input
            .items
            .iter()
            .any(|item| item.gosi_deduction > Decimal::ZERO)
        {
            Some(
                self.resolve_default_account(org_id, AccountPurpose::SocialInsuranceGosiPayable)
                    .await?,
            )
        } else {
            None
        };
        let advance_receivable = if input
            .items
            .iter()
            .any(|item| item.deductions > Decimal::ZERO)
        {
            Some(
                self.resolve_default_account(org_id, AccountPurpose::EmployeeAdvance)
                    .await?,
            )
        } else {
            None
        };
        let withholdings = if input
            .items
            .iter()
            .any(|item| item.other_withholdings > Decimal::ZERO)
        {
            Some(
                self.payroll_withholdings_account(ctx, &salaries_payable)
                    .await?,
            )
        } else {
            None
        };
        let settings = self.policy_repo.get_settings(org_id).await?;
        let currency = &resolve_account_currency(&academic_expense, &settings.finance.currency);
        if [&admin_expense, &salaries_payable]
            .into_iter()
            .chain(gosi_payable.iter())
            .chain(advance_receivable.iter())
            .chain(withholdings.iter())
            .any(|account| !account_accepts_currency(account, currency))
        {
            return Err(DomainError::Validation(
                "Payroll posting accounts must accept the payroll currency".into(),
            ));
        }
        let exchange_rate = self
            .rate_to_base(
                org_id,
                currency,
                &settings.finance.currency,
                input.accounting_date,
            )
            .await?;

        let mut lines = Vec::new();
        let mut total_gross = Decimal::ZERO;

        for item in &input.items {
            let gross = item.base_salary + item.allowances;
            total_gross += gross;

            // Dr Salaries Expense
            let expense_acct = if item.is_academic {
                &academic_expense
            } else {
                &admin_expense
            };
            lines.push(JournalEntryLine {
                id: Uuid::new_v4(),
                account_id: expense_acct.id,
                debit_amount: gross,
                credit_amount: Decimal::ZERO,
                currency_code: Some(currency.to_string()),
                exchange_rate,
                base_debit_amount: gross * exchange_rate,
                base_credit_amount: Decimal::ZERO,
                org_unit_id: None,
                cost_center_id: None,
                line_index: 0,
                description: Some(format!(
                    "Salary: {} ({})",
                    item.employee_name, input.payroll_period
                )),
                entity_type: Some("employee".into()),
                entity_id: Some(item.employee_id),
            });

            // Cr GOSI deduction if any
            if let Some(account) = gosi_payable
                .as_ref()
                .filter(|_| item.gosi_deduction > Decimal::ZERO)
            {
                lines.push(JournalEntryLine {
                    id: Uuid::new_v4(),
                    account_id: account.id,
                    debit_amount: Decimal::ZERO,
                    credit_amount: item.gosi_deduction,
                    currency_code: Some(currency.to_string()),
                    exchange_rate,
                    base_debit_amount: Decimal::ZERO,
                    base_credit_amount: item.gosi_deduction * exchange_rate,
                    org_unit_id: None,
                    cost_center_id: None,
                    line_index: 0,
                    description: Some(format!(
                        "GOSI Social Security deduction: {}",
                        item.employee_name
                    )),
                    entity_type: Some("employee".into()),
                    entity_id: Some(item.employee_id),
                });
            }

            // Cr Advance recovery if any
            if let Some(account) = advance_receivable
                .as_ref()
                .filter(|_| item.deductions > Decimal::ZERO)
            {
                lines.push(JournalEntryLine {
                    id: Uuid::new_v4(),
                    account_id: account.id,
                    debit_amount: Decimal::ZERO,
                    credit_amount: item.deductions,
                    currency_code: Some(currency.to_string()),
                    exchange_rate,
                    base_debit_amount: Decimal::ZERO,
                    base_credit_amount: item.deductions * exchange_rate,
                    org_unit_id: None,
                    cost_center_id: None,
                    line_index: 0,
                    description: Some(format!(
                        "Salary loan / advance deduction: {}",
                        item.employee_name
                    )),
                    entity_type: Some("employee".into()),
                    entity_id: Some(item.employee_id),
                });
            }

            if let Some(account) = withholdings
                .as_ref()
                .filter(|_| item.other_withholdings > Decimal::ZERO)
            {
                lines.push(JournalEntryLine {
                    id: Uuid::new_v4(),
                    account_id: account.id,
                    debit_amount: Decimal::ZERO,
                    credit_amount: item.other_withholdings,
                    currency_code: Some(currency.to_string()),
                    exchange_rate,
                    base_debit_amount: Decimal::ZERO,
                    base_credit_amount: item.other_withholdings * exchange_rate,
                    org_unit_id: None,
                    cost_center_id: None,
                    line_index: 0,
                    description: Some(format!(
                        "Other payroll withholdings: {}",
                        item.employee_name
                    )),
                    entity_type: Some("employee".into()),
                    entity_id: Some(item.employee_id),
                });
            }

            // Cr Net Salary Payable
            let employee_account = self
                .person_posting_account(
                    ctx,
                    &salaries_payable,
                    "employee",
                    item.employee_id,
                    item.employee_name.clone(),
                    None,
                )
                .await?;
            lines.push(JournalEntryLine {
                id: Uuid::new_v4(),
                account_id: employee_account.id,
                debit_amount: Decimal::ZERO,
                credit_amount: item.net_salary,
                currency_code: Some(currency.to_string()),
                exchange_rate,
                base_debit_amount: Decimal::ZERO,
                base_credit_amount: item.net_salary * exchange_rate,
                org_unit_id: None,
                cost_center_id: None,
                line_index: 0,
                description: Some(format!("Net salary payable: {}", item.employee_name)),
                entity_type: Some("employee".into()),
                entity_id: Some(item.employee_id),
            });
        }

        let entry = JournalEntry {
            id: journal_entry_id,
            org_id,
            reference_number: payroll_reference,
            accounting_date: input.accounting_date,
            amount: total_gross,
            currency_code: currency.to_string(),
            exchange_rate,
            base_amount: total_gross * exchange_rate,
            debit_account_id: academic_expense.id,
            credit_account_id: salaries_payable.id,
            description: format!("Monthly Payroll Accrual: {}", input.payroll_period),
            description_ar: Some(format!(
                "مسير استحقاق الرواتب والأجور لشهر: {}",
                input.payroll_period
            )),
            source_type: "payroll_accrual".into(),
            source_id: Some(journal_entry_id),
            status: JournalPostingStatus::Posted,
            lines,
            is_reversed: false,
            reversed_by: None,
            reversal_reason: None,
            created_by: ctx.user_id(),
            created_at: now,
            updated_at: now,
            updated_by: ctx.user_id(),
            org_unit_id: None,
            calendar_id: None,
            period_id: None,
            document_type: Some("payroll_accrual".into()),
            version: 1,
        };

        if let Err(e) = entry.validate_balance() {
            return Err(DomainError::Validation(e));
        }

        self.journal_repo.save(ctx, &entry).await?;

        Ok(entry)
    }

    /// Disburse payroll from a bank or cash account
    pub async fn disburse_payroll(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        bank_account_id: Uuid,
        payroll_period: String,
        amount: Option<Decimal>,
        notes: Option<String>,
    ) -> Result<JournalEntry, DomainError> {
        if ctx.org_unit_path.is_some() {
            return Err(DomainError::Forbidden(
                "Payroll requires organization-wide finance access".into(),
            ));
        }
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        parse_payroll_month(&payroll_period)?;

        let accrual_reference = format!("PAYROLL-{payroll_period}");
        let voucher_reference = format!("PAYROLL-DISB-{payroll_period}");
        let entries = self.journal_repo.find_by_org(org_id).await?;
        let mut accruals = entries.iter().filter(|entry| {
            entry.source_type == "payroll_accrual"
                && entry.reference_number == accrual_reference
                && !entry.is_reversed
                && matches!(
                    entry.status,
                    JournalPostingStatus::Posted | JournalPostingStatus::Reconciled
                )
        });
        let accrual = accruals.next().ok_or_else(|| {
            DomainError::NotFound("No posted payroll accrual exists for this period".into())
        })?;
        if accruals.next().is_some() {
            return Err(DomainError::Conflict(
                "Multiple posted payroll accruals exist for this period".into(),
            ));
        }

        let previous = entries.iter().filter(|entry| {
            entry.source_type == "disbursement_voucher"
                && (entry.reference_number == voucher_reference
                    || entry.source_id == Some(accrual.id))
                && entry.status != JournalPostingStatus::Draft
        });
        if previous
            .clone()
            .any(|entry| !entry.is_reversed && entry.status != JournalPostingStatus::Reversed)
        {
            return Err(DomainError::Conflict(
                "Payroll already has a disbursement for this period".into(),
            ));
        }

        let mut employee_amounts = Vec::new();
        let mut employees = HashSet::new();
        for line in &accrual.lines {
            let Some(employee_id) = line.entity_id.filter(|_| {
                line.entity_type.as_deref() == Some("employee")
                    && line.credit_amount > Decimal::ZERO
            }) else {
                continue;
            };
            let account = self
                .get_account(org_id, line.account_id)
                .await?
                .ok_or_else(|| DomainError::NotFound("Payroll posting account not found".into()))?;
            if account.id != accrual.credit_account_id
                && !(account.entity_type.as_deref() == Some("employee")
                    && account.entity_id == Some(employee_id))
            {
                continue;
            }
            if !account.is_active
                || account.account_type != AccountType::Liability
                || !account_accepts_currency(&account, &accrual.currency_code)
                || !employees.insert(employee_id)
            {
                return Err(DomainError::Conflict(
                    "Payroll payable lines cannot be allocated unambiguously to employees".into(),
                ));
            }
            employee_amounts.push((employee_id, account.id, line.credit_amount));
        }
        let net_payable: Decimal = employee_amounts.iter().map(|(_, _, amount)| amount).sum();
        let amount = amount.unwrap_or(net_payable);
        if amount <= Decimal::ZERO || amount != net_payable {
            return Err(DomainError::Validation(format!(
                "Payroll disbursement must equal the posted net salary total ({net_payable})"
            )));
        }

        let settlement = PayrollSettlement {
            accrual_id: accrual.id,
            voucher_id: finance_record_id(
                b"orbis/payroll/disbursement",
                &[accrual.id.as_bytes()],
                previous.map(|entry| entry.id).collect(),
            ),
            employee_amounts,
        };
        let bank = self
            .account_repo
            .find_by_id(bank_account_id)
            .await?
            .ok_or_else(|| {
                DomainError::NotFound(format!("Bank account {} not found", bank_account_id))
            })?;

        let payment_method = match treasury_kind(&bank) {
            Some(TreasuryKind::Cash) => PaymentMethod::Cash,
            Some(TreasuryKind::Bank) => PaymentMethod::BankTransfer,
            _ => {
                return Err(DomainError::Validation(
                    "Payroll requires a cash or bank account".into(),
                ));
            }
        };
        let input = DisbursementInput {
            additional_lines: Vec::new(),
            treasury_account_id: bank.id,
            beneficiary_account_id: accrual.credit_account_id,
            amount,
            currency_code: Some(accrual.currency_code.clone()),
            payment_method,
            reference: Some(voucher_reference),
            beneficiary_name: Some("All Employees (Net Salaries)".into()),
            beneficiary_type: Some("employee_payroll".into()),
            beneficiary_id: None,
            notes: notes.or_else(|| {
                Some(format!(
                    "Disbursement of payroll for period: {}",
                    payroll_period
                ))
            }),
            voucher_date: None,
            org_unit_id: None,
            cost_center_id: None,
        };

        self.post_disbursement(ctx, org_id, input, Some(settlement))
            .await
    }

    /// Retrieve detailed general ledger or subsidiary account statement (كشف حساب)
    pub async fn get_account_statement(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        filter: StatementFilter,
    ) -> Result<StatementResponse, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceRead)
            .await?;

        if matches!((filter.start_date, filter.end_date), (Some(start), Some(end)) if start > end) {
            return Err(DomainError::Validation(
                "Statement start date must be on or before the end date".into(),
            ));
        }

        let mut target_account = None;
        if let Some(acct_id) = filter.account_id {
            target_account = Some(
                self.get_account(org_id, acct_id)
                    .await?
                    .ok_or_else(|| DomainError::NotFound("Statement account not found".into()))?,
            );
        }

        // If no specific account_id but entity_type is provided:
        if target_account.is_none() {
            if let Some(ref etype) = filter.entity_type {
                match etype.as_str() {
                    "student" => {
                        target_account = self
                            .resolve_default_account(
                                org_id,
                                AccountPurpose::StudentReceivableTuition,
                            )
                            .await
                            .ok();
                    }
                    "vendor" => {
                        target_account = self
                            .resolve_default_account(org_id, AccountPurpose::VendorPayable)
                            .await
                            .ok();
                    }
                    "employee" => {
                        target_account = self
                            .resolve_default_account(org_id, AccountPurpose::SalariesPayable)
                            .await
                            .ok();
                    }
                    "sponsor" | "corporate" => {
                        target_account = self
                            .resolve_default_account(org_id, AccountPurpose::CorporateReceivable)
                            .await
                            .ok();
                    }
                    _ => {}
                }
            }
        }

        let account_only = filter
            .account_id
            .filter(|_| filter.entity_type.is_none() && filter.entity_id.is_none());
        let all_currencies = filter.all_currencies;
        if all_currencies && account_only.is_none() {
            return Err(DomainError::Validation(
                "An account is required for a multi-currency statement".into(),
            ));
        }
        let history_end = if all_currencies {
            None
        } else {
            filter.end_date
        };
        let all_entries = match account_only {
            Some(account_id) => {
                self.journal_repo
                    .find_for_account_statement(org_id, account_id, history_end)
                    .await?
            }
            None => self.journal_repo.find_by_org(org_id).await?,
        };
        let org_settings = self.policy_repo.get_settings(org_id).await?;
        let currency = filter.currency_code.unwrap_or_else(|| {
            target_account
                .as_ref()
                .map(|account| resolve_account_currency(&account, "YER"))
                .unwrap_or(org_settings.finance.currency)
        });

        let mut breakdown = BTreeMap::<String, StatementCurrencyBreakdown>::new();

        // Entity tags can appear on both sides of a posting. Use the receivable
        // side of fee invoices, including prior template accounts and reversals.
        let mut statement_account_ids = HashSet::new();
        if let Some(account) = &target_account {
            statement_account_ids.insert(account.id);
        }
        if filter.account_id.is_none() && filter.entity_id.is_some() {
            let entity_type = filter.entity_type.as_deref();
            if matches!(entity_type, Some("employee" | "student")) {
                statement_account_ids.extend(
                    self.account_repo
                        .find_by_org(org_id)
                        .await?
                        .into_iter()
                        .filter(|account| {
                            account.entity_id == filter.entity_id
                                && account.entity_type.as_deref() == entity_type
                        })
                        .map(|account| account.id),
                );
            }
            for entry in &all_entries {
                let account_id = match (entity_type, entry.source_type.as_str()) {
                    (Some("student"), "student_fee_invoice") => entry.debit_account_id,
                    (Some("employee"), "payroll_accrual") => entry.credit_account_id,
                    _ => continue,
                };
                if entry.status != JournalPostingStatus::Draft
                    && entry.lines.iter().any(|line| {
                        line.account_id == account_id
                            && line.entity_type.as_deref() == entity_type
                            && line.entity_id == filter.entity_id
                    })
                {
                    statement_account_ids.insert(account_id);
                }
            }
        }
        let use_entity_accounts = filter.account_id.is_some()
            || matches!(
                filter.entity_type.as_deref(),
                Some("student" | "employee" | "vendor" | "sponsor" | "corporate")
            );
        let entity_type_filter = filter.entity_type.as_deref();
        let entity_id_filter = filter.entity_id;
        let start_date = filter.start_date;
        let end_date = filter.end_date;

        let legacy_payroll_lines: BTreeMap<_, _> = match (entity_type_filter, entity_id_filter) {
            (Some("employee"), Some(employee_id)) => all_entries
                .iter()
                .filter_map(|voucher| {
                    legacy_payroll_statement_line(&all_entries, voucher, employee_id)
                        .map(|line| (voucher.id, line))
                })
                .collect(),
            _ => BTreeMap::new(),
        };

        // Sort chronological
        let mut sorted_entries = all_entries;
        sorted_entries.sort_by(|a, b| {
            a.accounting_date
                .cmp(&b.accounting_date)
                .then(a.created_at.cmp(&b.created_at))
                .then(a.id.cmp(&b.id))
        });

        for entry in sorted_entries {
            if entry.status == JournalPostingStatus::Draft
                || (!all_currencies && !entry.currency_code.eq_ignore_ascii_case(&currency))
            {
                continue;
            }

            let legacy_account_line = account_only
                .filter(|id| {
                    entry.lines.is_empty()
                        && (*id == entry.debit_account_id || *id == entry.credit_account_id)
                })
                .map(|id| JournalEntryLine {
                    id: entry.id,
                    account_id: id,
                    debit_amount: if id == entry.debit_account_id {
                        entry.amount
                    } else {
                        Decimal::ZERO
                    },
                    credit_amount: if id == entry.credit_account_id {
                        entry.amount
                    } else {
                        Decimal::ZERO
                    },
                    currency_code: Some(entry.currency_code.clone()),
                    exchange_rate: entry.exchange_rate,
                    base_debit_amount: if id == entry.debit_account_id {
                        entry.base_amount
                    } else {
                        Decimal::ZERO
                    },
                    base_credit_amount: if id == entry.credit_account_id {
                        entry.base_amount
                    } else {
                        Decimal::ZERO
                    },
                    org_unit_id: entry.org_unit_id,
                    cost_center_id: None,
                    line_index: 1,
                    description: None,
                    entity_type: None,
                    entity_id: None,
                });
            for line in entry
                .lines
                .iter()
                .chain(legacy_payroll_lines.get(&entry.id))
                .chain(legacy_account_line.as_ref())
            {
                let mut matches =
                    !use_entity_accounts || statement_account_ids.contains(&line.account_id);

                if let Some(etype) = entity_type_filter {
                    if line.entity_type.as_deref() != Some(etype) {
                        matches = false;
                    }
                }

                if let Some(eid) = entity_id_filter {
                    if line.entity_id != Some(eid) {
                        matches = false;
                    }
                }

                if !matches {
                    continue;
                }

                let code = if all_currencies {
                    entry.currency_code.to_ascii_uppercase()
                } else {
                    currency.clone()
                };
                let bucket =
                    breakdown
                        .entry(code.clone())
                        .or_insert_with(|| StatementCurrencyBreakdown {
                            currency: code,
                            ..Default::default()
                        });
                if end_date.is_some_and(|end| entry.accounting_date > end) {
                    continue;
                }
                let before_start = start_date.is_some_and(|start| entry.accounting_date < start);
                bucket.record_movement(line.debit_amount, line.credit_amount, before_start);
                if before_start {
                    continue;
                }
                bucket.transactions.push(StatementTransactionItem {
                    id: line.id,
                    date: entry.accounting_date,
                    reference_number: entry.reference_number.clone(),
                    source_type: entry.source_type.clone(),
                    source_id: entry.source_id,
                    description: line
                        .description
                        .clone()
                        .unwrap_or(entry.description.clone()),
                    description_ar: entry.description_ar.clone(),
                    debit: line.debit_amount,
                    credit: line.credit_amount,
                    running_balance: bucket.closing_balance,
                    contra_account_name: None,
                });
            }
        }

        let (single, currency_breakdown) = if all_currencies {
            (
                StatementCurrencyBreakdown::default(),
                Some(breakdown.into_values().collect()),
            )
        } else {
            (breakdown.remove(&currency).unwrap_or_default(), None)
        };

        Ok(StatementResponse {
            account_id: target_account.as_ref().map(|a| a.id),
            account_code: target_account.as_ref().map(|a| a.code.clone()),
            account_name: target_account.as_ref().map(|a| a.name.clone()),
            account_name_ar: target_account.as_ref().and_then(|a| a.name_ar.clone()),
            entity_type: filter.entity_type,
            entity_id: filter.entity_id,
            currency,
            opening_balance: single.opening_balance,
            total_debit: single.total_debit,
            total_credit: single.total_credit,
            closing_balance: single.closing_balance,
            transactions: single.transactions,
            currency_breakdown,
        })
    }

    /// Create a structured child sub-account in the Chart of Accounts tree
    pub async fn create_sub_account(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        input: CreateSubAccountInput,
    ) -> Result<Account, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;

        // 1. Find parent account
        let parent = if let Some(pid) = input.parent_id {
            self.account_repo
                .find_by_id(pid)
                .await?
                .ok_or_else(|| DomainError::NotFound(format!("Parent account {} not found", pid)))?
        } else if let Some(ref pcode) = input.parent_code {
            self.account_repo
                .find_by_code(org_id, pcode)
                .await?
                .ok_or_else(|| {
                    DomainError::NotFound(format!("Parent account with code '{}' not found", pcode))
                })?
        } else {
            return Err(DomainError::Validation(
                "Must provide parent_id or parent_code to create sub-account".into(),
            ));
        };

        if parent.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        validate_new_account_parent(&parent, &self.fixed_finance_account_ids(org_id).await?)?;

        let now = Utc::now();
        let sub_id = Uuid::new_v4();

        // Compute code if not supplied
        let code = input.code.unwrap_or_else(|| {
            format!(
                "{}-{}",
                parent.code,
                sub_id.to_string().chars().take(4).collect::<String>()
            )
        });
        let code = code.trim().to_owned();
        let name = input.name.trim().to_owned();
        validate_account_identity(&code, &name)?;

        let path = format!("{}/{}/", parent.path.trim_end_matches('/'), code);
        let depth = parent.depth + 1;
        let currency_code = input.currency_code.or(parent.currency_code);

        let sub_account = Account {
            id: sub_id,
            org_id,
            code: code.clone(),
            name,
            name_ar: input.name_ar,
            account_type: parent.account_type,
            sub_type: parent.sub_type,
            parent_id: Some(parent.id),
            path,
            depth,
            currency_code: currency_code.clone(),
            allow_multi_currency: currency_code.is_none(),
            org_unit_id: parent.org_unit_id,
            entity_type: input.entity_type,
            entity_id: input.entity_id,
            is_control_account: false,
            is_system_account: false,
            is_active: true,
            balances: serde_json::json!({}),
            created_by: ctx.user_id(),
            updated_by: ctx.user_id(),
            version: 1,
            created_at: now,
            updated_at: now,
        };

        self.account_repo.save(ctx, &sub_account).await?;

        Ok(sub_account)
    }

    // =========================================================================
    // Fiscal Years, Cost Centers, Account Balances & Inter-Branch Engine
    // =========================================================================

    pub async fn validate_and_resolve_calendar(
        &self,
        org_id: Uuid,
        date: NaiveDate,
    ) -> Result<Option<Uuid>, DomainError> {
        let Some(ref cal_repo) = self.calendar_repo else {
            return Ok(None);
        };
        let calendars = cal_repo.find_by_org(org_id).await?;
        if let Some(cal) = calendars.into_iter().find(|c| c.contains_date(date)) {
            cal.can_post_accounting(date)
                .map_err(DomainError::Validation)?;
            return Ok(Some(cal.id));
        }
        Ok(None)
    }

    pub async fn list_cost_centers(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
    ) -> Result<Vec<CostCenter>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceRead)
            .await?;
        let repo = self
            .cost_center_repo
            .as_ref()
            .ok_or_else(|| DomainError::Internal("Cost center repository not configured".into()))?;
        repo.find_by_org(org_id).await
    }

    pub async fn create_cost_center(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        code: String,
        name: String,
        name_ar: Option<String>,
        center_type: String,
        parent_id: Option<Uuid>,
        org_unit_id: Option<Uuid>,
    ) -> Result<CostCenter, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;
        let repo = self
            .cost_center_repo
            .as_ref()
            .ok_or_else(|| DomainError::Internal("Cost center repository not configured".into()))?;
        let code = code.trim().to_owned();
        let name = name.trim().to_owned();
        if code.is_empty() || name.is_empty() {
            return Err(DomainError::Validation(
                "Cost center code and name are required".into(),
            ));
        }
        if repo.find_by_code(org_id, &code).await?.is_some() {
            return Err(DomainError::Conflict(
                "A cost center with this code already exists".into(),
            ));
        }
        let id = Uuid::new_v4();
        let (path, depth) = if let Some(pid) = parent_id {
            let parent = repo
                .find_by_id(pid)
                .await?
                .ok_or_else(|| DomainError::NotFound("Parent cost center not found".into()))?;
            if parent.org_id != org_id {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            }
            (CostCenter::child_path(&parent.path, id), parent.depth + 1)
        } else {
            (CostCenter::root_path(id), 0)
        };
        let now = Utc::now();
        let cc = CostCenter {
            id,
            org_id,
            parent_id,
            path,
            depth,
            code,
            name,
            name_ar,
            center_type,
            org_unit_id,
            is_active: true,
            created_by: ctx.user_id(),
            updated_by: ctx.user_id(),
            created_at: now,
            updated_at: now,
        };
        repo.save(ctx, &cc).await?;
        Ok(cc)
    }

    pub async fn update_cost_center(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        id: Uuid,
        name: Option<String>,
        name_ar: Option<String>,
        center_type: Option<String>,
        org_unit_id: Option<Uuid>,
        is_active: Option<bool>,
    ) -> Result<CostCenter, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;
        let repo = self
            .cost_center_repo
            .as_ref()
            .ok_or_else(|| DomainError::Internal("Cost center repository not configured".into()))?;
        let mut cc = repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Cost center not found".into()))?;
        if cc.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        if let Some(n) = name {
            cc.name = n.trim().to_owned();
        }
        if name_ar.is_some() {
            cc.name_ar = name_ar;
        }
        if let Some(t) = center_type {
            cc.center_type = t;
        }
        if org_unit_id.is_some() {
            cc.org_unit_id = org_unit_id;
        }
        if let Some(active) = is_active {
            cc.is_active = active;
        }
        cc.updated_by = ctx.user_id();
        cc.updated_at = Utc::now();
        repo.save(ctx, &cc).await?;
        Ok(cc)
    }

    pub async fn delete_cost_center(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;
        let repo = self
            .cost_center_repo
            .as_ref()
            .ok_or_else(|| DomainError::Internal("Cost center repository not configured".into()))?;
        let cc = repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Cost center not found".into()))?;
        if cc.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        repo.delete(ctx, &cc).await
    }

    /// Close an AcademicCalendar financially by transferring Revenue & Expense net balances
    /// into Retained Earnings and locking the calendar.
    pub async fn close_calendar_accounting(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        calendar_id: Uuid,
        retained_earnings_account_id: Uuid,
    ) -> Result<JournalEntry, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;
        let cal_repo = self
            .calendar_repo
            .as_ref()
            .ok_or_else(|| DomainError::Internal("Calendar repository not configured".into()))?;
        let cal = cal_repo
            .find_by_id(calendar_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Calendar not found".into()))?;
        if cal.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        if cal.closing_entry_id.is_some()
            || cal.is_locked
            || matches!(
                cal.status,
                AcademicCalendarStatus::Closed | AcademicCalendarStatus::Archived
            )
        {
            return Err(DomainError::Conflict(
                "Calendar is already financially closed".into(),
            ));
        }
        let retained = self
            .account_repo
            .find_by_id(retained_earnings_account_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Retained earnings account not found".into()))?;
        if retained.org_id != org_id || retained.account_type != AccountType::Equity {
            return Err(DomainError::Validation(
                "Closing requires an active equity (retained earnings) account".into(),
            ));
        }

        let bal_repo = self.account_balance_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("Account balance repository not configured".into())
        })?;
        let accounts = self.account_repo.find_by_org(org_id).await?;
        let account_map: std::collections::HashMap<Uuid, Account> =
            accounts.into_iter().map(|a| (a.id, a)).collect();
        let balances = bal_repo
            .find_by_org(org_id, Some(calendar_id), None, None, None)
            .await?;
        let settings = self.policy_repo.get_settings(org_id).await?;
        let base_currency = settings.finance.currency.clone();

        let mut lines = Vec::new();
        let mut net_base_income = Decimal::ZERO;
        let mut idx = 1i32;

        for b in balances {
            let Some(acc) = account_map.get(&b.account_id) else {
                continue;
            };
            if !matches!(
                acc.account_type,
                AccountType::Revenue | AccountType::Expense
            ) {
                continue;
            }
            let net = b.net_balance();
            let base_net = b.base_net_balance();
            if net == Decimal::ZERO && base_net == Decimal::ZERO {
                continue;
            }
            let rate = if net != Decimal::ZERO {
                (base_net / net).abs()
            } else {
                Decimal::ONE
            };
            // Reverse the account's net balance to zero it out for the period
            let (debit, credit, base_debit, base_credit) = if net > Decimal::ZERO {
                // Net debit (typically Expense) -> Credit to close
                net_base_income -= base_net;
                (Decimal::ZERO, net, Decimal::ZERO, base_net)
            } else {
                // Net credit (typically Revenue) -> Debit to close
                let abs_net = -net;
                let abs_base = -base_net;
                net_base_income += abs_base;
                (abs_net, Decimal::ZERO, abs_base, Decimal::ZERO)
            };
            lines.push(JournalEntryLine {
                id: Uuid::new_v4(),
                account_id: acc.id,
                debit_amount: debit,
                credit_amount: credit,
                currency_code: Some(b.currency_code),
                exchange_rate: rate,
                base_debit_amount: base_debit,
                base_credit_amount: base_credit,
                org_unit_id: b.org_unit_id,
                cost_center_id: b.cost_center_id,
                line_index: idx,
                description: Some(format!("Closing {}: {}", cal.name, acc.name)),
                entity_type: None,
                entity_id: None,
            });
            idx += 1;
        }

        if lines.is_empty() {
            return Err(DomainError::Validation(
                "No revenue or expense balances found to close for this calendar".into(),
            ));
        }

        // Plug net profit/loss into Retained Earnings in base currency
        let (re_debit, re_credit) = if net_base_income >= Decimal::ZERO {
            (Decimal::ZERO, net_base_income)
        } else {
            (-net_base_income, Decimal::ZERO)
        };
        lines.push(JournalEntryLine {
            id: Uuid::new_v4(),
            account_id: retained.id,
            debit_amount: re_debit,
            credit_amount: re_credit,
            currency_code: Some(base_currency.clone()),
            exchange_rate: Decimal::ONE,
            base_debit_amount: re_debit,
            base_credit_amount: re_credit,
            org_unit_id: None,
            cost_center_id: None,
            line_index: idx,
            description: Some(format!("Net profit/loss closing for {}", cal.name)),
            entity_type: None,
            entity_id: None,
        });

        let total_base: Decimal = lines.iter().map(|l| l.base_debit_amount).sum();
        let now = Utc::now();
        let entry = JournalEntry {
            id: Uuid::new_v4(),
            org_id,
            reference_number: format!("CLOSE-{}", now.timestamp_millis()),
            accounting_date: cal.end_date.date_naive(),
            amount: total_base,
            currency_code: base_currency,
            exchange_rate: Decimal::ONE,
            base_amount: total_base,
            debit_account_id: retained.id,
            credit_account_id: retained.id,
            description: format!("Year-end closing entry for {}", cal.name),
            description_ar: Some(format!("قيد إقفال نهاية الفترة: {}", cal.name)),
            source_type: "closing".into(),
            source_id: Some(cal.id),
            status: JournalPostingStatus::Posted,
            lines,
            is_reversed: false,
            reversed_by: None,
            reversal_reason: None,
            created_by: ctx.user_id(),
            created_at: now,
            updated_at: now,
            updated_by: ctx.user_id(),
            org_unit_id: None,
            calendar_id: Some(cal.id),
            period_id: None,
            document_type: Some("closing".into()),
            version: 1,
        };
        self.journal_repo.save(ctx, &entry).await?;

        Ok(entry)
    }

    /// Create a dual-currency journal entry (equivalent to tblDualTies / multi-currency vouchers)
    /// Debit side and Credit side can have different currencies, balanced in base currency.
    pub async fn create_dual_currency_entry(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        debit_account_id: Uuid,
        debit_currency: String,
        debit_amount: Decimal,
        credit_account_id: Uuid,
        credit_currency: String,
        credit_amount: Decimal,
        accounting_date: NaiveDate,
        description: String,
        org_unit_id: Option<Uuid>,
        debit_cost_center_id: Option<Uuid>,
        credit_cost_center_id: Option<Uuid>,
        entity_type: Option<String>,
        entity_id: Option<Uuid>,
    ) -> Result<JournalEntry, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;
        if debit_amount <= Decimal::ZERO || credit_amount <= Decimal::ZERO {
            return Err(DomainError::Validation(
                "Debit and credit amounts must be positive".into(),
            ));
        }
        let calendar_id = self
            .validate_and_resolve_calendar(org_id, accounting_date)
            .await?;
        let debit_acc = self
            .account_repo
            .find_by_id(debit_account_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Debit account not found".into()))?;
        let credit_acc = self
            .account_repo
            .find_by_id(credit_account_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Credit account not found".into()))?;
        if debit_acc.org_id != org_id || credit_acc.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        if !account_accepts_currency(&debit_acc, &debit_currency) {
            return Err(DomainError::Validation(format!(
                "Account {} does not accept {}",
                debit_acc.code, debit_currency
            )));
        }
        if !account_accepts_currency(&credit_acc, &credit_currency) {
            return Err(DomainError::Validation(format!(
                "Account {} does not accept {}",
                credit_acc.code, credit_currency
            )));
        }

        let settings = self.policy_repo.get_settings(org_id).await?;
        let base_currency = &settings.finance.currency;
        let debit_rate = self
            .rate_to_base(org_id, &debit_currency, base_currency, accounting_date)
            .await?;
        let base_amount = debit_amount * debit_rate;
        let credit_rate = if credit_currency.eq_ignore_ascii_case(&debit_currency) {
            if credit_amount != debit_amount {
                return Err(DomainError::Validation(
                    "Same-currency debit and credit amounts must match".into(),
                ));
            }
            debit_rate
        } else {
            base_amount / credit_amount
        };

        let now = Utc::now();
        let entry = JournalEntry {
            id: Uuid::new_v4(),
            org_id,
            reference_number: format!("DUAL-{}", now.timestamp_millis()),
            accounting_date,
            amount: debit_amount,
            currency_code: debit_currency.clone(),
            exchange_rate: debit_rate,
            base_amount,
            debit_account_id,
            credit_account_id,
            description: description.clone(),
            description_ar: None,
            source_type: "dual_currency".into(),
            source_id: None,
            status: JournalPostingStatus::Posted,
            lines: vec![
                JournalEntryLine {
                    id: Uuid::new_v4(),
                    account_id: debit_account_id,
                    debit_amount,
                    credit_amount: Decimal::ZERO,
                    currency_code: Some(debit_currency),
                    exchange_rate: debit_rate,
                    base_debit_amount: base_amount,
                    base_credit_amount: Decimal::ZERO,
                    org_unit_id,
                    cost_center_id: debit_cost_center_id,
                    line_index: 1,
                    description: Some(description.clone()),
                    entity_type: entity_type.clone(),
                    entity_id,
                },
                JournalEntryLine {
                    id: Uuid::new_v4(),
                    account_id: credit_account_id,
                    debit_amount: Decimal::ZERO,
                    credit_amount,
                    currency_code: Some(credit_currency),
                    exchange_rate: credit_rate,
                    base_debit_amount: Decimal::ZERO,
                    base_credit_amount: base_amount,
                    org_unit_id,
                    cost_center_id: credit_cost_center_id,
                    line_index: 2,
                    description: Some(description),
                    entity_type,
                    entity_id,
                },
            ],
            is_reversed: false,
            reversed_by: None,
            reversal_reason: None,
            created_by: ctx.user_id(),
            created_at: now,
            updated_at: now,
            updated_by: ctx.user_id(),
            org_unit_id,
            calendar_id,
            period_id: None,
            document_type: Some("dual_currency".into()),
            version: 1,
        };
        self.journal_repo.save(ctx, &entry).await?;
        Ok(entry)
    }

    pub async fn list_account_balances(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        calendar_id: Option<Uuid>,
        org_unit_id: Option<Uuid>,
        cost_center_id: Option<Uuid>,
        currency_code: Option<String>,
    ) -> Result<Vec<AccountBalance>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceRead)
            .await?;
        let repo = self.account_balance_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("Account balance repository not configured".into())
        })?;
        repo.find_by_org(
            org_id,
            calendar_id,
            org_unit_id,
            cost_center_id,
            currency_code.as_deref(),
        )
        .await
    }

    pub async fn set_opening_balance(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        account_id: Uuid,
        calendar_id: Option<Uuid>,
        org_unit_id: Option<Uuid>,
        cost_center_id: Option<Uuid>,
        currency_code: String,
        opening_debit: Decimal,
        opening_credit: Decimal,
    ) -> Result<AccountBalance, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;
        if opening_debit < Decimal::ZERO || opening_credit < Decimal::ZERO {
            return Err(DomainError::Validation(
                "Opening balances must be non-negative".into(),
            ));
        }
        let account = self
            .account_repo
            .find_by_id(account_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Account not found".into()))?;
        if account.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        if !account_accepts_currency(&account, &currency_code) {
            return Err(DomainError::Validation(format!(
                "Account {} does not accept currency {}",
                account.code, currency_code
            )));
        }
        let settings = self.policy_repo.get_settings(org_id).await?;
        let base_currency = &settings.finance.currency;
        let rate = self
            .rate_to_base(
                org_id,
                &currency_code,
                base_currency,
                Utc::now().date_naive(),
            )
            .await?;
        let cur = currency_code.to_uppercase();
        let balance_key = AccountBalance::make_key(calendar_id, org_unit_id, cost_center_id, &cur);
        let balance = AccountBalance {
            id: Uuid::new_v4(),
            org_id,
            account_id,
            calendar_id,
            org_unit_id,
            cost_center_id,
            currency_code: cur,
            balance_key,
            opening_debit,
            opening_credit,
            period_debit: Decimal::ZERO,
            period_credit: Decimal::ZERO,
            base_opening_debit: opening_debit * rate,
            base_opening_credit: opening_credit * rate,
            base_period_debit: Decimal::ZERO,
            base_period_credit: Decimal::ZERO,
            updated_at: Utc::now(),
        };
        let repo = self.account_balance_repo.as_ref().ok_or_else(|| {
            DomainError::Internal("Account balance repository not configured".into())
        })?;
        repo.upsert_opening_balance(&balance).await?;
        Ok(balance)
    }

    /// Create an inter-branch transfer entry (equivalent to tblBranchesEntries in reference system)
    /// Automatically posts balanced legs across both branches using each branch's clearing_account_id.
    pub async fn create_inter_branch_entry(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        from_org_unit_id: Uuid,
        to_org_unit_id: Uuid,
        from_account_id: Uuid,
        to_account_id: Uuid,
        currency_code: String,
        amount: Decimal,
        accounting_date: NaiveDate,
        description: String,
        from_cost_center_id: Option<Uuid>,
        to_cost_center_id: Option<Uuid>,
    ) -> Result<JournalEntry, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;
        if amount <= Decimal::ZERO {
            return Err(DomainError::Validation(
                "Amount must be greater than zero".into(),
            ));
        }
        if from_org_unit_id == to_org_unit_id {
            return Err(DomainError::Validation(
                "Source and destination branches must differ for inter-branch entries".into(),
            ));
        }
        let calendar_id = self
            .validate_and_resolve_calendar(org_id, accounting_date)
            .await?;
        let ou_repo = self
            .org_unit_repo
            .as_ref()
            .ok_or_else(|| DomainError::Internal("OrgUnit repository not configured".into()))?;
        let from_branch = ou_repo
            .find_by_id(from_org_unit_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Source branch not found".into()))?;
        let to_branch = ou_repo
            .find_by_id(to_org_unit_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Destination branch not found".into()))?;
        let from_clearing = from_branch.clearing_account_id.ok_or_else(|| {
            DomainError::Validation(format!(
                "Branch '{}' has no clearing account configured",
                from_branch.name
            ))
        })?;
        let to_clearing = to_branch.clearing_account_id.ok_or_else(|| {
            DomainError::Validation(format!(
                "Branch '{}' has no clearing account configured",
                to_branch.name
            ))
        })?;
        let settings = self.policy_repo.get_settings(org_id).await?;
        let rate = self
            .rate_to_base(
                org_id,
                &currency_code,
                &settings.finance.currency,
                accounting_date,
            )
            .await?;
        let base_amount = amount * rate;
        let now = Utc::now();
        let entry = JournalEntry {
            id: Uuid::new_v4(),
            org_id,
            reference_number: format!("IBR-{}", now.timestamp_millis()),
            accounting_date,
            amount,
            currency_code: currency_code.clone(),
            exchange_rate: rate,
            base_amount,
            debit_account_id: to_account_id,
            credit_account_id: from_account_id,
            description: description.clone(),
            description_ar: None,
            source_type: "inter_branch".into(),
            source_id: None,
            status: JournalPostingStatus::Posted,
            lines: vec![
                // Source branch: Dr. Destination Branch Clearing / Cr. Source Account
                JournalEntryLine {
                    id: Uuid::new_v4(),
                    account_id: to_clearing,
                    debit_amount: amount,
                    credit_amount: Decimal::ZERO,
                    currency_code: Some(currency_code.clone()),
                    exchange_rate: rate,
                    base_debit_amount: base_amount,
                    base_credit_amount: Decimal::ZERO,
                    org_unit_id: Some(from_org_unit_id),
                    cost_center_id: from_cost_center_id,
                    line_index: 1,
                    description: Some(format!("Inter-branch to {}", to_branch.name)),
                    entity_type: None,
                    entity_id: None,
                },
                JournalEntryLine {
                    id: Uuid::new_v4(),
                    account_id: from_account_id,
                    debit_amount: Decimal::ZERO,
                    credit_amount: amount,
                    currency_code: Some(currency_code.clone()),
                    exchange_rate: rate,
                    base_debit_amount: Decimal::ZERO,
                    base_credit_amount: base_amount,
                    org_unit_id: Some(from_org_unit_id),
                    cost_center_id: from_cost_center_id,
                    line_index: 2,
                    description: Some(description.clone()),
                    entity_type: None,
                    entity_id: None,
                },
                // Destination branch: Dr. Destination Account / Cr. Source Branch Clearing
                JournalEntryLine {
                    id: Uuid::new_v4(),
                    account_id: to_account_id,
                    debit_amount: amount,
                    credit_amount: Decimal::ZERO,
                    currency_code: Some(currency_code.clone()),
                    exchange_rate: rate,
                    base_debit_amount: base_amount,
                    base_credit_amount: Decimal::ZERO,
                    org_unit_id: Some(to_org_unit_id),
                    cost_center_id: to_cost_center_id,
                    line_index: 3,
                    description: Some(description),
                    entity_type: None,
                    entity_id: None,
                },
                JournalEntryLine {
                    id: Uuid::new_v4(),
                    account_id: from_clearing,
                    debit_amount: Decimal::ZERO,
                    credit_amount: amount,
                    currency_code: Some(currency_code),
                    exchange_rate: rate,
                    base_debit_amount: Decimal::ZERO,
                    base_credit_amount: base_amount,
                    org_unit_id: Some(to_org_unit_id),
                    cost_center_id: to_cost_center_id,
                    line_index: 4,
                    description: Some(format!("Inter-branch from {}", from_branch.name)),
                    entity_type: None,
                    entity_id: None,
                },
            ],
            is_reversed: false,
            reversed_by: None,
            reversal_reason: None,
            created_by: ctx.user_id(),
            created_at: now,
            updated_at: now,
            updated_by: ctx.user_id(),
            org_unit_id: Some(from_org_unit_id),
            calendar_id,
            period_id: None,
            document_type: Some("inter_branch".into()),
            version: 1,
        };
        self.journal_repo.save(ctx, &entry).await?;
        Ok(entry)
    }

    /// Ensure an OrgUnit (branch) has an inter-branch clearing account in the Chart of Accounts.
    pub async fn ensure_branch_clearing_account(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        org_unit_id: Uuid,
    ) -> Result<Account, DomainError> {
        self.permission_checker
            .check(ctx, Permission::FinanceWrite)
            .await?;
        let ou_repo = self
            .org_unit_repo
            .as_ref()
            .ok_or_else(|| DomainError::Internal("OrgUnit repository not configured".into()))?;
        let mut unit = ou_repo
            .find_by_id(org_unit_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Branch / OrgUnit not found".into()))?;
        if unit.org_id != org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        if let Some(acc_id) = unit.clearing_account_id {
            if let Some(existing) = self.account_repo.find_by_id(acc_id).await? {
                return Ok(existing);
            }
        }
        let code = format!("1109-BR-{}", unit.id.simple());
        if let Some(existing) = self.account_repo.find_by_code(org_id, &code).await? {
            unit.clearing_account_id = Some(existing.id);
            unit.updated_at = Utc::now();
            ou_repo.save(ctx, &unit).await?;
            return Ok(existing);
        }
        let now = Utc::now();
        let account = Account {
            id: Uuid::new_v4(),
            org_id,
            code: code.clone(),
            name: format!("Branch Clearing - {}", unit.name),
            name_ar: Some(format!(
                "جاري الفرع - {}",
                unit.name_ar.clone().unwrap_or_else(|| unit.name.clone())
            )),
            account_type: AccountType::Asset,
            sub_type: Some("branch_clearing".into()),
            parent_id: None,
            path: format!("/{code}/"),
            depth: 1,
            currency_code: None,
            allow_multi_currency: true,
            org_unit_id: Some(unit.id),
            entity_type: Some("branch".into()),
            entity_id: Some(unit.id),
            is_control_account: false,
            is_system_account: true,
            is_active: true,
            balances: serde_json::json!({}),
            created_by: ctx.user_id(),
            updated_by: ctx.user_id(),
            version: 1,
            created_at: now,
            updated_at: now,
        };
        self.account_repo.save(ctx, &account).await?;
        unit.clearing_account_id = Some(account.id);
        unit.updated_at = Utc::now();
        ou_repo.save(ctx, &unit).await?;
        Ok(account)
    }
}

#[cfg(test)]
mod treasury_account_tests {
    use super::*;

    fn billing_test_period(
        org_id: Uuid,
        year_id: Uuid,
        parent_id: Option<Uuid>,
    ) -> orbis_domain::entities::academic_period::AcademicPeriod {
        use orbis_domain::entities::academic_period::{
            AcademicPeriodState, PeriodKind, PeriodType,
        };
        let now = Utc::now();
        orbis_domain::entities::academic_period::AcademicPeriod {
            id: Uuid::new_v4(),
            org_id,
            year_id,
            parent_id,
            name: "Grading period".into(),
            name_ar: None,
            code: None,
            period_type: PeriodType::Custom,
            period_kind: PeriodKind::Teaching,
            state: AcademicPeriodState::GradeSubmission,
            start_date: now,
            end_date: now,
            hijri_start: None,
            hijri_end: None,
            enrollment_starts_at: None,
            enrollment_ends_at: None,
            is_enrollment_open: false,
            grade_entry_starts_at: None,
            grade_entry_ends_at: None,
            is_grade_entry_open: true,
            exam_starts_at: None,
            exam_ends_at: None,
            is_locked: false,
            locked_at: None,
            locked_by: None,
            sort_order: None,
            metadata: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn billing_cycles_follow_the_actual_term_and_the_organization_month() {
        use orbis_domain::entities::academic_period::PeriodType;
        let year = Uuid::new_v4();
        let org = Uuid::new_v4();
        let starts = Utc.with_ymd_and_hms(2026, 9, 1, 0, 0, 0).unwrap();
        let mut annual = billing_test_period(org, year, None);
        annual.period_type = PeriodType::Annual;
        annual.start_date = starts;
        annual.end_date = starts + chrono::Duration::days(290);
        let mut first = billing_test_period(org, year, None);
        first.period_type = PeriodType::Semester;
        first.start_date = starts;
        first.end_date = starts + chrono::Duration::days(100);
        let mut second = billing_test_period(org, year, None);
        second.period_type = PeriodType::Semester;
        second.start_date = first.end_date + chrono::Duration::days(5);
        second.end_date = annual.end_date;
        let mut month = billing_test_period(org, year, Some(first.id));
        month.period_type = PeriodType::Month;
        let periods = [annual.clone(), first.clone(), second.clone(), month.clone()];
        let at = second.start_date;
        assert_eq!(
            fee_cycle(
                FeeFrequency::PerTerm,
                Some(year),
                annual.id,
                &periods,
                at,
                "2026-12"
            ),
            Some(format!("period:{}", second.id))
        );
        assert_eq!(
            fee_cycle(
                FeeFrequency::PerTerm,
                Some(year),
                month.id,
                &periods,
                starts,
                "2026-09"
            ),
            Some(format!("period:{}", first.id))
        );
        assert_eq!(
            fee_cycle(
                FeeFrequency::PerTerm,
                Some(year),
                annual.id,
                &periods,
                first.end_date + chrono::Duration::days(1),
                "2026-12"
            ),
            None
        );
        assert_eq!(
            fee_cycle(
                FeeFrequency::Annual,
                Some(year),
                second.id,
                &periods,
                at,
                "2026-12"
            ),
            Some(format!("year:{year}"))
        );
        assert_eq!(
            fee_cycle(
                FeeFrequency::Monthly,
                Some(year),
                annual.id,
                &periods,
                at,
                "2026-12"
            ),
            Some("month:2026-12".into())
        );
        assert_eq!(
            fee_cycle(
                FeeFrequency::Once,
                Some(year),
                first.id,
                &periods,
                at,
                "2026-12"
            ),
            Some("once".into())
        );
    }

    #[test]
    fn statement_balances_stay_separate_by_currency_and_period() {
        let mut currencies = BTreeMap::<&str, StatementCurrencyBreakdown>::new();
        currencies.entry("SAR").or_default().record_movement(
            Decimal::new(1000, 2),
            Decimal::ZERO,
            true,
        );
        currencies.entry("USD").or_default().record_movement(
            Decimal::new(505, 2),
            Decimal::ZERO,
            false,
        );
        currencies.entry("SAR").or_default().record_movement(
            Decimal::ZERO,
            Decimal::new(145, 2),
            false,
        );

        assert_eq!(currencies["SAR"].opening_balance, Decimal::new(1000, 2));
        assert_eq!(currencies["SAR"].total_credit, Decimal::new(145, 2));
        assert_eq!(currencies["SAR"].closing_balance, Decimal::new(855, 2));
        assert_eq!(currencies["USD"].opening_balance, Decimal::ZERO);
        assert_eq!(currencies["USD"].closing_balance, Decimal::new(505, 2));
    }

    #[test]
    fn legacy_payroll_statement_requires_one_complete_unambiguous_settlement() {
        let now = Utc::now();
        let org_id = Uuid::new_v4();
        let payable = Uuid::new_v4();
        let counterparty = Uuid::new_v4();
        let employee = Uuid::new_v4();
        let make_line = |account_id, debit_amount, credit_amount, entity_type: &str, entity_id| {
            JournalEntryLine {
                id: Uuid::new_v4(),
                account_id,
                debit_amount,
                credit_amount,
                currency_code: Some("YER".into()),
                exchange_rate: Decimal::ONE,
                base_debit_amount: debit_amount,
                base_credit_amount: credit_amount,
                org_unit_id: None,
                cost_center_id: None,
                line_index: 0,
                description: (entity_type == "employee")
                    .then(|| "Net salary payable: Employee".into()),
                entity_type: Some(entity_type.into()),
                entity_id,
            }
        };
        let mut accrual = JournalEntry {
            id: Uuid::new_v4(),
            org_id,
            reference_number: "PAYROLL-2026-12".into(),
            accounting_date: now.date_naive(),
            amount: Decimal::from(90),
            currency_code: "YER".into(),
            exchange_rate: Decimal::ONE,
            base_amount: Decimal::from(90),
            debit_account_id: counterparty,
            credit_account_id: payable,
            description: String::new(),
            description_ar: None,
            source_type: "payroll_accrual".into(),
            source_id: None,
            status: JournalPostingStatus::Posted,
            lines: vec![
                make_line(
                    payable,
                    Decimal::ZERO,
                    Decimal::from(30),
                    "employee",
                    Some(employee),
                ),
                make_line(
                    payable,
                    Decimal::ZERO,
                    Decimal::from(60),
                    "employee",
                    Some(Uuid::new_v4()),
                ),
            ],
            is_reversed: false,
            reversed_by: None,
            reversal_reason: None,
            created_by: None,
            created_at: now,
            updated_at: now,
            updated_by: None,
            org_unit_id: None,
            calendar_id: None,
            period_id: None,
            document_type: None,
            version: 1,
        };
        let voucher = JournalEntry {
            id: Uuid::new_v4(),
            reference_number: "PAYROLL-DISB-2026-12".into(),
            debit_account_id: payable,
            credit_account_id: counterparty,
            source_type: "disbursement_voucher".into(),
            lines: vec![
                make_line(
                    counterparty,
                    Decimal::ZERO,
                    Decimal::from(90),
                    "treasury",
                    None,
                ),
                make_line(
                    payable,
                    Decimal::from(90),
                    Decimal::ZERO,
                    "employee_payroll",
                    None,
                ),
            ],
            ..accrual.clone()
        };
        let result =
            legacy_payroll_statement_line(&[accrual.clone(), voucher.clone()], &voucher, employee)
                .expect("complete legacy voucher");
        assert_eq!(result.debit_amount, Decimal::from(30));
        let duplicate = JournalEntry {
            id: Uuid::new_v4(),
            ..voucher.clone()
        };
        assert!(
            legacy_payroll_statement_line(
                &[accrual.clone(), voucher.clone(), duplicate],
                &voucher,
                employee,
            )
            .is_none()
        );
        accrual.lines.pop();
        assert!(
            legacy_payroll_statement_line(&[accrual, voucher.clone()], &voucher, employee)
                .is_none()
        );
    }

    #[test]
    fn payroll_posting_keys_are_stable_and_change_after_reversal() {
        let organization = Uuid::new_v4();
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let keys: &[&[u8]] = &[organization.as_bytes(), b"2026-12"];
        let current = finance_record_id(b"payroll", keys, vec![]);
        let replacement = finance_record_id(b"payroll", keys, vec![a, b]);
        assert_ne!(current, replacement);
        assert_eq!(replacement, finance_record_id(b"payroll", keys, vec![b, a]));
        assert_ne!(current, finance_record_id(b"disbursement", keys, vec![]));
        assert!(parse_payroll_month("2026-12").is_ok());
        assert!(parse_payroll_month("2026-2").is_err());
        assert!(parse_payroll_month("2026-13").is_err());
    }

    #[test]
    fn fee_frequency_rejects_unknown_values() {
        assert_eq!(
            parse_fee_frequency("per_term").unwrap(),
            FeeFrequency::PerTerm
        );
        assert_eq!(parse_fee_frequency("ANNUAL").unwrap(), FeeFrequency::Annual);
        assert!(parse_fee_frequency("every_week").is_err());
    }

    #[test]
    fn payment_days_follow_the_organization_timezone() {
        let day = NaiveDate::from_ymd_opt(2026, 11, 25).unwrap();
        let start = payment_day_start(day, chrono_tz::Asia::Riyadh).unwrap();
        let end = payment_day_start(day.succ_opt().unwrap(), chrono_tz::Asia::Riyadh).unwrap();
        assert_eq!(start, Utc.with_ymd_and_hms(2026, 11, 24, 21, 0, 0).unwrap());
        assert_eq!(end, Utc.with_ymd_and_hms(2026, 11, 25, 21, 0, 0).unwrap());

        let daylight_saving_day = NaiveDate::from_ymd_opt(2026, 3, 8).unwrap();
        let start = payment_day_start(daylight_saving_day, chrono_tz::America::New_York).unwrap();
        let end = payment_day_start(
            daylight_saving_day.succ_opt().unwrap(),
            chrono_tz::America::New_York,
        )
        .unwrap();
        assert_eq!((end - start).num_hours(), 23);
    }

    fn account(org_id: Uuid) -> Account {
        let now = Utc::now();
        Account {
            id: Uuid::new_v4(),
            org_id,
            code: "CUSTOM-1".into(),
            name: "Test account".into(),
            name_ar: None,
            account_type: AccountType::Asset,
            sub_type: None,
            parent_id: None,
            path: "/CUSTOM-1/".into(),
            depth: 1,
            currency_code: None,
            allow_multi_currency: true,
            org_unit_id: None,
            entity_type: None,
            entity_id: None,
            is_control_account: false,
            is_system_account: false,
            is_active: true,
            balances: serde_json::json!({}),
            created_by: None,
            updated_by: None,
            version: 1,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn accepts_only_active_organization_cash_or_bank_asset_accounts() {
        let org_id = Uuid::new_v4();
        let mut account = account(org_id);

        account.sub_type = Some("cash".into());
        assert!(is_cash_or_bank_treasury(&account, org_id));
        account.sub_type = Some("BANK".into());
        assert!(is_cash_or_bank_treasury(&account, org_id));
        account.sub_type = Some("general".into());
        assert!(!is_cash_or_bank_treasury(&account, org_id));

        account.sub_type = None;
        account.code = "110101".into();
        assert!(is_cash_or_bank_treasury(&account, org_id));
        account.code = "110105".into();
        assert!(!is_cash_or_bank_treasury(&account, org_id));

        account.code = "CUSTOM-1".into();
        account.sub_type = Some("cash".into());
        account.account_type = AccountType::Expense;
        assert!(!is_cash_or_bank_treasury(&account, org_id));
        account.account_type = AccountType::Asset;
        account.is_active = false;
        assert!(!is_cash_or_bank_treasury(&account, org_id));
        account.is_active = true;
        assert!(!is_cash_or_bank_treasury(&account, Uuid::new_v4()));
    }

    #[test]
    fn enforces_method_and_cashier_assignment_independently() {
        let org_id = Uuid::new_v4();
        let mut cashbox = account(org_id);
        cashbox.sub_type = Some("cash".into());
        let mut bank = account(org_id);
        bank.sub_type = Some("bank".into());
        let other_cashbox = Some(Uuid::new_v4());

        assert!(validate_treasury_method(&cashbox, PaymentMethod::Cash).is_ok());
        assert!(validate_treasury_method(&bank, PaymentMethod::Cash).is_err());
        for method in [
            PaymentMethod::BankTransfer,
            PaymentMethod::Check,
            PaymentMethod::Mada,
        ] {
            assert!(validate_treasury_method(&bank, method).is_ok());
            assert!(validate_treasury_method(&cashbox, method).is_err());
        }
        assert!(validate_cashier_account(&cashbox, None).is_ok());
        assert!(validate_cashier_account(&cashbox, Some(cashbox.id)).is_ok());
        assert!(validate_cashier_account(&cashbox, other_cashbox).is_err());
        assert!(validate_cashier_account(&bank, other_cashbox).is_ok());
    }

    #[test]
    fn accepts_only_active_non_treasury_accounts_with_matching_currency_as_receivables() {
        let org_id = Uuid::new_v4();
        let mut account = account(org_id);

        // Multi-currency receivable accepts any currency
        assert!(is_receivable_account(&account, org_id, "yer"));
        assert!(is_receivable_account(&account, org_id, "SAR"));
        assert!(!is_receivable_account(&account, Uuid::new_v4(), "YER"));

        // Restricted single-currency receivable rejects mismatched currency
        account.currency_code = Some("YER".into());
        account.allow_multi_currency = false;
        assert!(is_receivable_account(&account, org_id, "yer"));
        assert!(!is_receivable_account(&account, org_id, "SAR"));

        account.is_active = false;
        assert!(!is_receivable_account(&account, org_id, "YER"));

        account.is_active = true;
        account.sub_type = Some("cash".into());
        assert!(!is_receivable_account(&account, org_id, "YER"));
    }

    #[test]
    fn fixed_finance_purposes_resolve_only_to_active_posting_accounts() {
        let org_id = Uuid::new_v4();
        let mut group = account(org_id);
        group.code = "1101".into();
        group.is_control_account = true;

        let mut posting_account = account(org_id);
        posting_account.code = "110101".into();
        posting_account.sub_type = Some("cash".into());
        posting_account.parent_id = Some(group.id);

        let accounts = vec![group.clone(), posting_account.clone()];
        assert_eq!(
            resolve_default_account_from_accounts(&accounts, AccountPurpose::MainCashbox)
                .map(|account| account.id),
            Some(posting_account.id)
        );

        let mut inactive_accounts = accounts.clone();
        inactive_accounts[1].is_active = false;
        assert!(
            resolve_default_account_from_accounts(&inactive_accounts, AccountPurpose::MainCashbox)
                .is_none()
        );

        let mut control_accounts = accounts;
        control_accounts[1].is_control_account = true;
        assert!(
            resolve_default_account_from_accounts(&control_accounts, AccountPurpose::MainCashbox)
                .is_none()
        );
    }
}
