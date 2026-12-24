//! Finance routes — Accounts, FeeTemplates, StudentFees, Payments, Currencies, Journal Entries, Installments, Refunds.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{delete, get, patch, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use orbis_app::ports::integration_pipeline::IntegrationPipelinePort;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::extractors::AuthContext;
use super::{ApiError, ApiResponse};
use crate::state::AppState;
use orbis_app::services::finance_service::{
    CreateSubAccountInput, DisbursementInput, PayrollItemInput, PostPayrollInput,
    SettleGatewayPayoutInput, StatementFilter,
};
use orbis_domain::entities::account::AccountType;
use orbis_domain::entities::journal_entry::{JournalEntry, JournalEntryLine, JournalPostingStatus};
use orbis_domain::entities::payment::PaymentMethod;
use orbis_domain::queries::filters::PaginatedList;

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct AccountDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub account_type: String,
    pub sub_type: Option<String>,
    pub parent_id: Option<Uuid>,
    pub entity_type: Option<String>,
    pub entity_id: Option<Uuid>,
    pub currency: Option<String>,
    pub allow_multi_currency: bool,
    pub org_unit_id: Option<Uuid>,
    pub is_active: bool,
    pub is_control_account: bool,
    pub is_system_account: bool,
    pub is_finance_default: bool,
    pub balances: serde_json::Value,
    pub created_by: Option<Uuid>,
    pub updated_by: Option<Uuid>,
    pub version: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateAccountRequest {
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub account_type: String,
    pub sub_type: Option<String>,
    pub parent_id: Option<Uuid>,
    pub currency: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateAccountRequest {
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub account_type: String,
    pub sub_type: Option<String>,
    pub parent_id: Option<Uuid>,
    pub currency: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct FeeTemplateDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub category: String,
    pub default_amount: Decimal,
    pub currency: String,
    pub revenue_account_id: Uuid,
    pub receivable_account_id: Uuid,
    pub applicable_levels: Option<Vec<String>>,
    pub applicable_study_modes: Option<Vec<String>>,
    pub frequency: String,
    pub is_mandatory: bool,
    pub is_active: bool,
    pub tax_rate: Decimal,
    pub is_tax_inclusive: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateFeeTemplateRequest {
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub code: Option<String>,
    #[serde(deserialize_with = "super::serde_helpers::deserialize_trimmed")]
    pub name: String,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub name_ar: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub category: Option<String>,
    pub default_amount: Decimal,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub currency: Option<String>,
    pub revenue_account_id: Option<Uuid>,
    pub receivable_account_id: Option<Uuid>,
    pub applicable_levels: Option<Vec<String>>,
    pub applicable_study_modes: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub frequency: Option<String>,
    pub is_mandatory: Option<bool>,
    pub tax_rate: Option<Decimal>,
    pub is_tax_inclusive: Option<bool>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateFeeTemplateRequest {
    pub code: Option<String>,
    pub name: String,
    pub name_ar: Option<String>,
    pub category: Option<String>,
    pub default_amount: Decimal,
    pub currency: Option<String>,
    pub revenue_account_id: Option<Uuid>,
    pub receivable_account_id: Option<Uuid>,
    pub applicable_levels: Option<Vec<String>>,
    pub frequency: Option<String>,
    pub is_mandatory: Option<bool>,
    pub is_active: Option<bool>,
    pub tax_rate: Option<Decimal>,
    pub is_tax_inclusive: Option<bool>,
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct DiscountTemplateDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub discount_type: String,
    pub value: Decimal,
    pub eligibility_rules: Option<serde_json::Value>,
    pub is_approval_required: bool,
    pub is_auto_apply: bool,
    pub is_stackable: bool,
    pub priority: u32,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateDiscountTemplateRequest {
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub code: Option<String>,
    #[serde(deserialize_with = "super::serde_helpers::deserialize_trimmed")]
    pub name: String,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub name_ar: Option<String>,
    #[serde(deserialize_with = "super::serde_helpers::deserialize_trimmed")]
    pub discount_type: String,
    pub value: Decimal,
    pub eligibility_rules: Option<serde_json::Value>,
    pub is_approval_required: Option<bool>,
    pub is_auto_apply: Option<bool>,
    pub is_stackable: Option<bool>,
    pub priority: Option<u32>,
}

#[derive(ToSchema)]
pub struct StudentFeePageResponse {
    pub data: StudentFeePage,
    pub request_id: Option<String>,
}

#[derive(ToSchema)]
pub struct StudentFeePage {
    pub items: Vec<StudentFeeDto>,
    pub total_count: u64,
    pub page: u64,
    pub page_size: u64,
    pub total_pages: u64,
}

#[derive(ToSchema)]
pub struct PaymentPageResponse {
    pub data: PaymentPage,
    pub request_id: Option<String>,
}

#[derive(ToSchema)]
pub struct PaymentPage {
    pub items: Vec<PaymentDto>,
    pub total_count: u64,
    pub page: u64,
    pub page_size: u64,
    pub total_pages: u64,
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct StudentFeeDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub period_id: Uuid,
    pub student_id: Uuid,
    pub enrollment_id: Option<Uuid>,
    pub fee_template_id: Uuid,
    pub original_amount: Decimal,
    pub discount_amount: Decimal,
    pub subtotal_amount: Decimal,
    pub tax_rate: Decimal,
    pub tax_amount: Decimal,
    pub net_amount: Decimal,
    pub paid_amount: Decimal,
    pub balance_due: Decimal,
    pub status: String,
    pub due_date: NaiveDate,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, ToSchema, Clone)]
pub struct StudentFeeSummaryDto {
    pub currency: String,
    pub due: Decimal,
    pub paid: Decimal,
    pub balance: Decimal,
}

#[derive(Serialize, ToSchema, Clone)]
pub struct FinanceCurrencyOverviewDto {
    pub currency: String,
    pub due: Decimal,
    pub paid: Decimal,
    pub balance: Decimal,
    pub receipts_total: Decimal,
    pub collection_rate: u32,
}

#[derive(Serialize, ToSchema, Clone)]
pub struct BranchReceivableOverviewDto {
    pub id: Uuid,
    pub name: String,
    pub name_ar: Option<String>,
    pub balance: Decimal,
    pub currency: String,
}

#[derive(Serialize, ToSchema, Clone)]
pub struct OverdueDebtorOverviewDto {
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

#[derive(Serialize, ToSchema, Clone)]
pub struct FinanceOverviewDto {
    pub treasury: Vec<orbis_domain::entities::student_fee::TreasuryCurrencyOverview>,
    pub summaries_by_currency: Vec<FinanceCurrencyOverviewDto>,
    pub branch_receivables: Vec<BranchReceivableOverviewDto>,
    pub overdue_debtors: Vec<OverdueDebtorOverviewDto>,
}

#[derive(Deserialize, ToSchema)]
pub struct GenerateFeeRequest {
    pub period_id: Uuid,
    pub student_id: Uuid,
    pub enrollment_id: Option<Uuid>,
    pub fee_template_id: Uuid,
    pub discount_amount: Option<Decimal>,
    pub due_date: Option<NaiveDate>,
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct PaymentDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub fee_id: Option<Uuid>,
    pub enrollment_id: Option<Uuid>,
    pub student_id: Option<Uuid>,
    pub account_id: Uuid,
    pub amount: Decimal,
    pub currency_code: String,
    pub payer_name: Option<String>,
    pub method: String,
    pub reference: Option<String>,
    pub receipt_number: Option<String>,
    pub journal_entry_id: Option<Uuid>,
    pub status: String,
    pub paid_at: DateTime<Utc>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Deserialize, ToSchema)]
pub struct ReceiptAllocationRequest {
    pub account_id: Uuid,
    pub amount: Decimal,
    pub notes: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct ProcessPaymentRequest {
    pub additional_allocations: Option<Vec<ReceiptAllocationRequest>>,
    /// Reuse this UUID unchanged when retrying the same payment request.
    pub idempotency_key: Option<Uuid>,
    pub fee_id: Option<Uuid>,
    pub student_id: Option<Uuid>,
    pub enrollment_id: Option<Uuid>,
    pub account_id: Uuid,
    pub receivable_account_id: Option<Uuid>,
    pub amount: Decimal,
    pub method: String,
    pub payer_name: Option<String>,
    pub payer_phone: Option<String>,
    pub reference: Option<String>,
    pub source: Option<String>,
    pub receipt_number: Option<String>,
    pub payment_date: Option<NaiveDate>,
    pub notes: Option<String>,
    pub currency_code: Option<String>,
    pub org_unit_id: Option<Uuid>,
    pub cost_center_id: Option<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub struct CurrencyDto {
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub symbol: String,
    pub symbol_position: String,
    pub decimal_places: u32,
    pub exchange_rate: Decimal,
    pub is_base: bool,
    pub is_active: bool,
}

#[derive(Deserialize, ToSchema, Clone)]
pub struct CurrencyInput {
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub symbol: String,
    pub symbol_position: String,
    pub decimal_places: u32,
    pub exchange_rate: Decimal,
    pub is_base: bool,
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct JournalEntryLineDto {
    pub id: Uuid,
    pub account_id: Uuid,
    pub debit_amount: Decimal,
    pub credit_amount: Decimal,
    pub currency_code: Option<String>,
    pub exchange_rate: Decimal,
    pub base_debit_amount: Decimal,
    pub base_credit_amount: Decimal,
    pub org_unit_id: Option<Uuid>,
    pub cost_center_id: Option<Uuid>,
    pub line_index: i32,
    pub description: Option<String>,
    pub entity_type: Option<String>,
    pub entity_id: Option<Uuid>,
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct JournalEntryDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub reference_number: String,
    pub accounting_date: NaiveDate,
    pub amount: Decimal,
    pub currency_code: String,
    pub exchange_rate: Decimal,
    pub base_amount: Decimal,
    pub debit_account_id: Uuid,
    pub credit_account_id: Uuid,
    pub description: String,
    pub description_ar: Option<String>,
    pub source_type: String,
    pub source_id: Option<Uuid>,
    pub status: String,
    pub lines: Vec<JournalEntryLineDto>,
    pub is_reversed: bool,
    pub reversed_by: Option<Uuid>,
    pub reversal_reason: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub updated_by: Option<Uuid>,
    pub org_unit_id: Option<Uuid>,
    pub calendar_id: Option<Uuid>,
    pub period_id: Option<Uuid>,
    pub document_type: Option<String>,
    pub version: i32,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateJournalEntryLineRequest {
    pub account_id: Uuid,
    pub debit_amount: Decimal,
    pub credit_amount: Decimal,
    pub currency_code: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub org_unit_id: Option<Uuid>,
    pub cost_center_id: Option<Uuid>,
    pub description: Option<String>,
    pub entity_type: Option<String>,
    pub entity_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateJournalEntryRequest {
    pub reference_number: Option<String>,
    pub accounting_date: Option<NaiveDate>,
    pub amount: Decimal,
    pub currency_code: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub debit_account_id: Uuid,
    pub credit_account_id: Uuid,
    pub org_unit_id: Option<Uuid>,
    pub document_type: Option<String>,
    pub description: String,
    pub description_ar: Option<String>,
    pub lines: Option<Vec<CreateJournalEntryLineRequest>>,
}

#[derive(Deserialize, ToSchema)]
pub struct ReverseJournalRequest {
    pub reason: String,
}

#[derive(Deserialize, ToSchema)]
pub struct RefundStudentFeeRequest {
    pub payment_id: Option<Uuid>,
    pub refund_amount: Decimal,
    pub notes: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct SplitFeeRequest {
    pub num_installments: u32,
    pub due_dates: Vec<NaiveDate>,
}

#[derive(Deserialize, ToSchema)]
pub struct DisbursementLineRequest {
    pub beneficiary_account_id: Uuid,
    pub amount: Decimal,
    pub notes: Option<String>,
    pub cost_center_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
pub struct ProcessDisbursementRequest {
    pub additional_lines: Option<Vec<DisbursementLineRequest>>,
    pub treasury_account_id: Uuid,
    pub beneficiary_account_id: Uuid,
    pub amount: Decimal,
    pub currency_code: Option<String>,
    pub payment_method: Option<String>,
    pub reference: Option<String>,
    pub beneficiary_name: Option<String>,
    pub beneficiary_type: Option<String>,
    pub beneficiary_id: Option<Uuid>,
    pub notes: Option<String>,
    pub voucher_date: Option<NaiveDate>,
    pub org_unit_id: Option<Uuid>,
    pub cost_center_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateSubAccountRequest {
    pub parent_id: Option<Uuid>,
    pub parent_code: Option<String>,
    pub code: Option<String>,
    pub name: String,
    pub name_ar: Option<String>,
    pub entity_type: Option<String>,
    pub entity_id: Option<Uuid>,
    pub currency_code: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct StatementFilterQuery {
    pub account_id: Option<Uuid>,
    pub entity_type: Option<String>,
    pub entity_id: Option<Uuid>,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub currency_code: Option<String>,
    pub currency: Option<String>,
    #[serde(default)]
    pub all_currencies: bool,
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct StatementTransactionItemDto {
    pub id: Uuid,
    pub date: NaiveDate,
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

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct StatementCurrencyBreakdownDto {
    pub currency: String,
    pub opening_balance: Decimal,
    pub total_debit: Decimal,
    pub total_credit: Decimal,
    pub closing_balance: Decimal,
    pub transactions: Vec<StatementTransactionItemDto>,
}

impl From<orbis_app::services::finance_service::StatementTransactionItem>
    for StatementTransactionItemDto
{
    fn from(item: orbis_app::services::finance_service::StatementTransactionItem) -> Self {
        Self {
            id: item.id,
            date: item.date,
            reference_number: item.reference_number,
            source_type: item.source_type,
            source_id: item.source_id,
            description: item.description,
            description_ar: item.description_ar,
            debit: item.debit,
            credit: item.credit,
            running_balance: item.running_balance,
            contra_account_name: item.contra_account_name,
        }
    }
}

#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct StatementResponseDto {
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
    pub transactions: Vec<StatementTransactionItemDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency_breakdown: Option<Vec<StatementCurrencyBreakdownDto>>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct PayrollItemDto {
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

#[derive(Deserialize, ToSchema)]
pub struct PostPayrollRequest {
    pub payroll_period: String,
    pub accounting_date: NaiveDate,
    pub items: Vec<PayrollItemDto>,
}

#[derive(Deserialize, ToSchema)]
pub struct DisbursePayrollRequest {
    pub bank_account_id: Uuid,
    pub payroll_period: String,
    pub amount: Option<Decimal>,
    pub notes: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct SettleGatewayPayoutRequest {
    pub clearing_account_id: Option<Uuid>,
    pub bank_account_id: Uuid,
    pub gross_amount: Decimal,
    pub fee_amount: Decimal,
    pub net_amount: Decimal,
    pub payout_reference: String,
    pub accounting_date: Option<NaiveDate>,
}

#[derive(Deserialize, utoipa::IntoParams)]
pub struct FeeQuery {
    pub enrollment_id: Option<Uuid>,
    pub student_id: Option<Uuid>,
    pub period_id: Option<Uuid>,
    pub org_unit_id: Option<Uuid>,
    pub currency_code: Option<String>,
    pub from_date: Option<NaiveDate>,
    pub to_date: Option<NaiveDate>,
    pub status: Option<String>,
    pub is_overdue: Option<bool>,
    pub search: Option<String>,
    pub sort_by: Option<String>,
    pub sort_dir: Option<String>,
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}

#[derive(Deserialize)]
pub struct PaymentQuery {
    pub fee_id: Option<Uuid>,
    pub student_id: Option<Uuid>,
    pub enrollment_id: Option<Uuid>,
    pub org_unit_id: Option<Uuid>,
    pub currency_code: Option<String>,
    pub method: Option<String>,
    pub from_date: Option<NaiveDate>,
    pub to_date: Option<NaiveDate>,
    pub search: Option<String>,
    pub sort_by: Option<String>,
    pub sort_dir: Option<String>,
    pub page: Option<u64>,
    pub page_size: Option<u64>,
}

fn map_journal_entry_to_dto(entry: JournalEntry) -> JournalEntryDto {
    JournalEntryDto {
        id: entry.id,
        org_id: entry.org_id,
        reference_number: entry.reference_number,
        accounting_date: entry.accounting_date,
        amount: entry.amount,
        currency_code: entry.currency_code,
        exchange_rate: entry.exchange_rate,
        base_amount: entry.base_amount,
        debit_account_id: entry.debit_account_id,
        credit_account_id: entry.credit_account_id,
        description: entry.description,
        description_ar: entry.description_ar,
        source_type: entry.source_type,
        source_id: entry.source_id,
        status: entry.status.to_string(),
        lines: entry
            .lines
            .into_iter()
            .map(|l| JournalEntryLineDto {
                id: l.id,
                account_id: l.account_id,
                debit_amount: l.debit_amount,
                credit_amount: l.credit_amount,
                currency_code: l.currency_code,
                exchange_rate: l.exchange_rate,
                base_debit_amount: l.base_debit_amount,
                base_credit_amount: l.base_credit_amount,
                org_unit_id: l.org_unit_id,
                cost_center_id: l.cost_center_id,
                line_index: l.line_index,
                description: l.description,
                entity_type: l.entity_type,
                entity_id: l.entity_id,
            })
            .collect(),
        is_reversed: entry.is_reversed,
        reversed_by: entry.reversed_by,
        reversal_reason: entry.reversal_reason,
        created_by: entry.created_by,
        created_at: entry.created_at,
        updated_at: entry.updated_at,
        updated_by: entry.updated_by,
        org_unit_id: entry.org_unit_id,
        calendar_id: entry.calendar_id,
        period_id: entry.period_id,
        document_type: entry.document_type,
        version: entry.version,
    }
}

// ── Handlers ────────────────────────────────────────────────────

#[utoipa::path(post, path = "/api/v1/accounts", request_body = CreateAccountRequest,
    responses((status = 201, body = AccountDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn create_account(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<CreateAccountRequest>,
) -> Result<Json<ApiResponse<AccountDto>>, ApiError> {
    let account_type = match p.account_type.to_lowercase().as_str() {
        "liability" => AccountType::Liability,
        "equity" => AccountType::Equity,
        "revenue" => AccountType::Revenue,
        "expense" => AccountType::Expense,
        _ => AccountType::Asset,
    };

    let a = state
        .finance_service
        .create_account(
            &ctx,
            ctx.tenant_id,
            p.code,
            p.name,
            p.name_ar,
            account_type,
            p.sub_type,
            p.currency,
            p.parent_id,
        )
        .await?;
    let is_finance_default = state
        .finance_service
        .fixed_finance_account_ids(ctx.tenant_id)
        .await?
        .contains(&a.id);

    Ok(ApiResponse::ok(AccountDto {
        id: a.id,
        org_id: a.org_id,
        code: a.code,
        name: a.name,
        name_ar: a.name_ar,
        account_type: a.account_type.to_string(),
        sub_type: a.sub_type,
        parent_id: a.parent_id,
        entity_type: a.entity_type,
        entity_id: a.entity_id,
        currency: a.currency_code,
        allow_multi_currency: a.allow_multi_currency,
        org_unit_id: a.org_unit_id,
        is_active: a.is_active,
        is_control_account: a.is_control_account,
        is_system_account: a.is_system_account,
        is_finance_default,
        balances: a.balances,
        created_by: a.created_by,
        updated_by: a.updated_by,
        version: a.version,
        created_at: a.created_at,
        updated_at: a.updated_at,
    }))
}

#[utoipa::path(get, path = "/api/v1/accounts/{id}",
    params(("id" = Uuid, Path, description = "Account ID")),
    responses((status = 200, body = AccountDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn get_account(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<AccountDto>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::FinanceRead)
        .await?;
    let a = state
        .finance_service
        .get_account(ctx.tenant_id, id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("Account {} not found", id)))?;
    let is_finance_default = state
        .finance_service
        .fixed_finance_account_ids(ctx.tenant_id)
        .await?
        .contains(&a.id);

    Ok(ApiResponse::ok(AccountDto {
        id: a.id,
        org_id: a.org_id,
        code: a.code,
        name: a.name,
        name_ar: a.name_ar,
        account_type: a.account_type.to_string(),
        sub_type: a.sub_type,
        parent_id: a.parent_id,
        entity_type: a.entity_type,
        entity_id: a.entity_id,
        currency: a.currency_code,
        allow_multi_currency: a.allow_multi_currency,
        org_unit_id: a.org_unit_id,
        is_active: a.is_active,
        is_control_account: a.is_control_account,
        is_system_account: a.is_system_account,
        is_finance_default,
        balances: a.balances,
        created_by: a.created_by,
        updated_by: a.updated_by,
        version: a.version,
        created_at: a.created_at,
        updated_at: a.updated_at,
    }))
}

#[utoipa::path(patch, path = "/api/v1/accounts/{id}",
    params(("id" = Uuid, Path, description = "Account ID")),
    request_body = UpdateAccountRequest,
    responses((status = 200, body = AccountDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn update_account(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateAccountRequest>,
) -> Result<Json<ApiResponse<AccountDto>>, ApiError> {
    let account_type = match p.account_type.to_lowercase().as_str() {
        "liability" => AccountType::Liability,
        "equity" => AccountType::Equity,
        "revenue" => AccountType::Revenue,
        "expense" => AccountType::Expense,
        _ => AccountType::Asset,
    };

    let a = state
        .finance_service
        .update_account(
            &ctx,
            ctx.tenant_id,
            id,
            p.code,
            p.name,
            p.name_ar,
            account_type,
            p.sub_type,
            p.parent_id,
            p.currency,
            p.is_active.unwrap_or(true),
        )
        .await?;
    let is_finance_default = state
        .finance_service
        .fixed_finance_account_ids(ctx.tenant_id)
        .await?
        .contains(&a.id);

    Ok(ApiResponse::ok(AccountDto {
        id: a.id,
        org_id: a.org_id,
        code: a.code,
        name: a.name,
        name_ar: a.name_ar,
        account_type: a.account_type.to_string(),
        sub_type: a.sub_type,
        parent_id: a.parent_id,
        entity_type: a.entity_type,
        entity_id: a.entity_id,
        currency: a.currency_code,
        allow_multi_currency: a.allow_multi_currency,
        org_unit_id: a.org_unit_id,
        is_active: a.is_active,
        is_control_account: a.is_control_account,
        is_system_account: a.is_system_account,
        is_finance_default,
        balances: a.balances,
        created_by: a.created_by,
        updated_by: a.updated_by,
        version: a.version,
        created_at: a.created_at,
        updated_at: a.updated_at,
    }))
}

#[utoipa::path(delete, path = "/api/v1/accounts/{id}",
    params(("id" = Uuid, Path, description = "Account ID")),
    responses((status = 200, body = bool)), security(("bearer" = [])), tag = "Finance")]
pub async fn delete_account(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    state
        .finance_service
        .delete_account(&ctx, ctx.tenant_id, id)
        .await?;
    Ok(ApiResponse::ok(true))
}

#[utoipa::path(get, path = "/api/v1/accounts",
    responses((status = 200, body = Vec<AccountDto>)), security(("bearer" = [])), tag = "Finance")]
pub async fn list_accounts(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<AccountDto>>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::FinanceRead)
        .await?;
    let accounts = state.finance_service.list_accounts(ctx.tenant_id).await?;
    let fixed_account_ids = state
        .finance_service
        .fixed_finance_account_ids(ctx.tenant_id)
        .await?;
    let dtos = accounts
        .into_iter()
        .map(|a| AccountDto {
            id: a.id,
            org_id: a.org_id,
            code: a.code,
            name: a.name,
            name_ar: a.name_ar,
            account_type: a.account_type.to_string(),
            sub_type: a.sub_type,
            parent_id: a.parent_id,
            entity_type: a.entity_type,
            entity_id: a.entity_id,
            currency: a.currency_code,
            allow_multi_currency: a.allow_multi_currency,
            org_unit_id: a.org_unit_id,
            is_active: a.is_active,
            is_control_account: a.is_control_account,
            is_system_account: a.is_system_account,
            is_finance_default: fixed_account_ids.contains(&a.id),
            balances: a.balances,
            created_by: a.created_by,
            updated_by: a.updated_by,
            version: a.version,
            created_at: a.created_at,
            updated_at: a.updated_at,
        })
        .collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(post, path = "/api/v1/fee-templates", request_body = CreateFeeTemplateRequest,
    responses((status = 201, body = FeeTemplateDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn create_fee_template(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<CreateFeeTemplateRequest>,
) -> Result<Json<ApiResponse<FeeTemplateDto>>, ApiError> {
    let currency_code = match p.currency.filter(|c| !c.trim().is_empty()) {
        Some(c) => c,
        None => state
            .org_repo
            .find_by_id(ctx.tenant_id)
            .await?
            .and_then(|org| org.base_currency_code)
            .unwrap_or_else(|| "YER".to_string()),
    };
    let t = state
        .finance_service
        .create_fee_template(
            &ctx,
            ctx.tenant_id,
            p.code,
            p.name,
            p.name_ar,
            p.category.clone(),
            p.default_amount,
            currency_code,
            p.receivable_account_id,
            p.revenue_account_id,
            p.applicable_levels,
            p.frequency,
            p.is_mandatory,
            p.tax_rate,
            p.is_tax_inclusive,
        )
        .await?;

    Ok(ApiResponse::ok(FeeTemplateDto {
        id: t.id,
        org_id: t.org_id,
        code: t.code,
        name: t.name,
        name_ar: t.name_ar,
        category: t.category,
        default_amount: t.default_amount,
        currency: t.currency_code,
        revenue_account_id: t.revenue_account_id,
        receivable_account_id: t.receivable_account_id,
        applicable_levels: t.applicable_levels,
        applicable_study_modes: t.applicable_study_modes,
        frequency: t.frequency.to_string(),
        is_mandatory: t.is_mandatory,
        is_active: t.is_active,
        tax_rate: t.tax_rate,
        is_tax_inclusive: t.is_tax_inclusive,
        created_at: t.created_at,
        updated_at: t.updated_at,
    }))
}

#[utoipa::path(get, path = "/api/v1/fee-templates",
    responses((status = 200, body = Vec<FeeTemplateDto>)), security(("bearer" = [])), tag = "Finance")]
pub async fn list_fee_templates(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<FeeTemplateDto>>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::FinanceRead)
        .await?;
    let templates = state
        .finance_service
        .list_fee_templates(ctx.tenant_id)
        .await?;
    let dtos = templates
        .into_iter()
        .map(|t| FeeTemplateDto {
            id: t.id,
            org_id: t.org_id,
            code: t.code,
            name: t.name,
            name_ar: t.name_ar,
            category: t.category,
            default_amount: t.default_amount,
            currency: t.currency_code,
            revenue_account_id: t.revenue_account_id,
            receivable_account_id: t.receivable_account_id,
            applicable_levels: t.applicable_levels,
            applicable_study_modes: t.applicable_study_modes,
            frequency: t.frequency.to_string(),
            is_mandatory: t.is_mandatory,
            is_active: t.is_active,
            tax_rate: t.tax_rate,
            is_tax_inclusive: t.is_tax_inclusive,
            created_at: t.created_at,
            updated_at: t.updated_at,
        })
        .collect();
    Ok(ApiResponse::ok(dtos))
}

#[derive(Serialize, ToSchema)]
pub struct BulkFeeSection {
    id: Uuid,
    name: String,
    name_ar: Option<String>,
    level: Option<String>,
}

#[utoipa::path(get, path = "/api/v1/student-fees/bulk",
    responses((status = 200, body = Vec<BulkFeeSection>)), security(("bearer" = [])), tag = "Finance")]
pub async fn bulk_fee_sections(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<BulkFeeSection>>>, ApiError> {
    let sections = state
        .student_service
        .bulk_fee_sections(&ctx)
        .await?
        .into_iter()
        .map(|section| BulkFeeSection {
            id: section.id,
            name: section.name,
            name_ar: section.name_ar,
            level: section.level,
        })
        .collect();
    Ok(ApiResponse::ok(sections))
}

#[derive(Deserialize, ToSchema)]
pub struct BulkFeeRequest {
    template_id: Uuid,
    template_revision: DateTime<Utc>,
    level: Option<String>,
    section_id: Option<Uuid>,
    enrollment_ids: Option<Vec<Uuid>>,
    job_id: Option<Uuid>,
}

#[derive(Serialize, ToSchema)]
#[serde(untagged)]
pub enum BulkFeeResponse {
    Preview { enrollment_ids: Vec<Uuid> },
    Queued { job_id: Uuid },
}

#[utoipa::path(post, path = "/api/v1/student-fees/bulk", request_body = BulkFeeRequest,
    responses((status = 200, body = BulkFeeResponse), (status = 202, body = BulkFeeResponse)),
    security(("bearer" = [])), tag = "Finance")]
pub async fn bulk_fee(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(request): Json<BulkFeeRequest>,
) -> Result<(axum::http::StatusCode, Json<ApiResponse<BulkFeeResponse>>), ApiError> {
    use orbis_infra::repositories::job_persistence::{BulkFeeJobPayload, enqueue_bulk_fee};

    let level = request
        .level
        .as_deref()
        .map(str::trim)
        .filter(|level| !level.is_empty());
    match (request.job_id, request.enrollment_ids) {
        (None, None) => {
            let result = state
                .student_service
                .apply_bulk_fee(
                    &ctx,
                    request.template_id,
                    request.template_revision,
                    level,
                    request.section_id,
                    None,
                    Utc::now(),
                )
                .await?;
            Ok((
                axum::http::StatusCode::OK,
                ApiResponse::ok(BulkFeeResponse::Preview {
                    enrollment_ids: result.enrollment_ids,
                }),
            ))
        }
        (Some(job_id), Some(mut enrollment_ids)) => {
            state
                .permission_checker
                .check(
                    &ctx,
                    orbis_domain::iam::permission::Permission::FinanceWrite,
                )
                .await?;
            enrollment_ids.sort_unstable();
            enrollment_ids.dedup();
            enqueue_bulk_fee(
                &state.db,
                &ctx,
                job_id,
                BulkFeeJobPayload {
                    actor: ctx.actor.clone(),
                    org_unit_path: ctx.org_unit_path.clone(),
                    template_id: request.template_id,
                    template_revision: request.template_revision,
                    level: level.map(str::to_owned),
                    section_id: request.section_id,
                    enrollment_ids,
                },
            )
            .await?;
            state.emit_invalidation(ctx.tenant_id, "jobs", "/api/v1/jobs/active");
            Ok((
                axum::http::StatusCode::ACCEPTED,
                ApiResponse::ok(BulkFeeResponse::Queued { job_id }),
            ))
        }
        _ => Err(ApiError::bad_request(
            "An enrollment selection and operation ID are required to queue billing",
        )),
    }
}

#[utoipa::path(post, path = "/api/v1/student-fees", request_body = GenerateFeeRequest,
    responses((status = 201, body = StudentFeeDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn generate_fee(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<GenerateFeeRequest>,
) -> Result<Json<ApiResponse<StudentFeeDto>>, ApiError> {
    let f = state
        .finance_service
        .generate_student_fee(
            &ctx,
            ctx.tenant_id,
            p.period_id,
            p.student_id,
            p.enrollment_id,
            p.fee_template_id,
            p.discount_amount,
            p.due_date,
        )
        .await?;
    Ok(ApiResponse::ok(StudentFeeDto {
        id: f.id,
        org_id: f.org_id,
        period_id: f.period_id,
        student_id: f.student_id,
        enrollment_id: f.enrollment_id,
        fee_template_id: f.fee_template_id,
        original_amount: f.original_amount,
        discount_amount: f.discount_amount,
        subtotal_amount: f.subtotal_amount,
        tax_rate: f.tax_rate,
        tax_amount: f.tax_amount,
        net_amount: f.net_amount,
        paid_amount: f.paid_amount,
        balance_due: f.balance_due,
        status: f.status.to_string(),
        due_date: f.due_date,
        created_by: f.created_by,
        created_at: f.created_at,
        updated_at: f.updated_at,
    }))
}

async fn authorize_fee_view(
    ctx: &AuthContext,
    state: &AppState,
    student_id: Option<Uuid>,
) -> Result<(), ApiError> {
    use orbis_domain::{errors::DomainError, iam::permission::Permission};

    match state
        .permission_checker
        .check(ctx, Permission::FinanceRead)
        .await
    {
        Ok(()) => return Ok(()),
        Err(DomainError::Forbidden(_) | DomainError::Unauthorized(_)) => {}
        Err(error) => return Err(error.into()),
    }

    let denied = || ApiError::forbidden("Student fee access denied");
    let student_id = student_id.ok_or_else(denied)?;
    let orbis_domain::iam::actor::Actor::User(actor_id) = ctx.actor else {
        return Err(denied());
    };
    let user = state
        .user_repo
        .find_by_id(actor_id)
        .await?
        .filter(|user| user.org_id == ctx.tenant_id && !user.is_deleted)
        .ok_or_else(denied)?;
    let student = state
        .student_repo
        .find_by_id(student_id)
        .await?
        .filter(|student| student.org_id == ctx.tenant_id && !student.is_deleted)
        .ok_or_else(denied)?;
    if student.person_id == user.person_id
        || state
            .student_guardian_repo
            .find_by_student(student_id)
            .await?
            .iter()
            .any(|link| link.guardian_id == user.person_id && link.is_payer)
    {
        return Ok(());
    }
    Err(denied())
}

#[utoipa::path(get, path = "/api/v1/student-fees",
    responses((status = 200, body = StudentFeePageResponse)), security(("bearer" = [])), tag = "Finance")]
pub async fn list_fees(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<FeeQuery>,
) -> Result<Json<ApiResponse<PaginatedList<StudentFeeDto>>>, ApiError> {
    authorize_fee_view(&ctx, &state, q.student_id).await?;
    let page = q.page.unwrap_or(1).max(1);
    let page_size = q.page_size.unwrap_or(50).clamp(1, 100);
    let filter = orbis_domain::queries::filters::StudentFeeFilter {
        ledger_cost_center_id: None,
        student_id: q.student_id,
        enrollment_id: q.enrollment_id,
        fee_template_id: None,
        period_id: q.period_id,
        org_unit_id: q.org_unit_id,
        currency_code: q.currency_code,
        from_date: q.from_date,
        to_date: q.to_date,
        status: q.status,
        is_overdue: q.is_overdue,
        only_unpaid: None,
        search: q.search,
        pagination: Some(orbis_domain::queries::filters::PaginationParams {
            page: Some(page),
            page_size: Some(page_size),
            sort_by: q.sort_by,
            sort_dir: q.sort_dir,
        }),
    };
    let fees = state
        .finance_service
        .list_student_fees(ctx.tenant_id, filter)
        .await?;
    let result = PaginatedList::new(
        fees.items
            .into_iter()
            .map(|f| StudentFeeDto {
                id: f.id,
                org_id: f.org_id,
                period_id: f.period_id,
                student_id: f.student_id,
                enrollment_id: f.enrollment_id,
                fee_template_id: f.fee_template_id,
                original_amount: f.original_amount,
                discount_amount: f.discount_amount,
                subtotal_amount: f.subtotal_amount,
                tax_rate: f.tax_rate,
                tax_amount: f.tax_amount,
                net_amount: f.net_amount,
                paid_amount: f.paid_amount,
                balance_due: f.balance_due,
                status: f.status.to_string(),
                due_date: f.due_date,
                created_by: f.created_by,
                created_at: f.created_at,
                updated_at: f.updated_at,
            })
            .collect(),
        fees.total_count,
        fees.page,
        fees.page_size,
    );
    Ok(ApiResponse::ok(result))
}

#[utoipa::path(get, path = "/api/v1/student-fees/summary", params(FeeQuery),
    responses((status = 200, body = Vec<StudentFeeSummaryDto>)), security(("bearer" = [])), tag = "Finance")]
pub async fn summarize_student_fees(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<FeeQuery>,
) -> Result<Json<ApiResponse<Vec<StudentFeeSummaryDto>>>, ApiError> {
    authorize_fee_view(&ctx, &state, q.student_id).await?;
    let summary = state
        .finance_service
        .summarize_student_fees(
            ctx.tenant_id,
            orbis_domain::queries::filters::StudentFeeFilter {
                student_id: q.student_id,
                org_unit_id: q.org_unit_id,
                currency_code: q.currency_code,
                from_date: q.from_date,
                to_date: q.to_date,
                ..Default::default()
            },
        )
        .await?;
    Ok(ApiResponse::ok(
        summary
            .into_iter()
            .map(|total| StudentFeeSummaryDto {
                currency: total.currency,
                due: total.due,
                paid: total.paid,
                balance: total.balance,
            })
            .collect(),
    ))
}

#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FinanceOverviewQuery {
    pub org_unit_id: Option<Uuid>,
    pub cost_center_id: Option<Uuid>,
    pub currency_code: Option<String>,
    pub from_date: Option<NaiveDate>,
    pub to_date: Option<NaiveDate>,
}

#[utoipa::path(get, path = "/api/v1/finance/overview", params(FinanceOverviewQuery),
    responses((status = 200, body = FinanceOverviewDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn get_finance_overview(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<FinanceOverviewQuery>,
) -> Result<Json<ApiResponse<FinanceOverviewDto>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::FinanceRead)
        .await?;
    if matches!((q.from_date, q.to_date), (Some(from), Some(to)) if from > to) {
        return Err(
            orbis_domain::errors::DomainError::Validation("Invalid date range".into()).into(),
        );
    }
    let overview = state
        .finance_service
        .get_finance_overview(
            ctx.tenant_id,
            orbis_domain::queries::filters::StudentFeeFilter {
                ledger_cost_center_id: q.cost_center_id,
                org_unit_id: q.org_unit_id,
                currency_code: q.currency_code,
                from_date: q.from_date,
                to_date: q.to_date,
                ..Default::default()
            },
        )
        .await?;
    Ok(ApiResponse::ok(FinanceOverviewDto {
        treasury: overview.treasury,
        summaries_by_currency: overview
            .summaries_by_currency
            .into_iter()
            .map(|s| FinanceCurrencyOverviewDto {
                currency: s.currency,
                due: s.due,
                paid: s.paid,
                balance: s.balance,
                receipts_total: s.receipts_total,
                collection_rate: s.collection_rate,
            })
            .collect(),
        branch_receivables: overview
            .branch_receivables
            .into_iter()
            .map(|b| BranchReceivableOverviewDto {
                id: b.id,
                name: b.name,
                name_ar: b.name_ar,
                balance: b.balance,
                currency: b.currency,
            })
            .collect(),
        overdue_debtors: overview
            .overdue_debtors
            .into_iter()
            .map(|d| OverdueDebtorOverviewDto {
                student_id: d.student_id,
                student_number: d.student_number,
                student_name: d.student_name,
                student_name_ar: d.student_name_ar,
                class_name: d.class_name,
                class_name_ar: d.class_name_ar,
                remaining: d.remaining,
                days_late: d.days_late,
                due_date: d.due_date,
                currency: d.currency,
            })
            .collect(),
    }))
}

#[derive(Deserialize)]
pub struct CreateCheckoutLinkRequest {
    #[serde(default)]
    pub notify_fee_payer: bool,
    pub fee_id: Option<Uuid>,
    pub student_id: Option<Uuid>,
    pub enrollment_id: Option<Uuid>,
    pub account_id: Uuid,
    pub receivable_account_id: Option<Uuid>,
    pub amount: Decimal,
    pub additional_allocations: Option<Vec<ReceiptAllocationRequest>>,
    pub method: String,
    pub payer_name: Option<String>,
    pub payer_phone: Option<String>,
    pub notes: Option<String>,
    pub currency_code: Option<String>,
    pub description: Option<String>,
    pub success_url: Option<String>,
    pub cancel_url: Option<String>,
}

#[derive(Serialize)]
pub struct CheckoutLinkResponse {
    #[serde(flatten)]
    pub link: orbis_domain::entities::integration_pipeline::CheckoutLinkResult,
    pub guardian_notification_created: Option<bool>,
}

async fn linked_checkout_payer(
    state: &AppState,
    ctx: &AuthContext,
    request: &CreateCheckoutLinkRequest,
) -> Result<(Uuid, Uuid), ApiError> {
    use orbis_domain::iam::permission::Permission;

    state
        .permission_checker
        .check(ctx, Permission::ProcessPayment)
        .await?;
    let unavailable = || {
        ApiError::bad_request(
            "Select one student account with one active fee payer to deliver a checkout link",
        )
    };
    if request
        .additional_allocations
        .as_ref()
        .is_some_and(|items| !items.is_empty())
    {
        return Err(unavailable());
    }
    let student_id = if let Some(fee_id) = request.fee_id {
        state
            .student_fee_repo
            .find_by_id(fee_id)
            .await?
            .filter(|fee| fee.org_id == ctx.tenant_id)
            .map(|fee| fee.student_id)
    } else if let Some(account_id) = request.receivable_account_id {
        state
            .account_repo
            .find_by_id(account_id)
            .await?
            .filter(|account| {
                account.org_id == ctx.tenant_id && account.entity_type.as_deref() == Some("student")
            })
            .and_then(|account| account.entity_id)
    } else {
        None
    }
    .ok_or_else(unavailable)?;
    state
        .student_repo
        .find_by_id(student_id)
        .await?
        .filter(|student| student.org_id == ctx.tenant_id && !student.is_deleted)
        .ok_or_else(unavailable)?;
    let payer_ids: std::collections::HashSet<_> = state
        .student_guardian_repo
        .find_by_student(student_id)
        .await?
        .into_iter()
        .filter(|link| link.is_payer)
        .map(|link| link.guardian_id)
        .collect();
    if payer_ids.len() != 1 {
        return Err(unavailable());
    }
    let person_id = payer_ids.into_iter().next().ok_or_else(unavailable)?;
    let recipients = state
        .user_repo
        .active_ids_by_person(ctx.tenant_id, person_id)
        .await?;
    let [recipient] = recipients.as_slice() else {
        return Err(unavailable());
    };
    Ok((student_id, *recipient))
}

fn is_hosted_checkout_url(url: &str) -> bool {
    !url.contains('\\')
        && url.parse::<axum::http::Uri>().is_ok_and(|uri| {
            uri.scheme_str() == Some("https")
                && uri.authority().is_some_and(|authority| {
                    !authority.as_str().contains('@') && !authority.host().is_empty()
                })
        })
}

#[cfg(test)]
#[test]
fn hosted_checkout_requires_https_without_credentials() {
    assert!(is_hosted_checkout_url(
        "https://payments.example.test/session/abc?ref=1"
    ));
    assert!(!is_hosted_checkout_url(
        "http://payments.example.test/session/abc"
    ));
    assert!(!is_hosted_checkout_url(
        "https://payments.example.test@other.example.test/session/abc"
    ));
    assert!(!is_hosted_checkout_url(
        "//payments.example.test/session/abc"
    ));
    assert!(!is_hosted_checkout_url("orbis://pay"));
}

pub async fn create_checkout_link(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<CreateCheckoutLinkRequest>,
) -> Result<Json<ApiResponse<CheckoutLinkResponse>>, ApiError> {
    let payer = if p.notify_fee_payer {
        Some(linked_checkout_payer(&state, &ctx, &p).await?)
    } else {
        None
    };
    let requested_amount = p.amount;
    let requested_currency = p
        .currency_code
        .as_deref()
        .unwrap_or_default()
        .to_uppercase();
    let display_amount = format!("{requested_amount} {requested_currency}")
        .trim_end()
        .to_owned();
    let method = match p.method.to_lowercase().as_str() {
        "bank_transfer" => PaymentMethod::BankTransfer,
        "check" => PaymentMethod::Check,
        "credit_card" => PaymentMethod::CreditCard,
        "mada" => PaymentMethod::Mada,
        "apple_pay" => PaymentMethod::ApplePay,
        "cash" => PaymentMethod::Cash,
        _ => PaymentMethod::Other,
    };
    let description = p
        .description
        .filter(|d| !d.trim().is_empty())
        .unwrap_or_else(|| "Orbis Tuition & Fees Payment".to_string());
    let success_url = p
        .success_url
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
        .unwrap_or_else(|| "https://orbis.app/payment/success".to_string());
    let cancel_url = p
        .cancel_url
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
        .unwrap_or_else(|| "https://orbis.app/payment/cancel".to_string());
    let link = state
        .finance_service
        .create_checkout_link_payment(
            &ctx,
            ctx.tenant_id,
            p.fee_id,
            payer.map(|(student_id, _)| student_id).or(p.student_id),
            p.enrollment_id,
            p.account_id,
            p.receivable_account_id,
            p.amount,
            p.additional_allocations
                .unwrap_or_default()
                .into_iter()
                .map(
                    |line| orbis_app::services::finance_service::ReceiptAllocationInput {
                        account_id: line.account_id,
                        amount: line.amount,
                        notes: line.notes,
                    },
                )
                .collect(),
            method,
            p.payer_name,
            p.payer_phone,
            p.notes,
            p.currency_code,
            description,
            success_url,
            cancel_url,
        )
        .await?;
    let guardian_notification_created = if let Some((student_id, recipient_user_id)) = payer {
        if is_hosted_checkout_url(&link.checkout_url) {
            let delivered = state
                .notification_service
                .create(orbis_app::services::CreateNotificationInput {
                    org_id: ctx.tenant_id,
                    recipient_user_id,
                    category: "finance".into(),
                    priority: "normal".into(),
                    title: "School payment request".into(),
                    title_ar: Some("طلب دفع من المدرسة".into()),
                    body: format!(
                        "Requested amount: {display_amount}. Review the details before paying."
                    ),
                    body_ar: Some(format!(
                        "المبلغ المطلوب {display_amount}. راجع التفاصيل في بوابة الدفع قبل التأكيد."
                    )),
                    entity_type: Some("student".into()),
                    entity_id: Some(student_id),
                    action_route: Some(link.checkout_url.clone()),
                    source_event: "GuardianCheckoutLink".into(),
                    correlation_id: format!("guardian-checkout-{}", link.payment_id),
                    expires_at: None,
                })
                .await;
            Some(delivered.is_ok_and(|notification| !notification.is_dismissed))
        } else {
            Some(false)
        }
    } else {
        None
    };
    Ok(ApiResponse::ok(CheckoutLinkResponse {
        link,
        guardian_notification_created,
    }))
}

#[derive(Serialize, ToSchema)]
pub struct MobilePaymentMethodDto {
    pub id: String,
    pub provider_id: String,
    pub display_name: String,
    pub display_name_ar: Option<String>,
    pub supports_checkout_link: bool,
}

#[derive(Serialize, ToSchema)]
pub struct MobileStudentFeeItemDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub period_id: Uuid,
    pub student_id: Uuid,
    pub enrollment_id: Option<Uuid>,
    pub fee_template_id: Uuid,
    pub fee_template_name: Option<String>,
    pub fee_template_name_ar: Option<String>,
    pub fee_category: Option<String>,
    pub original_amount: Decimal,
    pub discount_amount: Decimal,
    pub subtotal_amount: Decimal,
    pub tax_rate: Decimal,
    pub tax_amount: Decimal,
    pub net_amount: Decimal,
    pub paid_amount: Decimal,
    pub balance_due: Decimal,
    pub status: String,
    pub due_date: NaiveDate,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, ToSchema)]
pub struct MobileStudentPaymentDto {
    pub id: Uuid,
    pub fee_id: Option<Uuid>,
    pub amount: Decimal,
    pub currency_code: String,
    pub method: String,
    pub status: String,
    pub paid_at: DateTime<Utc>,
    pub receipt_number: Option<String>,
    pub reference: Option<String>,
    pub payer_name: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct MobileStudentStatementDto {
    pub fees: Vec<MobileStudentFeeItemDto>,
    pub payments: Vec<MobileStudentPaymentDto>,
}

#[derive(Deserialize, ToSchema)]
pub struct MobileCheckoutRequest {
    pub student_id: Uuid,
    pub fee_id: Uuid,
    pub method: String,
    pub success_url: Option<String>,
    pub cancel_url: Option<String>,
}

#[utoipa::path(get, path = "/api/v1/mobile/payment-methods",
    responses((status = 200, body = Vec<MobilePaymentMethodDto>)), security(("bearer" = [])), tag = "Mobile")]
pub async fn list_mobile_payment_methods(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<MobilePaymentMethodDto>>>, ApiError> {
    let capabilities = state
        .integration_resolver
        .discover_capabilities(ctx.tenant_id, Some("payment-gateway"))
        .await?;

    let mut seen = std::collections::HashSet::new();
    let mut methods = Vec::new();
    for cap in capabilities {
        if !seen.insert(cap.method_id.clone()) {
            continue;
        }
        methods.push(MobilePaymentMethodDto {
            id: cap.method_id,
            provider_id: cap.provider_id,
            display_name: cap.display_name,
            display_name_ar: if cap.display_name_ar.trim().is_empty() {
                None
            } else {
                Some(cap.display_name_ar)
            },
            supports_checkout_link: true,
        });
    }

    Ok(ApiResponse::ok(methods))
}

#[utoipa::path(get, path = "/api/v1/mobile/students/{student_id}/statement",
    params(("student_id" = Uuid, Path, description = "Student ID")),
    responses((status = 200, body = MobileStudentStatementDto)), security(("bearer" = [])), tag = "Mobile")]
pub async fn get_mobile_student_statement(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(student_id): Path<Uuid>,
) -> Result<Json<ApiResponse<MobileStudentStatementDto>>, ApiError> {
    authorize_fee_view(&ctx, &state, Some(student_id)).await?;

    let fee_filter = orbis_domain::queries::filters::StudentFeeFilter {
        student_id: Some(student_id),
        pagination: Some(orbis_domain::queries::filters::PaginationParams {
            page: Some(1),
            page_size: Some(100),
            sort_by: None,
            sort_dir: None,
        }),
        ..Default::default()
    };
    let payment_filter = orbis_domain::queries::filters::PaymentFilter {
        student_id: Some(student_id),
        pagination: Some(orbis_domain::queries::filters::PaginationParams {
            page: Some(1),
            page_size: Some(100),
            sort_by: None,
            sort_dir: None,
        }),
        ..Default::default()
    };

    let (fees_page, templates, payments_page) = tokio::try_join!(
        state
            .finance_service
            .list_student_fees(ctx.tenant_id, fee_filter),
        state.finance_service.list_fee_templates(ctx.tenant_id),
        state
            .finance_service
            .list_payments(ctx.tenant_id, payment_filter, None, None),
    )?;

    let tpl_map: std::collections::HashMap<_, _> =
        templates.into_iter().map(|t| (t.id, t)).collect();

    let fees = fees_page
        .items
        .into_iter()
        .map(|f| {
            let tpl = tpl_map.get(&f.fee_template_id);
            MobileStudentFeeItemDto {
                id: f.id,
                org_id: f.org_id,
                period_id: f.period_id,
                student_id: f.student_id,
                enrollment_id: f.enrollment_id,
                fee_template_id: f.fee_template_id,
                fee_template_name: tpl.map(|t| t.name.clone()),
                fee_template_name_ar: tpl.and_then(|t| t.name_ar.clone()),
                fee_category: tpl.map(|t| t.category.clone()),
                original_amount: f.original_amount,
                discount_amount: f.discount_amount,
                subtotal_amount: f.subtotal_amount,
                tax_rate: f.tax_rate,
                tax_amount: f.tax_amount,
                net_amount: f.net_amount,
                paid_amount: f.paid_amount,
                balance_due: f.balance_due,
                status: f.status.to_string(),
                due_date: f.due_date,
                created_at: f.created_at,
                updated_at: f.updated_at,
            }
        })
        .collect();

    let payments = payments_page
        .items
        .into_iter()
        .map(|p| MobileStudentPaymentDto {
            id: p.id,
            fee_id: p.fee_id,
            amount: p.amount,
            currency_code: p.currency_code,
            method: p.method.to_string(),
            status: "posted".to_string(),
            paid_at: p.paid_at,
            receipt_number: p.receipt_number,
            reference: p.reference,
            payer_name: p.payer_name,
        })
        .collect();

    Ok(ApiResponse::ok(MobileStudentStatementDto {
        fees,
        payments,
    }))
}

#[utoipa::path(post, path = "/api/v1/mobile/payments/checkout",
    request_body = MobileCheckoutRequest,
    responses((status = 200, body = orbis_domain::entities::integration_pipeline::CheckoutLinkResult)), security(("bearer" = [])), tag = "Mobile")]
pub async fn create_mobile_checkout(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<MobileCheckoutRequest>,
) -> Result<
    Json<ApiResponse<orbis_domain::entities::integration_pipeline::CheckoutLinkResult>>,
    ApiError,
> {
    authorize_fee_view(&ctx, &state, Some(p.student_id)).await?;

    let capabilities = state
        .integration_resolver
        .discover_capabilities(ctx.tenant_id, Some("payment-gateway"))
        .await?;

    let method_lower = p.method.to_lowercase();
    if !capabilities
        .iter()
        .any(|c| c.method_id.to_lowercase() == method_lower)
    {
        return Err(ApiError::bad_request(
            "Selected electronic payment gateway is not enabled for this organization",
        ));
    }

    let fee_filter = orbis_domain::queries::filters::StudentFeeFilter {
        student_id: Some(p.student_id),
        pagination: Some(orbis_domain::queries::filters::PaginationParams {
            page: Some(1),
            page_size: Some(100),
            sort_by: None,
            sort_dir: None,
        }),
        ..Default::default()
    };
    let (fees_page, templates) = tokio::try_join!(
        state
            .finance_service
            .list_student_fees(ctx.tenant_id, fee_filter),
        state.finance_service.list_fee_templates(ctx.tenant_id),
    )?;

    let fee = fees_page
        .items
        .into_iter()
        .find(|f| f.id == p.fee_id)
        .ok_or_else(|| ApiError::not_found("Student fee not found"))?;

    if fee.balance_due <= Decimal::ZERO {
        return Err(ApiError::bad_request("This fee has no remaining balance"));
    }

    let tpl = templates
        .into_iter()
        .find(|t| t.id == fee.fee_template_id)
        .ok_or_else(|| ApiError::not_found("Fee template not found"))?;

    let method = match method_lower.as_str() {
        "credit_card" => PaymentMethod::CreditCard,
        "mada" => PaymentMethod::Mada,
        "apple_pay" => PaymentMethod::ApplePay,
        _ => PaymentMethod::Other,
    };

    let success_url = p
        .success_url
        .filter(|u| u.starts_with("https://"))
        .unwrap_or_else(|| "https://orbis.app/payment/success".to_string());
    let cancel_url = p
        .cancel_url
        .filter(|u| u.starts_with("https://"))
        .unwrap_or_else(|| "https://orbis.app/payment/cancel".to_string());

    let link = state
        .finance_service
        .create_checkout_link_payment(
            &ctx,
            ctx.tenant_id,
            Some(fee.id),
            Some(fee.student_id),
            fee.enrollment_id,
            tpl.revenue_account_id,
            Some(tpl.receivable_account_id),
            fee.balance_due,
            vec![],
            method,
            None,
            None,
            None,
            Some(tpl.currency_code),
            tpl.name,
            success_url,
            cancel_url,
        )
        .await?;

    Ok(ApiResponse::ok(link))
}

#[utoipa::path(post, path = "/api/v1/payments", request_body = ProcessPaymentRequest,
    responses((status = 201, body = PaymentDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn process_payment(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<ProcessPaymentRequest>,
) -> Result<Json<ApiResponse<PaymentDto>>, ApiError> {
    let method = match p.method.to_lowercase().as_str() {
        "bank_transfer" => PaymentMethod::BankTransfer,
        "check" => PaymentMethod::Check,
        "credit_card" => PaymentMethod::CreditCard,
        "mada" => PaymentMethod::Mada,
        "apple_pay" => PaymentMethod::ApplePay,
        "cash" => PaymentMethod::Cash,
        _ => PaymentMethod::Other,
    };

    let pay = state
        .finance_service
        .process_payment_with_dimensions(
            &ctx,
            ctx.tenant_id,
            p.fee_id,
            p.student_id,
            p.enrollment_id,
            p.account_id,
            p.receivable_account_id,
            p.amount,
            p.additional_allocations
                .unwrap_or_default()
                .into_iter()
                .map(
                    |line| orbis_app::services::finance_service::ReceiptAllocationInput {
                        account_id: line.account_id,
                        amount: line.amount,
                        notes: line.notes,
                    },
                )
                .collect(),
            method,
            p.payer_name,
            p.payer_phone,
            p.reference,
            p.source,
            p.receipt_number,
            p.payment_date,
            p.notes,
            p.idempotency_key,
            p.currency_code,
            p.org_unit_id,
            p.cost_center_id,
        )
        .await?;

    Ok(ApiResponse::ok(PaymentDto {
        id: pay.id,
        org_id: pay.org_id,
        fee_id: pay.fee_id,
        enrollment_id: pay.enrollment_id,
        student_id: pay.student_id,
        account_id: pay.account_id,
        amount: pay.amount,
        currency_code: pay.currency_code,
        payer_name: pay.payer_name,
        method: pay.method.to_string(),
        reference: pay.reference,
        receipt_number: pay.receipt_number,
        journal_entry_id: pay.journal_entry_id,
        status: "posted".into(),
        paid_at: pay.paid_at,
        created_by: pay.created_by,
        created_at: pay.created_at,
        updated_at: pay.updated_at,
    }))
}

#[utoipa::path(get, path = "/api/v1/payments/attempts/{id}",
    params(("id" = Uuid, Path, description = "Payment attempt ID")),
    responses((status = 200, description = "Gateway payment reconciliation status")),
    security(("bearer" = [])), tag = "Finance")]
pub async fn gateway_payment_status(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<serde_json::Value>>, ApiError> {
    let status = state
        .finance_service
        .gateway_payment_status(&ctx, id)
        .await?;
    Ok(ApiResponse::ok(serde_json::json!({"status": status})))
}

#[utoipa::path(get, path = "/api/v1/payments",
    responses((status = 200, body = PaymentPageResponse)), security(("bearer" = [])), tag = "Finance")]
pub async fn list_payments(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<PaymentQuery>,
) -> Result<Json<ApiResponse<PaginatedList<PaymentDto>>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::FinanceRead)
        .await?;
    let page = q.page.unwrap_or(1).max(1);
    let page_size = q.page_size.unwrap_or(50).clamp(1, 100);
    let method = q
        .method
        .as_deref()
        .map(|method| match method.to_lowercase().as_str() {
            "bank_transfer" | "bank" => Ok(PaymentMethod::BankTransfer),
            "check" | "cheque" => Ok(PaymentMethod::Check),
            "credit_card" | "card" => Ok(PaymentMethod::CreditCard),
            "mada" => Ok(PaymentMethod::Mada),
            "apple_pay" | "applepay" => Ok(PaymentMethod::ApplePay),
            "cash" => Ok(PaymentMethod::Cash),
            "other" => Ok(PaymentMethod::Other),
            _ => Err(ApiError::bad_request(format!(
                "Invalid payment method filter: {method}"
            ))),
        })
        .transpose()?;
    let filter = orbis_domain::queries::filters::PaymentFilter {
        student_id: q.student_id,
        enrollment_id: q.enrollment_id,
        fee_id: q.fee_id,
        org_unit_id: q.org_unit_id,
        currency_code: q.currency_code,
        method,
        search: q.search,
        pagination: Some(orbis_domain::queries::filters::PaginationParams {
            page: Some(page),
            page_size: Some(page_size),
            sort_by: q.sort_by,
            sort_dir: q.sort_dir,
        }),
        ..Default::default()
    };
    let payments = state
        .finance_service
        .list_payments(ctx.tenant_id, filter, q.from_date, q.to_date)
        .await?;
    use orbis_infra::models::journal_entry;
    use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
    let journal_ids: Vec<_> = payments
        .items
        .iter()
        .filter_map(|payment| payment.journal_entry_id)
        .collect();
    let journals: std::collections::HashMap<_, _> = if journal_ids.is_empty() {
        Default::default()
    } else {
        journal_entry::Entity::find()
            .filter(journal_entry::Column::OrgId.eq(ctx.tenant_id))
            .filter(journal_entry::Column::Id.is_in(journal_ids))
            .all(&state.db)
            .await
            .map_err(|error| ApiError::internal(error.to_string()))?
            .into_iter()
            .map(|entry| (entry.id, entry))
            .collect()
    };
    let result = PaginatedList::new(
        payments
            .items
            .into_iter()
            .map(|p| PaymentDto {
                id: p.id,
                org_id: p.org_id,
                fee_id: p.fee_id,
                enrollment_id: p.enrollment_id,
                student_id: p.student_id,
                account_id: p.account_id,
                amount: p.amount,
                currency_code: p.currency_code,
                payer_name: p.payer_name,
                method: p.method.to_string(),
                reference: p.reference,
                receipt_number: p.receipt_number,
                journal_entry_id: p.journal_entry_id,
                status: match p.journal_entry_id.and_then(|id| journals.get(&id)) {
                    Some(journal) if journal.is_reversed == Some(true) => "corrected".into(),
                    Some(journal) => journal.status.clone().unwrap_or_else(|| "unposted".into()),
                    None => "unposted".into(),
                },
                paid_at: p.paid_at,
                created_by: p.created_by,
                created_at: p.created_at,
                updated_at: p.updated_at,
            })
            .collect(),
        payments.total_count,
        payments.page,
        payments.page_size,
    );
    Ok(ApiResponse::ok(result))
}

#[utoipa::path(get, path = "/api/v1/currencies",
    responses((status = 200, body = Vec<CurrencyDto>)), security(("bearer" = [])), tag = "Finance")]
pub async fn list_currencies(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<CurrencyDto>>>, ApiError> {
    let (_, organization, currencies) = tokio::try_join!(
        async {
            state
                .permission_checker
                .check(&ctx, orbis_domain::iam::permission::Permission::FinanceRead)
                .await
                .map_err(ApiError::from)
        },
        async {
            state
                .org_repo
                .find_by_id(ctx.tenant_id)
                .await
                .map_err(ApiError::from)
        },
        async {
            state
                .currency_repo
                .find_by_org(ctx.tenant_id)
                .await
                .map_err(ApiError::from)
        },
    )?;
    let organization = organization.ok_or_else(|| ApiError::not_found("Organization not found"))?;
    let base_code = organization
        .base_currency_code
        .unwrap_or_else(|| "YER".to_string());

    let mut join_set = tokio::task::JoinSet::new();
    for (idx, c) in currencies.iter().enumerate() {
        if !c.is_base {
            let repo = std::sync::Arc::clone(&state.currency_repo);
            let tenant_id = ctx.tenant_id;
            let from = base_code.clone();
            let to = c.code.clone();
            join_set.spawn(async move {
                let rate = repo
                    .get_exchange_rate(tenant_id, &from, &to)
                    .await
                    .map_err(ApiError::from)?
                    .map(|r| r.rate)
                    .unwrap_or(Decimal::ONE);
                Ok::<(usize, Decimal), ApiError>((idx, rate))
            });
        }
    }
    let mut rates = vec![Decimal::ONE; currencies.len()];
    while let Some(res) = join_set.join_next().await {
        let (idx, rate) = res.map_err(|e| ApiError::internal(e.to_string()))??;
        rates[idx] = rate;
    }

    let dtos = currencies
        .into_iter()
        .enumerate()
        .map(|(idx, c)| CurrencyDto {
            code: c.code,
            name: c.name,
            name_ar: c.name_ar,
            symbol: c.symbol,
            symbol_position: c.symbol_position,
            decimal_places: c.decimal_places,
            exchange_rate: rates[idx],
            is_base: c.is_base,
            is_active: c.is_active,
        })
        .collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(post, path = "/api/v1/currencies",
    request_body = CurrencyInput,
    responses((status = 200, body = ())), security(("bearer" = [])), tag = "Finance")]
pub async fn create_currency(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(request): Json<CurrencyInput>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    save_currency(ctx, state, request, false).await?;
    Ok(ApiResponse::ok(()))
}

#[utoipa::path(patch, path = "/api/v1/currencies/{code}",
    params(("code" = String, Path, description = "Currency ISO code")),
    request_body = CurrencyInput,
    responses((status = 200, body = ())), security(("bearer" = [])), tag = "Finance")]
pub async fn update_currency(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(code): Path<String>,
    Json(mut request): Json<CurrencyInput>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    request.code = code;
    save_currency(ctx, state, request, true).await?;
    Ok(ApiResponse::ok(()))
}

async fn save_currency(
    ctx: AuthContext,
    state: AppState,
    request: CurrencyInput,
    updating: bool,
) -> Result<(), ApiError> {
    state
        .permission_checker
        .check(
            &ctx,
            orbis_domain::iam::permission::Permission::FinanceWrite,
        )
        .await?;
    if request.is_base {
        state
            .permission_checker
            .check(
                &ctx,
                orbis_domain::iam::permission::Permission::OrganizationWrite,
            )
            .await?;
    }
    let code = request.code.trim().to_ascii_uppercase();
    if !(2..=3).contains(&code.len())
        || !code.bytes().all(|byte| byte.is_ascii_alphabetic())
        || request.name.trim().is_empty()
        || request.symbol.trim().is_empty()
        || !matches!(request.symbol_position.as_str(), "before" | "after")
        || request.decimal_places > 4
        || request.exchange_rate <= Decimal::ZERO
    {
        return Err(ApiError::bad_request("Invalid currency details"));
    }

    let existing = state
        .currency_repo
        .find_by_code(ctx.tenant_id, &code)
        .await?;
    if updating && existing.is_none() {
        return Err(ApiError::not_found(format!("Currency {code} not found")));
    }
    if !updating && existing.is_some() {
        return Err(ApiError::conflict(format!(
            "Currency {code} already exists"
        )));
    }

    let organization = state
        .org_repo
        .find_by_id(ctx.tenant_id)
        .await?
        .ok_or_else(|| ApiError::not_found("Organization not found"))?;
    if !request.is_base
        && organization
            .base_currency_code
            .as_deref()
            .map_or(true, |base_code| base_code.eq_ignore_ascii_case(&code))
    {
        return Err(ApiError::bad_request(
            "Choose a different base currency before changing this currency",
        ));
    }

    let currency = orbis_domain::entities::currency::Currency {
        code: code.clone(),
        org_id: ctx.tenant_id,
        name: request.name.trim().to_string(),
        name_ar: request
            .name_ar
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string),
        symbol: request.symbol.trim().to_string(),
        symbol_position: request.symbol_position,
        decimal_places: request.decimal_places,
        is_base: request.is_base,
        is_active: true,
        updated_at: Utc::now(),
    };
    if request.is_base {
        state
            .currency_repo
            .save_base_currency(&ctx, &currency)
            .await?;
    } else {
        let base_code = organization
            .base_currency_code
            .as_deref()
            .ok_or_else(|| ApiError::bad_request("A base currency is required"))?;
        let now = Utc::now();
        state
            .currency_repo
            .save_currency_with_rate(
                &ctx,
                &currency,
                &orbis_domain::entities::exchange_rate::ExchangeRate {
                    id: Uuid::new_v4(),
                    org_id: ctx.tenant_id,
                    from_currency: base_code.to_string(),
                    to_currency: code,
                    rate: request.exchange_rate,
                    effective_date: now,
                    created_at: now,
                },
            )
            .await?;
    }
    Ok(())
}

#[utoipa::path(get, path = "/api/v1/journal-entries",
    responses((status = 200, body = Vec<JournalEntryDto>)), security(("bearer" = [])), tag = "Finance")]
pub async fn list_journal_entries(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<JournalEntryDto>>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::FinanceRead)
        .await?;
    let entries = state.journal_entry_repo.find_by_org(ctx.tenant_id).await?;
    let dtos = entries.into_iter().map(map_journal_entry_to_dto).collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(get, path = "/api/v1/journal-entries/{id}",
    params(("id" = Uuid, Path, description = "Journal Entry ID")),
    responses((status = 200, body = JournalEntryDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn get_journal_entry(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<JournalEntryDto>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::FinanceRead)
        .await?;
    let entry = state
        .journal_entry_repo
        .find_by_id(id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("Journal entry {} not found", id)))?;

    if entry.org_id != ctx.tenant_id {
        return Err(ApiError::unauthorized("Organization mismatch"));
    }

    Ok(ApiResponse::ok(map_journal_entry_to_dto(entry)))
}

#[utoipa::path(post, path = "/api/v1/journal-entries", request_body = CreateJournalEntryRequest,
    responses((status = 201, body = JournalEntryDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn create_journal_entry(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<CreateJournalEntryRequest>,
) -> Result<Json<ApiResponse<JournalEntryDto>>, ApiError> {
    let now = Utc::now();
    let user_id = ctx.user_id();

    let entry_currency = p.currency_code.unwrap_or_else(|| "SAR".into());
    let entry_rate = p.exchange_rate.unwrap_or(Decimal::ONE);
    let lines: Vec<JournalEntryLine> = match p.lines {
        Some(ls) if !ls.is_empty() => ls
            .into_iter()
            .enumerate()
            .map(|(idx, l)| {
                let rate = l.exchange_rate.unwrap_or(entry_rate);
                JournalEntryLine {
                    id: Uuid::new_v4(),
                    account_id: l.account_id,
                    debit_amount: l.debit_amount,
                    credit_amount: l.credit_amount,
                    currency_code: l.currency_code.or_else(|| Some(entry_currency.clone())),
                    exchange_rate: rate,
                    base_debit_amount: l.debit_amount * rate,
                    base_credit_amount: l.credit_amount * rate,
                    org_unit_id: l.org_unit_id.or(p.org_unit_id),
                    cost_center_id: l.cost_center_id,
                    line_index: idx as i32 + 1,
                    description: l.description,
                    entity_type: l.entity_type,
                    entity_id: l.entity_id,
                }
            })
            .collect(),
        _ => vec![
            JournalEntryLine {
                id: Uuid::new_v4(),
                account_id: p.debit_account_id,
                debit_amount: p.amount,
                credit_amount: Decimal::ZERO,
                currency_code: Some(entry_currency.clone()),
                exchange_rate: entry_rate,
                base_debit_amount: p.amount * entry_rate,
                base_credit_amount: Decimal::ZERO,
                org_unit_id: p.org_unit_id,
                cost_center_id: None,
                line_index: 1,
                description: Some(p.description.clone()),
                entity_type: None,
                entity_id: None,
            },
            JournalEntryLine {
                id: Uuid::new_v4(),
                account_id: p.credit_account_id,
                debit_amount: Decimal::ZERO,
                credit_amount: p.amount,
                currency_code: Some(entry_currency.clone()),
                exchange_rate: entry_rate,
                base_debit_amount: Decimal::ZERO,
                base_credit_amount: p.amount * entry_rate,
                org_unit_id: p.org_unit_id,
                cost_center_id: None,
                line_index: 2,
                description: Some(p.description.clone()),
                entity_type: None,
                entity_id: None,
            },
        ],
    };

    let accounting_date = match p.accounting_date {
        Some(date) => date,
        None => {
            state
                .finance_service
                .current_financial_date(ctx.tenant_id)
                .await?
        }
    };
    let calendar_id = state
        .finance_service
        .validate_and_resolve_calendar(ctx.tenant_id, accounting_date)
        .await?;

    let entry = JournalEntry {
        id: Uuid::new_v4(),
        org_id: ctx.tenant_id,
        reference_number: p
            .reference_number
            .unwrap_or_else(|| format!("JV-{}", Utc::now().timestamp_millis())),
        accounting_date,
        amount: p.amount,
        currency_code: entry_currency,
        exchange_rate: entry_rate,
        base_amount: p.amount * entry_rate,
        debit_account_id: p.debit_account_id,
        credit_account_id: p.credit_account_id,
        description: p.description,
        description_ar: p.description_ar,
        source_type: "manual".into(),
        source_id: None,
        status: JournalPostingStatus::Posted,
        lines,
        is_reversed: false,
        reversed_by: None,
        reversal_reason: None,
        created_by: user_id,
        created_at: now,
        updated_at: now,
        updated_by: user_id,
        org_unit_id: p.org_unit_id,
        calendar_id,
        period_id: None,
        document_type: p.document_type.or_else(|| Some("manual".into())),
        version: 1,
    };

    let entry = state
        .finance_service
        .create_manual_journal_entry(&ctx, ctx.tenant_id, entry)
        .await?;

    Ok(ApiResponse::ok(map_journal_entry_to_dto(entry)))
}

#[utoipa::path(post, path = "/api/v1/journal-entries/{id}/reverse",
    params(("id" = Uuid, Path, description = "Journal Entry ID")),
    request_body = ReverseJournalRequest,
    responses((status = 200, body = JournalEntryDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn reverse_journal_entry(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<ReverseJournalRequest>,
) -> Result<Json<ApiResponse<JournalEntryDto>>, ApiError> {
    let reversing = state
        .finance_service
        .reverse_journal_entry(&ctx, ctx.tenant_id, id, p.reason)
        .await?;

    Ok(ApiResponse::ok(map_journal_entry_to_dto(reversing)))
}

#[utoipa::path(post, path = "/api/v1/student-fees/{id}/split",
    params(("id" = Uuid, Path, description = "Student Fee ID")),
    request_body = SplitFeeRequest,
    responses((status = 200, body = Vec<StudentFeeDto>)), security(("bearer" = [])), tag = "Finance")]
pub async fn split_fee(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<SplitFeeRequest>,
) -> Result<Json<ApiResponse<Vec<StudentFeeDto>>>, ApiError> {
    let created = state
        .finance_service
        .split_fee_into_installments(&ctx, ctx.tenant_id, id, p.num_installments, p.due_dates)
        .await?;

    let dtos = created
        .into_iter()
        .map(|f| StudentFeeDto {
            id: f.id,
            org_id: f.org_id,
            period_id: f.period_id,
            student_id: f.student_id,
            enrollment_id: f.enrollment_id,
            fee_template_id: f.fee_template_id,
            original_amount: f.original_amount,
            discount_amount: f.discount_amount,
            subtotal_amount: f.subtotal_amount,
            tax_rate: f.tax_rate,
            tax_amount: f.tax_amount,
            net_amount: f.net_amount,
            paid_amount: f.paid_amount,
            balance_due: f.balance_due,
            status: f.status.to_string(),
            due_date: f.due_date,
            created_by: f.created_by,
            created_at: f.created_at,
            updated_at: f.updated_at,
        })
        .collect();

    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(post, path = "/api/v1/student-fees/{id}/refund",
    params(("id" = Uuid, Path, description = "Student Fee ID")),
    request_body = RefundStudentFeeRequest,
    responses((status = 200, body = StudentFeeDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn refund_fee(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<RefundStudentFeeRequest>,
) -> Result<Json<ApiResponse<StudentFeeDto>>, ApiError> {
    let f = state
        .finance_service
        .refund_student_fee(
            &ctx,
            ctx.tenant_id,
            id,
            p.refund_amount,
            p.payment_id,
            p.notes,
        )
        .await?;

    Ok(ApiResponse::ok(StudentFeeDto {
        id: f.id,
        org_id: f.org_id,
        period_id: f.period_id,
        student_id: f.student_id,
        enrollment_id: f.enrollment_id,
        fee_template_id: f.fee_template_id,
        original_amount: f.original_amount,
        discount_amount: f.discount_amount,
        subtotal_amount: f.subtotal_amount,
        tax_rate: f.tax_rate,
        tax_amount: f.tax_amount,
        net_amount: f.net_amount,
        paid_amount: f.paid_amount,
        balance_due: f.balance_due,
        status: f.status.to_string(),
        due_date: f.due_date,
        created_by: f.created_by,
        created_at: f.created_at,
        updated_at: f.updated_at,
    }))
}

#[utoipa::path(get, path = "/api/v1/fee-templates/{id}",
    params(("id" = Uuid, Path, description = "Fee Template ID")),
    responses((status = 200, body = FeeTemplateDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn get_fee_template(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<FeeTemplateDto>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::FinanceRead)
        .await?;
    let t = state
        .finance_service
        .get_fee_template(ctx.tenant_id, id)
        .await?
        .ok_or_else(|| ApiError::not_found(format!("Fee template {} not found", id)))?;

    Ok(ApiResponse::ok(FeeTemplateDto {
        id: t.id,
        org_id: t.org_id,
        code: t.code,
        name: t.name,
        name_ar: t.name_ar,
        category: t.category,
        default_amount: t.default_amount,
        currency: t.currency_code,
        revenue_account_id: t.revenue_account_id,
        receivable_account_id: t.receivable_account_id,
        applicable_levels: t.applicable_levels,
        applicable_study_modes: t.applicable_study_modes,
        frequency: t.frequency.to_string(),
        is_mandatory: t.is_mandatory,
        is_active: t.is_active,
        tax_rate: t.tax_rate,
        is_tax_inclusive: t.is_tax_inclusive,
        created_at: t.created_at,
        updated_at: t.updated_at,
    }))
}

#[utoipa::path(patch, path = "/api/v1/fee-templates/{id}",
    params(("id" = Uuid, Path, description = "Fee Template ID")),
    request_body = UpdateFeeTemplateRequest,
    responses((status = 200, body = FeeTemplateDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn update_fee_template(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateFeeTemplateRequest>,
) -> Result<Json<ApiResponse<FeeTemplateDto>>, ApiError> {
    let t = state
        .finance_service
        .update_fee_template(
            &ctx,
            ctx.tenant_id,
            id,
            p.code,
            p.name,
            p.name_ar,
            p.category,
            p.default_amount,
            p.currency,
            p.revenue_account_id,
            p.receivable_account_id,
            p.applicable_levels,
            p.frequency,
            p.is_mandatory,
            p.is_active,
            p.tax_rate,
            p.is_tax_inclusive,
        )
        .await?;

    Ok(ApiResponse::ok(FeeTemplateDto {
        id: t.id,
        org_id: t.org_id,
        code: t.code,
        name: t.name,
        name_ar: t.name_ar,
        category: t.category,
        default_amount: t.default_amount,
        currency: t.currency_code,
        revenue_account_id: t.revenue_account_id,
        receivable_account_id: t.receivable_account_id,
        applicable_levels: t.applicable_levels,
        applicable_study_modes: t.applicable_study_modes,
        frequency: t.frequency.to_string(),
        is_mandatory: t.is_mandatory,
        is_active: t.is_active,
        tax_rate: t.tax_rate,
        is_tax_inclusive: t.is_tax_inclusive,
        created_at: t.created_at,
        updated_at: t.updated_at,
    }))
}

#[utoipa::path(delete, path = "/api/v1/fee-templates/{id}",
    params(("id" = Uuid, Path, description = "Fee Template ID")),
    responses((status = 200, body = bool)), security(("bearer" = [])), tag = "Finance")]
pub async fn delete_fee_template(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    state
        .finance_service
        .delete_fee_template(&ctx, ctx.tenant_id, id)
        .await?;
    Ok(ApiResponse::ok(true))
}

#[utoipa::path(get, path = "/api/v1/discount-templates",
    responses((status = 200, body = Vec<DiscountTemplateDto>)), security(("bearer" = [])), tag = "Finance")]
pub async fn list_discount_templates(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<DiscountTemplateDto>>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::FinanceRead)
        .await?;
    let templates = state
        .finance_service
        .list_discount_templates(ctx.tenant_id)
        .await?;
    let dtos = templates
        .into_iter()
        .map(|t| DiscountTemplateDto {
            id: t.id,
            org_id: t.org_id,
            code: t.code,
            name: t.name,
            name_ar: t.name_ar,
            discount_type: match t.discount_type {
                orbis_domain::entities::discount_template::DiscountType::Percentage => {
                    "percentage".into()
                }
                orbis_domain::entities::discount_template::DiscountType::FixedAmount => {
                    "fixed_amount".into()
                }
            },
            value: t.value,
            eligibility_rules: t.eligibility_rules,
            is_approval_required: t.is_approval_required,
            is_auto_apply: t.is_auto_apply,
            is_stackable: t.is_stackable,
            priority: t.priority,
            is_active: t.is_active,
            created_at: t.created_at,
            updated_at: t.updated_at,
        })
        .collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(post, path = "/api/v1/discount-templates", request_body = CreateDiscountTemplateRequest,
    responses((status = 201, body = DiscountTemplateDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn create_discount_template(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<CreateDiscountTemplateRequest>,
) -> Result<Json<ApiResponse<DiscountTemplateDto>>, ApiError> {
    let dtype = match p.discount_type.to_lowercase().as_str() {
        "percentage" | "percent" => {
            orbis_domain::entities::discount_template::DiscountType::Percentage
        }
        _ => orbis_domain::entities::discount_template::DiscountType::FixedAmount,
    };

    let t = state
        .finance_service
        .create_discount_template(
            &ctx,
            ctx.tenant_id,
            p.code,
            p.name,
            p.name_ar,
            dtype,
            p.value,
            p.eligibility_rules,
            p.is_approval_required.unwrap_or(false),
            p.is_auto_apply.unwrap_or(false),
            p.is_stackable.unwrap_or(false),
            p.priority.unwrap_or(1),
        )
        .await?;

    Ok(ApiResponse::ok(DiscountTemplateDto {
        id: t.id,
        org_id: t.org_id,
        code: t.code,
        name: t.name,
        name_ar: t.name_ar,
        discount_type: match t.discount_type {
            orbis_domain::entities::discount_template::DiscountType::Percentage => {
                "percentage".into()
            }
            orbis_domain::entities::discount_template::DiscountType::FixedAmount => {
                "fixed_amount".into()
            }
        },
        value: t.value,
        eligibility_rules: t.eligibility_rules,
        is_approval_required: t.is_approval_required,
        is_auto_apply: t.is_auto_apply,
        is_stackable: t.is_stackable,
        priority: t.priority,
        is_active: t.is_active,
        created_at: t.created_at,
        updated_at: t.updated_at,
    }))
}

#[utoipa::path(delete, path = "/api/v1/discount-templates/{id}",
    params(("id" = Uuid, Path, description = "Discount Template ID")),
    responses((status = 200, body = bool)), security(("bearer" = [])), tag = "Finance")]
pub async fn delete_discount_template(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    state
        .finance_service
        .delete_discount_template(&ctx, ctx.tenant_id, id)
        .await?;
    Ok(ApiResponse::ok(true))
}

#[utoipa::path(delete, path = "/api/v1/student-fees/{id}",
    params(("id" = Uuid, Path, description = "Student Fee ID")),
    responses((status = 200, body = bool)), security(("bearer" = [])), tag = "Finance")]
pub async fn delete_student_fee(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    state
        .finance_service
        .delete_student_fee(&ctx, ctx.tenant_id, id)
        .await?;
    Ok(ApiResponse::ok(true))
}

#[derive(Deserialize, ToSchema)]
#[serde(tag = "operation", rename_all = "snake_case")]
pub enum UpdatePaymentRequest {
    Reference { reference: String, reason: String },
    Reverse { reason: String },
}

#[utoipa::path(patch, path = "/api/v1/payments/{id}",
    params(("id" = Uuid, Path, description = "Payment ID")),
    request_body = UpdatePaymentRequest,
    responses((status = 200, body = bool)), security(("bearer" = [])), tag = "Finance")]
pub async fn update_payment(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdatePaymentRequest>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    match req {
        UpdatePaymentRequest::Reference { reference, reason } => {
            state
                .finance_service
                .edit_payment_reference(&ctx, id, reference, reason)
                .await?;
        }
        UpdatePaymentRequest::Reverse { reason } => {
            state
                .finance_service
                .correct_payment(&ctx, ctx.tenant_id, id, reason)
                .await?;
        }
    }
    Ok(ApiResponse::ok(true))
}

#[utoipa::path(delete, path = "/api/v1/payments/{id}",
    params(("id" = Uuid, Path, description = "Payment ID")),
    responses((status = 200, body = bool)), security(("bearer" = [])), tag = "Finance")]
pub async fn delete_payment(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    state
        .finance_service
        .delete_payment(&ctx, ctx.tenant_id, id)
        .await?;
    Ok(ApiResponse::ok(true))
}

#[utoipa::path(delete, path = "/api/v1/journal-entries/{id}",
    params(("id" = Uuid, Path, description = "Journal Entry ID")),
    responses((status = 200, body = bool)), security(("bearer" = [])), tag = "Finance")]
pub async fn delete_journal_entry(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    state
        .finance_service
        .delete_journal_entry(&ctx, ctx.tenant_id, id)
        .await?;
    Ok(ApiResponse::ok(true))
}

#[utoipa::path(get, path = "/api/v1/finance/statement",
    params(
        ("account_id" = Option<Uuid>, Query, description = "Account ID"),
        ("entity_type" = Option<String>, Query, description = "Entity Type: student, vendor, employee, sponsor"),
        ("entity_id" = Option<Uuid>, Query, description = "Entity ID"),
        ("start_date" = Option<NaiveDate>, Query, description = "Start Date"),
        ("end_date" = Option<NaiveDate>, Query, description = "End Date"),
        ("currency" = Option<String>, Query, description = "Currency"),
        ("all_currencies" = Option<bool>, Query, description = "Return separate ledger statements for currencies used by the account"),
    ),
    responses((status = 200, body = StatementResponseDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn get_account_statement(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<StatementFilterQuery>,
) -> Result<Json<ApiResponse<StatementResponseDto>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, orbis_domain::iam::permission::Permission::FinanceRead)
        .await?;
    let filter = StatementFilter {
        account_id: q.account_id,
        entity_type: q.entity_type,
        entity_id: q.entity_id,
        start_date: q.start_date,
        end_date: q.end_date,
        currency_code: q.currency_code.or(q.currency),
        all_currencies: q.all_currencies,
    };
    let statement = state
        .finance_service
        .get_account_statement(&ctx, ctx.tenant_id, filter)
        .await?;
    let dto = StatementResponseDto {
        account_id: statement.account_id,
        account_code: statement.account_code,
        account_name: statement.account_name,
        account_name_ar: statement.account_name_ar,
        entity_type: statement.entity_type,
        entity_id: statement.entity_id,
        currency: statement.currency,
        opening_balance: statement.opening_balance,
        total_debit: statement.total_debit,
        total_credit: statement.total_credit,
        closing_balance: statement.closing_balance,
        transactions: statement.transactions.into_iter().map(Into::into).collect(),
        currency_breakdown: statement.currency_breakdown.map(|items| {
            items
                .into_iter()
                .map(|item| StatementCurrencyBreakdownDto {
                    currency: item.currency,
                    opening_balance: item.opening_balance,
                    total_debit: item.total_debit,
                    total_credit: item.total_credit,
                    closing_balance: item.closing_balance,
                    transactions: item.transactions.into_iter().map(Into::into).collect(),
                })
                .collect()
        }),
    };
    Ok(ApiResponse::ok(dto))
}

#[utoipa::path(post, path = "/api/v1/finance/disbursements", request_body = ProcessDisbursementRequest,
    responses((status = 201, body = JournalEntryDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn process_disbursement(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<ProcessDisbursementRequest>,
) -> Result<Json<ApiResponse<JournalEntryDto>>, ApiError> {
    let method = match p
        .payment_method
        .as_deref()
        .unwrap_or("cash")
        .to_lowercase()
        .as_str()
    {
        "bank" | "bank_transfer" => PaymentMethod::BankTransfer,
        "check" => PaymentMethod::Check,
        "mada" => PaymentMethod::Mada,
        "credit_card" => PaymentMethod::CreditCard,
        "apple_pay" => PaymentMethod::ApplePay,
        _ => PaymentMethod::Cash,
    };

    let input = DisbursementInput {
        additional_lines: p
            .additional_lines
            .unwrap_or_default()
            .into_iter()
            .map(
                |line| orbis_app::services::finance_service::DisbursementLineInput {
                    beneficiary_account_id: line.beneficiary_account_id,
                    amount: line.amount,
                    notes: line.notes,
                    cost_center_id: line.cost_center_id,
                },
            )
            .collect(),
        treasury_account_id: p.treasury_account_id,
        beneficiary_account_id: p.beneficiary_account_id,
        amount: p.amount,
        currency_code: p.currency_code,
        payment_method: method,
        reference: p.reference,
        beneficiary_name: p.beneficiary_name,
        beneficiary_type: p.beneficiary_type,
        beneficiary_id: p.beneficiary_id,
        notes: p.notes,
        voucher_date: p.voucher_date,
        org_unit_id: p.org_unit_id,
        cost_center_id: p.cost_center_id,
    };

    let entry = state
        .finance_service
        .process_disbursement(&ctx, ctx.tenant_id, input)
        .await?;
    Ok(ApiResponse::ok(map_journal_entry_to_dto(entry)))
}

#[utoipa::path(post, path = "/api/v1/finance/sub-accounts", request_body = CreateSubAccountRequest,
    responses((status = 201, body = AccountDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn create_sub_account(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<CreateSubAccountRequest>,
) -> Result<Json<ApiResponse<AccountDto>>, ApiError> {
    let input = CreateSubAccountInput {
        parent_id: p.parent_id,
        parent_code: p.parent_code,
        code: p.code,
        name: p.name,
        name_ar: p.name_ar,
        entity_type: p.entity_type,
        entity_id: p.entity_id,
        currency_code: p.currency_code,
    };

    let a = state
        .finance_service
        .create_sub_account(&ctx, ctx.tenant_id, input)
        .await?;
    let is_finance_default = state
        .finance_service
        .fixed_finance_account_ids(ctx.tenant_id)
        .await?
        .contains(&a.id);
    Ok(ApiResponse::ok(AccountDto {
        id: a.id,
        org_id: a.org_id,
        code: a.code,
        name: a.name,
        name_ar: a.name_ar,
        account_type: a.account_type.to_string(),
        sub_type: a.sub_type,
        parent_id: a.parent_id,
        entity_type: a.entity_type,
        entity_id: a.entity_id,
        currency: a.currency_code,
        allow_multi_currency: a.allow_multi_currency,
        org_unit_id: a.org_unit_id,
        is_active: a.is_active,
        is_control_account: a.is_control_account,
        is_system_account: a.is_system_account,
        is_finance_default,
        balances: a.balances,
        created_by: a.created_by,
        updated_by: a.updated_by,
        version: a.version,
        created_at: a.created_at,
        updated_at: a.updated_at,
    }))
}

#[utoipa::path(post, path = "/api/v1/finance/gateway/settlement", request_body = SettleGatewayPayoutRequest,
    responses((status = 201, body = JournalEntryDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn settle_gateway_payout(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<SettleGatewayPayoutRequest>,
) -> Result<Json<ApiResponse<JournalEntryDto>>, ApiError> {
    let input = SettleGatewayPayoutInput {
        clearing_account_id: p.clearing_account_id,
        bank_account_id: p.bank_account_id,
        gross_amount: p.gross_amount,
        fee_amount: p.fee_amount,
        net_amount: p.net_amount,
        payout_reference: p.payout_reference,
        accounting_date: p.accounting_date,
    };

    let entry = state
        .finance_service
        .settle_gateway_payout(&ctx, ctx.tenant_id, input)
        .await?;
    Ok(ApiResponse::ok(map_journal_entry_to_dto(entry)))
}

#[derive(Deserialize, IntoParams)]
pub struct PayrollPreviewQuery {
    pub period: String,
}

#[utoipa::path(get, path = "/api/v1/finance/payroll/preview", params(PayrollPreviewQuery),
    responses((status = 200, body = Vec<PayrollItemDto>)), security(("bearer" = [])), tag = "Finance")]
pub async fn preview_payroll(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(query): Query<PayrollPreviewQuery>,
) -> Result<Json<ApiResponse<Vec<PayrollItemDto>>>, ApiError> {
    let items = state
        .finance_service
        .preview_payroll(&ctx, &query.period)
        .await?;
    Ok(ApiResponse::ok(
        items
            .into_iter()
            .map(|item| PayrollItemDto {
                employee_id: item.employee_id,
                employee_name: item.employee_name,
                is_academic: item.is_academic,
                base_salary: item.base_salary,
                allowances: item.allowances,
                deductions: item.deductions,
                other_withholdings: item.other_withholdings,
                gosi_deduction: item.gosi_deduction,
                net_salary: item.net_salary,
            })
            .collect(),
    ))
}

#[utoipa::path(post, path = "/api/v1/finance/payroll/accrual", request_body = PostPayrollRequest,
    responses((status = 201, body = JournalEntryDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn post_payroll_accrual(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<PostPayrollRequest>,
) -> Result<Json<ApiResponse<JournalEntryDto>>, ApiError> {
    let input = PostPayrollInput {
        payroll_period: p.payroll_period,
        accounting_date: p.accounting_date,
        items: p
            .items
            .into_iter()
            .map(|i| PayrollItemInput {
                employee_id: i.employee_id,
                employee_name: i.employee_name,
                is_academic: i.is_academic,
                base_salary: i.base_salary,
                allowances: i.allowances,
                deductions: i.deductions,
                other_withholdings: i.other_withholdings,
                gosi_deduction: i.gosi_deduction,
                net_salary: i.net_salary,
            })
            .collect(),
    };

    let entry = state
        .finance_service
        .post_payroll_journal(&ctx, ctx.tenant_id, input)
        .await?;
    Ok(ApiResponse::ok(map_journal_entry_to_dto(entry)))
}

#[utoipa::path(post, path = "/api/v1/finance/payroll/disbursement", request_body = DisbursePayrollRequest,
    responses((status = 201, body = JournalEntryDto)), security(("bearer" = [])), tag = "Finance")]
pub async fn disburse_payroll_handler(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<DisbursePayrollRequest>,
) -> Result<Json<ApiResponse<JournalEntryDto>>, ApiError> {
    let entry = state
        .finance_service
        .disburse_payroll(
            &ctx,
            ctx.tenant_id,
            p.bank_account_id,
            p.payroll_period,
            p.amount,
            p.notes,
        )
        .await?;
    Ok(ApiResponse::ok(map_journal_entry_to_dto(entry)))
}

#[derive(Deserialize, ToSchema)]
pub struct CreateCostCenterRequest {
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub center_type: Option<String>,
    pub parent_id: Option<Uuid>,
    pub org_unit_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateCostCenterRequest {
    pub name: Option<String>,
    pub name_ar: Option<String>,
    pub center_type: Option<String>,
    pub org_unit_id: Option<Uuid>,
    pub is_active: Option<bool>,
}

#[derive(Deserialize, ToSchema, IntoParams)]
pub struct AccountBalancesQuery {
    pub calendar_id: Option<Uuid>,
    pub org_unit_id: Option<Uuid>,
    pub cost_center_id: Option<Uuid>,
    pub currency_code: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct SetOpeningBalanceRequest {
    pub account_id: Uuid,
    pub calendar_id: Option<Uuid>,
    pub org_unit_id: Option<Uuid>,
    pub cost_center_id: Option<Uuid>,
    pub currency_code: String,
    pub opening_debit: Decimal,
    pub opening_credit: Decimal,
}

#[derive(Deserialize, ToSchema)]
pub struct CloseCalendarAccountingRequest {
    pub retained_earnings_account_id: Uuid,
}

#[derive(Deserialize, ToSchema)]
pub struct DualCurrencyEntryRequest {
    pub debit_account_id: Uuid,
    pub debit_currency: String,
    pub debit_amount: Decimal,
    pub credit_account_id: Uuid,
    pub credit_currency: String,
    pub credit_amount: Decimal,
    pub accounting_date: Option<NaiveDate>,
    pub description: String,
    pub org_unit_id: Option<Uuid>,
    pub debit_cost_center_id: Option<Uuid>,
    pub credit_cost_center_id: Option<Uuid>,
    pub entity_type: Option<String>,
    pub entity_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
pub struct InterBranchEntryRequest {
    pub from_org_unit_id: Uuid,
    pub to_org_unit_id: Uuid,
    pub from_account_id: Uuid,
    pub to_account_id: Uuid,
    pub currency_code: String,
    pub amount: Decimal,
    pub accounting_date: Option<NaiveDate>,
    pub description: String,
    pub from_cost_center_id: Option<Uuid>,
    pub to_cost_center_id: Option<Uuid>,
}

pub async fn list_cost_centers(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<orbis_domain::entities::cost_center::CostCenter>>>, ApiError> {
    let items = state
        .finance_service
        .list_cost_centers(&ctx, ctx.tenant_id)
        .await?;
    Ok(ApiResponse::ok(items))
}

pub async fn create_cost_center(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<CreateCostCenterRequest>,
) -> Result<Json<ApiResponse<orbis_domain::entities::cost_center::CostCenter>>, ApiError> {
    let item = state
        .finance_service
        .create_cost_center(
            &ctx,
            ctx.tenant_id,
            p.code,
            p.name,
            p.name_ar,
            p.center_type.unwrap_or_else(|| "general".into()),
            p.parent_id,
            p.org_unit_id,
        )
        .await?;
    Ok(ApiResponse::ok(item))
}

pub async fn update_cost_center(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateCostCenterRequest>,
) -> Result<Json<ApiResponse<orbis_domain::entities::cost_center::CostCenter>>, ApiError> {
    let item = state
        .finance_service
        .update_cost_center(
            &ctx,
            ctx.tenant_id,
            id,
            p.name,
            p.name_ar,
            p.center_type,
            p.org_unit_id,
            p.is_active,
        )
        .await?;
    Ok(ApiResponse::ok(item))
}

pub async fn delete_cost_center(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<bool>>, ApiError> {
    state
        .finance_service
        .delete_cost_center(&ctx, ctx.tenant_id, id)
        .await?;
    Ok(ApiResponse::ok(true))
}

pub async fn close_calendar_accounting(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(calendar_id): Path<Uuid>,
    Json(p): Json<CloseCalendarAccountingRequest>,
) -> Result<Json<ApiResponse<JournalEntryDto>>, ApiError> {
    let entry = state
        .finance_service
        .close_calendar_accounting(
            &ctx,
            ctx.tenant_id,
            calendar_id,
            p.retained_earnings_account_id,
        )
        .await?;
    Ok(ApiResponse::ok(map_journal_entry_to_dto(entry)))
}

pub async fn create_dual_currency_entry(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<DualCurrencyEntryRequest>,
) -> Result<Json<ApiResponse<JournalEntryDto>>, ApiError> {
    let date = match p.accounting_date {
        Some(d) => d,
        None => {
            state
                .finance_service
                .current_financial_date(ctx.tenant_id)
                .await?
        }
    };
    let entry = state
        .finance_service
        .create_dual_currency_entry(
            &ctx,
            ctx.tenant_id,
            p.debit_account_id,
            p.debit_currency,
            p.debit_amount,
            p.credit_account_id,
            p.credit_currency,
            p.credit_amount,
            date,
            p.description,
            p.org_unit_id,
            p.debit_cost_center_id,
            p.credit_cost_center_id,
            p.entity_type,
            p.entity_id,
        )
        .await?;
    Ok(ApiResponse::ok(map_journal_entry_to_dto(entry)))
}

pub async fn list_account_balances(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<AccountBalancesQuery>,
) -> Result<Json<ApiResponse<Vec<orbis_domain::entities::account_balance::AccountBalance>>>, ApiError>
{
    let items = state
        .finance_service
        .list_account_balances(
            &ctx,
            ctx.tenant_id,
            q.calendar_id,
            q.org_unit_id,
            q.cost_center_id,
            q.currency_code,
        )
        .await?;
    Ok(ApiResponse::ok(items))
}

pub async fn set_opening_balance(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<SetOpeningBalanceRequest>,
) -> Result<Json<ApiResponse<orbis_domain::entities::account_balance::AccountBalance>>, ApiError> {
    let item = state
        .finance_service
        .set_opening_balance(
            &ctx,
            ctx.tenant_id,
            p.account_id,
            p.calendar_id,
            p.org_unit_id,
            p.cost_center_id,
            p.currency_code,
            p.opening_debit,
            p.opening_credit,
        )
        .await?;
    Ok(ApiResponse::ok(item))
}

pub async fn create_inter_branch_entry(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<InterBranchEntryRequest>,
) -> Result<Json<ApiResponse<JournalEntryDto>>, ApiError> {
    let date = match p.accounting_date {
        Some(d) => d,
        None => {
            state
                .finance_service
                .current_financial_date(ctx.tenant_id)
                .await?
        }
    };
    let entry = state
        .finance_service
        .create_inter_branch_entry(
            &ctx,
            ctx.tenant_id,
            p.from_org_unit_id,
            p.to_org_unit_id,
            p.from_account_id,
            p.to_account_id,
            p.currency_code,
            p.amount,
            date,
            p.description,
            p.from_cost_center_id,
            p.to_cost_center_id,
        )
        .await?;
    Ok(ApiResponse::ok(map_journal_entry_to_dto(entry)))
}

pub async fn ensure_branch_clearing_account(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(org_unit_id): Path<Uuid>,
) -> Result<Json<ApiResponse<AccountDto>>, ApiError> {
    let a = state
        .finance_service
        .ensure_branch_clearing_account(&ctx, ctx.tenant_id, org_unit_id)
        .await?;
    Ok(ApiResponse::ok(AccountDto {
        id: a.id,
        org_id: a.org_id,
        code: a.code,
        name: a.name,
        name_ar: a.name_ar,
        account_type: a.account_type.to_string(),
        sub_type: a.sub_type,
        parent_id: a.parent_id,
        entity_type: a.entity_type,
        entity_id: a.entity_id,
        currency: a.currency_code,
        allow_multi_currency: a.allow_multi_currency,
        org_unit_id: a.org_unit_id,
        is_active: a.is_active,
        is_control_account: a.is_control_account,
        is_system_account: a.is_system_account,
        is_finance_default: false,
        balances: a.balances,
        created_by: a.created_by,
        updated_by: a.updated_by,
        version: a.version,
        created_at: a.created_at,
        updated_at: a.updated_at,
    }))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/accounts", post(create_account).get(list_accounts))
        .route(
            "/api/v1/accounts/:id",
            get(get_account)
                .patch(update_account)
                .delete(delete_account),
        )
        .route(
            "/api/v1/fee-templates",
            post(create_fee_template).get(list_fee_templates),
        )
        .route(
            "/api/v1/fee-templates/:id",
            get(get_fee_template)
                .patch(update_fee_template)
                .delete(delete_fee_template),
        )
        .route(
            "/api/v1/discount-templates",
            post(create_discount_template).get(list_discount_templates),
        )
        .route(
            "/api/v1/discount-templates/:id",
            delete(delete_discount_template),
        )
        .route("/api/v1/student-fees", post(generate_fee).get(list_fees))
        .route("/api/v1/student-fees/summary", get(summarize_student_fees))
        .route(
            "/api/v1/student-fees/bulk",
            get(bulk_fee_sections).post(bulk_fee),
        )
        .route("/api/v1/student-fees/:id", delete(delete_student_fee))
        .route("/api/v1/student-fees/:id/split", post(split_fee))
        .route("/api/v1/student-fees/:id/refund", post(refund_fee))
        .route("/api/v1/payments", post(process_payment).get(list_payments))
        .route("/api/v1/payments/checkout-link", post(create_checkout_link))
        .route(
            "/api/v1/mobile/payment-methods",
            get(list_mobile_payment_methods),
        )
        .route(
            "/api/v1/mobile/payments/checkout",
            post(create_mobile_checkout),
        )
        .route(
            "/api/v1/mobile/students/:student_id/statement",
            get(get_mobile_student_statement),
        )
        .route("/api/v1/payments/attempts/:id", get(gateway_payment_status))
        .route(
            "/api/v1/payments/:id",
            patch(update_payment).delete(delete_payment),
        )
        .route(
            "/api/v1/currencies",
            get(list_currencies).post(create_currency),
        )
        .route("/api/v1/currencies/:code", patch(update_currency))
        .route(
            "/api/v1/journal-entries",
            post(create_journal_entry).get(list_journal_entries),
        )
        .route(
            "/api/v1/journal-entries/:id",
            get(get_journal_entry).delete(delete_journal_entry),
        )
        .route(
            "/api/v1/journal-entries/:id/reverse",
            post(reverse_journal_entry),
        )
        .route("/api/v1/finance/statement", get(get_account_statement))
        .route("/api/v1/finance/overview", get(get_finance_overview))
        .route("/api/v1/finance/disbursements", post(process_disbursement))
        .route("/api/v1/finance/sub-accounts", post(create_sub_account))
        .route(
            "/api/v1/finance/gateway/settlement",
            post(settle_gateway_payout),
        )
        .route("/api/v1/finance/payroll/preview", get(preview_payroll))
        .route(
            "/api/v1/finance/payroll/accrual",
            post(post_payroll_accrual),
        )
        .route(
            "/api/v1/finance/payroll/disbursement",
            post(disburse_payroll_handler),
        )
        .route(
            "/api/v1/cost-centers",
            get(list_cost_centers).post(create_cost_center),
        )
        .route(
            "/api/v1/cost-centers/:id",
            patch(update_cost_center).delete(delete_cost_center),
        )
        .route(
            "/api/v1/finance/calendars/:id/close",
            post(close_calendar_accounting),
        )
        .route("/api/v1/account-balances", get(list_account_balances))
        .route(
            "/api/v1/account-balances/opening",
            post(set_opening_balance),
        )
        .route(
            "/api/v1/journal-entries/dual-currency",
            post(create_dual_currency_entry),
        )
        .route(
            "/api/v1/journal-entries/inter-branch",
            post(create_inter_branch_entry),
        )
        .route(
            "/api/v1/finance/branches/:id/clearing-account",
            post(ensure_branch_clearing_account),
        )
}
