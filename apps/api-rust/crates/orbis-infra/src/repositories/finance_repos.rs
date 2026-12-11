use async_trait::async_trait;
use chrono::Utc;
use orbis_app::context::RequestContext;
use orbis_app::ports::repositories::{
    AccountBalanceRepository, AccountRepository, CostCenterRepository, CurrencyRepository,
    DiscountTemplateRepository, FeeTemplateRepository, GatewayPaymentPlan, JournalEntryRepository,
    LedgerAccountBalances, PaymentRepository, StudentFeeRepository,
};
use orbis_domain::entities::account::{Account as DomainAccount, AccountType};
use orbis_domain::entities::account_balance::AccountBalance as DomainAccountBalance;
use orbis_domain::entities::cost_center::CostCenter as DomainCostCenter;
use orbis_domain::entities::currency::Currency as DomainCurrency;
use orbis_domain::entities::discount_template::{
    DiscountTemplate as DomainDiscountTemplate, DiscountType,
};
use orbis_domain::entities::exchange_rate::ExchangeRate as DomainExchangeRate;
use orbis_domain::entities::fee_template::{FeeFrequency, FeeTemplate as DomainFeeTemplate};
use orbis_domain::entities::journal_entry::{
    JournalEntry as DomainJournalEntry, JournalEntryLine, JournalPostingStatus,
};
use orbis_domain::entities::payment::{Payment as DomainPayment, PaymentMethod};
use orbis_domain::entities::settings::OrganizationSettings;
use orbis_domain::entities::student_fee::{
    BranchReceivableOverview, FeeStatus, FinanceCurrencyOverview, FinanceOverviewSummary,
    OverdueDebtorOverview, StudentFee as DomainStudentFee, StudentFeeCurrencySummary,
    TreasuryCurrencyOverview, TreasuryMovement, TreasuryPeriod,
};
use orbis_domain::errors::DomainError;
use orbis_domain::events::DomainEvent;
use rust_decimal::Decimal;
use sea_orm::sea_query::{Expr, OnConflict};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, EntityTrait,
    Order, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, QueryTrait, Set, Statement,
    TransactionTrait,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use uuid::Uuid;

use crate::models::{
    account::{self, Entity as AccountEntity},
    account_balance::{self, Entity as AccountBalanceEntity},
    cost_center::{self, Entity as CostCenterEntity},
    currency::{self, Entity as CurrencyEntity},
    discount_template::{self, Entity as DiscountTemplateEntity},
    exchange_rate::{self, Entity as ExchangeRateEntity},
    fee_template::{self, Entity as FeeTemplateEntity},
    journal_entry::{self, Entity as JournalEntryEntity},
    journal_entry_line::{self, Entity as JournalEntryLineEntity},
    organization::{self, Entity as OrganizationEntity},
    payment::{self, Entity as PaymentEntity},
    student_fee::{self, Entity as StudentFeeEntity},
};

pub struct FinanceRepoImpl {
    pub db: DatabaseConnection,
}

impl FinanceRepoImpl {
    async fn summarize_by_currency_with_mode(
        &self,
        org_id: Uuid,
        filter: orbis_domain::queries::filters::StudentFeeFilter,
        include_created_at_window: bool,
    ) -> Result<Vec<StudentFeeCurrencySummary>, DomainError> {
        let backend = self.db.get_database_backend();
        let mut values = vec![org_id.into()];
        let currency_expr = FEE_OVERVIEW_CURRENCY;
        let mut conditions = vec![
            if backend == sea_orm::DatabaseBackend::Postgres {
                "sf.org_id = $1".into()
            } else {
                "sf.org_id = ?".into()
            },
            "sf.status <> 'cancelled'".to_string(),
        ];
        let mut add_value = |value: sea_orm::Value| {
            values.push(value);
            match backend {
                sea_orm::DatabaseBackend::Postgres => format!("${}", values.len()),
                _ => "?".to_string(),
            }
        };
        if let Some(student_id) = filter.student_id {
            let placeholder = add_value(student_id.into());
            conditions.push(format!("sf.student_id = {placeholder}"));
        }
        if include_created_at_window && (filter.from_date.is_some() || filter.to_date.is_some()) {
            let created_date_expr = if backend == sea_orm::DatabaseBackend::Postgres {
                "sf.created_at::date"
            } else {
                "DATE(sf.created_at)"
            };
            let mut due_parts = Vec::new();
            let mut created_parts = Vec::new();
            if let Some(from_date) = filter.from_date {
                let due_ph = add_value(from_date.into());
                due_parts.push(format!("sf.due_date >= {due_ph}"));
                let created_ph = add_value(from_date.into());
                created_parts.push(format!("{created_date_expr} >= {created_ph}"));
            }
            if let Some(to_date) = filter.to_date {
                let due_ph = add_value(to_date.into());
                due_parts.push(format!("sf.due_date <= {due_ph}"));
                let created_ph = add_value(to_date.into());
                created_parts.push(format!("{created_date_expr} <= {created_ph}"));
            }
            conditions.push(format!(
                "(({}) OR ({}))",
                due_parts.join(" AND "),
                created_parts.join(" AND ")
            ));
        } else {
            if let Some(from_date) = filter.from_date {
                let placeholder = add_value(from_date.into());
                conditions.push(format!("sf.due_date >= {placeholder}"));
            }
            if let Some(to_date) = filter.to_date {
                let placeholder = add_value(to_date.into());
                conditions.push(format!("sf.due_date <= {placeholder}"));
            }
        }
        if let Some(org_unit_id) = filter.org_unit_id {
            let placeholder = add_value(org_unit_id.into());
            conditions.push(format!("{FEE_OVERVIEW_BRANCH} = {placeholder}"));
        }
        if let Some(currency_code) = filter
            .currency_code
            .as_deref()
            .map(str::trim)
            .filter(|currency| !currency.is_empty())
        {
            let placeholder = add_value(currency_code.to_string().into());
            conditions.push(format!("{currency_expr} = {placeholder}"));
        }
        let filter_clause = conditions.join(" AND ");
        let sql = format!(
            "SELECT {currency_expr} AS currency, \
                    CAST(COALESCE(SUM(sf.net_amount), 0) AS TEXT) AS due, \
                    CAST(COALESCE(SUM(COALESCE(sf.paid_amount, 0)), 0) AS TEXT) AS paid, \
                    CAST(COALESCE(SUM(COALESCE(sf.balance_due, \
                        sf.net_amount - COALESCE(sf.paid_amount, 0))), 0) AS TEXT) AS balance \
             FROM student_fees sf \
             LEFT JOIN fee_templates ft \
               ON ft.id = sf.fee_template_id AND ft.org_id = sf.org_id \
             LEFT JOIN students s ON s.id = sf.student_id AND s.org_id = sf.org_id \
             LEFT JOIN enrollments enr ON enr.id = sf.enrollment_id AND enr.org_id = sf.org_id \
             LEFT JOIN sections sec ON sec.id = enr.section_id AND sec.org_id = sf.org_id \
             WHERE {filter_clause} \
             GROUP BY currency \
             ORDER BY currency"
        );
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(backend, sql, values))
            .await
            .map_err(|error| {
                DomainError::Internal(format!("Student fee summary query failed: {error}"))
            })?;

        rows.into_iter()
            .map(|row| {
                let parse_total = |column| -> Result<Decimal, DomainError> {
                    let value: String = row
                        .try_get("", column)
                        .map_err(|error| DomainError::Internal(error.to_string()))?;
                    value.parse().map_err(|error| {
                        DomainError::Internal(format!(
                            "Invalid student fee summary {column}: {error}"
                        ))
                    })
                };
                Ok(StudentFeeCurrencySummary {
                    currency: row
                        .try_get("", "currency")
                        .map_err(|error| DomainError::Internal(error.to_string()))?,
                    due: parse_total("due")?,
                    paid: parse_total("paid")?,
                    balance: parse_total("balance")?,
                })
            })
            .collect()
    }

    async fn treasury_overview(
        &self,
        org_id: Uuid,
        filter: &orbis_domain::queries::filters::StudentFeeFilter,
    ) -> Result<Vec<TreasuryCurrencyOverview>, DomainError> {
        let backend = self.db.get_database_backend();
        let postgres = backend == sea_orm::DatabaseBackend::Postgres;
        let mut values = Vec::<sea_orm::Value>::new();
        let mut bind = |value| {
            values.push(value);
            if postgres {
                format!("${}", values.len())
            } else {
                "?".into()
            }
        };
        let currency = "COALESCE(NULLIF(line.currency_code, ''), je.currency_code)";
        // A reversal is a new posting in its own accounting period. Keep both
        // sides in the history, even when the original is marked reversed.
        let mut conditions = vec![
            format!("je.org_id = {}", bind(org_id.into())),
            "COALESCE(je.status, 'posted') IN ('posted', 'reconciled', 'reversed')".into(),
            "LOWER(a.account_type) = 'asset'".into(),
            "(LOWER(a.sub_type) IN ('cash', 'bank') OR a.code IN ('110101','110102','110103','110104'))".into(),
        ];
        if let Some(from) = filter.from_date {
            conditions.push(format!("je.accounting_date >= {}", bind(from.into())));
        }
        if let Some(to) = filter.to_date {
            conditions.push(format!("je.accounting_date <= {}", bind(to.into())));
        }
        if let Some(branch) = filter.org_unit_id {
            conditions.push(format!(
                "COALESCE(line.org_unit_id, je.org_unit_id, a.org_unit_id) = {}",
                bind(branch.into())
            ));
        }
        let (allocation_join, debit, credit) = if let Some(center) = filter.ledger_cost_center_id {
            conditions.push(format!(
                "COALESCE(line.cost_center_id, allocation.cost_center_id) = {}",
                bind(center.into())
            ));
            // Disbursement vouchers keep a single treasury line and record the
            // cost centers on the beneficiary lines. Use each matching slice of
            // the voucher, including on historical reversals, once per center.
            (
                "LEFT JOIN journal_entry_lines allocation ON allocation.journal_entry_id = je.id
                    AND line.cost_center_id IS NULL AND line.entity_type = 'treasury'
                    AND (je.source_type = 'disbursement_voucher' OR (
                        je.source_type = 'reversal' AND EXISTS (
                            SELECT 1 FROM journal_entries original
                            WHERE original.id = je.source_id AND original.org_id = je.org_id
                                AND original.source_type = 'disbursement_voucher'
                        )
                    ))
                    AND COALESCE(NULLIF(allocation.currency_code, ''), je.currency_code)
                        = COALESCE(NULLIF(line.currency_code, ''), je.currency_code)
                    AND ((line.credit_amount > 0 AND allocation.debit_amount > 0)
                      OR (line.debit_amount > 0 AND allocation.credit_amount > 0))",
                "COALESCE(allocation.credit_amount, line.debit_amount)",
                "COALESCE(allocation.debit_amount, line.credit_amount)",
            )
        } else {
            ("", "line.debit_amount", "line.credit_amount")
        };
        if let Some(code) = filter
            .currency_code
            .as_deref()
            .filter(|code| !code.is_empty())
        {
            conditions.push(format!("{currency} = {}", bind(code.into())));
        }

        let daily = matches!((filter.from_date, filter.to_date),
            (Some(from), Some(to)) if (to - from).num_days() <= 31);
        let period = match (postgres, daily) {
            (true, true) => "TO_CHAR(je.accounting_date, 'YYYY-MM-DD')",
            (true, false) => "TO_CHAR(je.accounting_date, 'YYYY-MM') || '-01'",
            (false, true) => "SUBSTR(je.accounting_date, 1, 10)",
            (false, false) => "SUBSTR(je.accounting_date, 1, 7) || '-01'",
        };
        let (debit, credit, group) = if postgres {
            (
                format!("SUM({debit})"),
                format!("SUM({credit})"),
                "GROUP BY period_start, currency",
            )
        } else {
            // Avoid SQLite's floating-point SUM for decimal amounts.
            (debit.into(), credit.into(), "")
        };
        let sql = format!(
            "SELECT {period} AS period_start, {currency} AS currency,
                    CAST({debit} AS TEXT) AS debits, CAST({credit} AS TEXT) AS credits
             FROM journal_entries je
             JOIN journal_entry_lines line ON line.journal_entry_id = je.id
             JOIN accounts a ON a.id = line.account_id AND a.org_id = je.org_id
             {allocation_join}
             WHERE {} {group}",
            conditions.join(" AND ")
        );
        let mut currencies = BTreeMap::<String, BTreeMap<String, TreasuryMovement>>::new();
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(backend, sql, values))
            .await
            .map_err(|error| DomainError::Internal(format!("Treasury overview: {error}")))?;
        for row in rows {
            let read = |column| {
                row.try_get::<String>("", column)
                    .map_err(|error| DomainError::Internal(error.to_string()))
            };
            let amount = |column| {
                let value = read(column)?;
                // PostgreSQL emits plain decimals. SQLite can emit scientific notation.
                value
                    .parse::<Decimal>()
                    .or_else(|_| Decimal::from_scientific(&value))
                    .map_err(|error| DomainError::Internal(format!("Treasury {column}: {error}")))
            };
            let movement = currencies
                .entry(read("currency")?)
                .or_default()
                .entry(read("period_start")?)
                .or_default();
            movement.debits += amount("debits")?;
            movement.credits += amount("credits")?;
        }

        Ok(currencies
            .into_iter()
            .map(|(currency, movements)| {
                let mut totals = TreasuryMovement::default();
                let mut chart_max = Decimal::ZERO;
                let periods = movements
                    .into_iter()
                    .map(|(date, mut movement)| {
                        movement.net = movement.debits - movement.credits;
                        totals.debits += movement.debits;
                        totals.credits += movement.credits;
                        chart_max = chart_max.max(movement.debits).max(movement.credits);
                        TreasuryPeriod { date, movement }
                    })
                    .collect();
                totals.net = totals.debits - totals.credits;
                TreasuryCurrencyOverview {
                    currency,
                    totals,
                    periods,
                    daily,
                    chart_max,
                }
            })
            .collect())
    }
}

fn currency_active_model(c: &DomainCurrency) -> currency::ActiveModel {
    currency::ActiveModel {
        id: Set(c.code.clone()),
        name: Set(c.name.clone()),
        name_ar: Set(c.name_ar.clone()),
        symbol: Set(c.symbol.clone()),
        symbol_position: Set(c.symbol_position.clone()),
        decimal_places: Set(c.decimal_places as i32),
        is_active: Set(c.is_active),
        created_at: Set(c.updated_at),
    }
}

async fn upsert_currency<C: ConnectionTrait>(
    connection: &C,
    currency: &DomainCurrency,
) -> Result<(), DomainError> {
    let active = currency_active_model(currency);
    if CurrencyEntity::find_by_id(currency.code.clone())
        .one(connection)
        .await
        .map_err(|error| DomainError::Internal(error.to_string()))?
        .is_some()
    {
        active
            .update(connection)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
    } else {
        active
            .insert(connection)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
    }
    Ok(())
}

#[async_trait]
impl AccountRepository for FinanceRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainAccount>, DomainError> {
        let model = AccountEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        match model {
            Some(m) => {
                let mut map = load_account_balances_json(&self.db, m.org_id, &[m.id]).await?;
                let mut acc = map_account_model_to_domain(m);
                if let Some(bal) = map.remove(&acc.id) {
                    acc.balances = bal;
                }
                Ok(Some(acc))
            }
            None => Ok(None),
        }
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DomainAccount>, DomainError> {
        let models = AccountEntity::find()
            .filter(account::Column::OrgId.eq(org_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let ids: Vec<Uuid> = models.iter().map(|m| m.id).collect();
        let mut map = load_account_balances_json(&self.db, org_id, &ids).await?;
        Ok(models
            .into_iter()
            .map(|m| {
                let mut acc = map_account_model_to_domain(m);
                if let Some(bal) = map.remove(&acc.id) {
                    acc.balances = bal;
                }
                acc
            })
            .collect())
    }

    async fn find_by_code(
        &self,
        org_id: Uuid,
        code: &str,
    ) -> Result<Option<DomainAccount>, DomainError> {
        let model = AccountEntity::find()
            .filter(account::Column::OrgId.eq(org_id))
            .filter(account::Column::Code.eq(code))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        match model {
            Some(m) => {
                let mut map = load_account_balances_json(&self.db, m.org_id, &[m.id]).await?;
                let mut acc = map_account_model_to_domain(m);
                if let Some(bal) = map.remove(&acc.id) {
                    acc.balances = bal;
                }
                Ok(Some(acc))
            }
            None => Ok(None),
        }
    }

    async fn save(&self, ctx: &RequestContext, a: &DomainAccount) -> Result<(), DomainError> {
        if ctx.tenant_id != a.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        super::license_quota::acquire_organization_quota_lock(&txn, a.org_id).await?;
        let existing = AccountEntity::find_by_id(a.id)
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if let Some(stored) = &existing {
            if stored.org_id != a.org_id {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            }
            if stored.version.checked_add(1) != Some(a.version) {
                return Err(DomainError::ConcurrencyConflict(
                    "The account was updated. Refresh and try again".into(),
                ));
            }
        }

        if existing.as_ref().is_none_or(|stored| stored.code != a.code)
            && AccountEntity::find()
                .filter(account::Column::OrgId.eq(a.org_id))
                .filter(account::Column::Code.eq(&a.code))
                .filter(account::Column::Id.ne(a.id))
                .one(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?
                .is_some()
        {
            return Err(DomainError::Conflict(
                "An account with this code already exists".into(),
            ));
        }

        let account_type = a.account_type.to_string();
        let changes_structure = existing.as_ref().is_some_and(|stored| {
            stored.code != a.code
                || stored.parent_id != a.parent_id
                || !stored.account_type.eq_ignore_ascii_case(&account_type)
                || stored.sub_type != a.sub_type
                || stored.currency_code != a.currency_code
                || stored.is_active != a.is_active
        });
        if changes_structure
            && AccountEntity::find()
                .filter(account::Column::OrgId.eq(a.org_id))
                .filter(account::Column::ParentId.eq(a.id))
                .one(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?
                .is_some()
        {
            return Err(DomainError::Validation(
                "An account with child accounts cannot have its posting structure changed".into(),
            ));
        }

        if existing
            .as_ref()
            .is_none_or(|stored| stored.parent_id != a.parent_id)
        {
            let mut ancestor = a.parent_id;
            let mut visited = HashSet::from([a.id]);
            while let Some(parent_id) = ancestor {
                if !visited.insert(parent_id) {
                    return Err(DomainError::Validation(
                        "The account hierarchy cannot contain a cycle".into(),
                    ));
                }
                let parent = AccountEntity::find_by_id(parent_id)
                    .filter(account::Column::OrgId.eq(a.org_id))
                    .one(&txn)
                    .await
                    .map_err(|e| DomainError::Internal(e.to_string()))?
                    .ok_or_else(|| DomainError::NotFound("Parent account not found".into()))?;
                if ancestor == a.parent_id
                    && (!parent.is_active
                        || !parent.account_type.eq_ignore_ascii_case(&account_type))
                {
                    return Err(DomainError::Validation(
                        "Select an active parent in the same account category".into(),
                    ));
                }
                ancestor = parent.parent_id;
            }
        }

        let active = account::ActiveModel {
            id: Set(a.id),
            org_id: Set(a.org_id),
            code: Set(a.code.clone()),
            name: Set(a.name.clone()),
            name_ar: Set(a.name_ar.clone()),
            account_type: Set(account_type),
            sub_type: Set(a.sub_type.clone()),
            parent_id: Set(a.parent_id),
            entity_type: Set(a.entity_type.clone()),
            entity_id: Set(a.entity_id),
            currency_code: Set(a.currency_code.clone()),
            allow_multi_currency: Set(a.allow_multi_currency),
            org_unit_id: Set(a.org_unit_id),
            is_active: Set(a.is_active),
            created_by: Set(a.created_by),
            updated_by: Set(a.updated_by),
            version: Set(a.version),
            created_at: Set(a.created_at.into()),
            updated_at: Set(a.updated_at.into()),
        };

        let event = if existing.is_some() {
            active
                .update(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::AccountUpdated {
                account_id: a.id,
                org_id: a.org_id,
                timestamp: a.updated_at,
            }
        } else {
            active
                .insert(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::AccountCreated {
                account_id: a.id,
                org_id: a.org_id,
                code: a.code.clone(),
                timestamp: a.created_at,
            }
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            a.org_id,
            "account",
            Some(a.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))
    }

    async fn delete(
        &self,
        ctx: &RequestContext,
        account: &DomainAccount,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != account.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        super::license_quota::acquire_organization_quota_lock(&txn, account.org_id).await?;
        if AccountEntity::find()
            .filter(account::Column::OrgId.eq(account.org_id))
            .filter(account::Column::ParentId.eq(account.id))
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
            .is_some()
        {
            return Err(DomainError::Validation(
                "Cannot delete an account that has child accounts".into(),
            ));
        }
        let deleted = AccountEntity::delete_many()
            .filter(account::Column::Id.eq(account.id))
            .filter(account::Column::OrgId.eq(account.org_id))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if deleted.rows_affected != 1 {
            return Err(DomainError::NotFound(format!(
                "Account {} not found",
                account.id
            )));
        }
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::AccountDeleted {
                account_id: account.id,
                org_id: account.org_id,
                timestamp: chrono::Utc::now(),
            },
            account.org_id,
            "account",
            Some(account.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))
    }
}

fn map_account_model_to_domain(m: account::Model) -> DomainAccount {
    DomainAccount {
        id: m.id,
        org_id: m.org_id,
        code: m.code,
        name: m.name,
        name_ar: m.name_ar,
        account_type: match m.account_type.to_lowercase().as_str() {
            "liability" => AccountType::Liability,
            "equity" => AccountType::Equity,
            "revenue" => AccountType::Revenue,
            "expense" => AccountType::Expense,
            _ => AccountType::Asset,
        },
        sub_type: m.sub_type,
        parent_id: m.parent_id,
        path: "/".to_string(),
        depth: 0,
        currency_code: m.currency_code.filter(|c| !c.trim().is_empty()),
        allow_multi_currency: m.allow_multi_currency,
        org_unit_id: m.org_unit_id,
        entity_type: m.entity_type,
        entity_id: m.entity_id,
        is_control_account: false,
        is_system_account: false,
        is_active: m.is_active,
        balances: serde_json::json!({}),
        created_by: m.created_by,
        updated_by: m.updated_by,
        version: m.version,
        created_at: m.created_at.into(),
        updated_at: m.updated_at.into(),
    }
}

async fn load_account_balances_json(
    db: &impl ConnectionTrait,
    org_id: Uuid,
    account_ids: &[Uuid],
) -> Result<HashMap<Uuid, serde_json::Value>, DomainError> {
    if account_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = AccountBalanceEntity::find()
        .filter(account_balance::Column::OrgId.eq(org_id))
        .filter(account_balance::Column::AccountId.is_in(account_ids.iter().copied()))
        .all(db)
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
    let mut by_acc: HashMap<Uuid, HashMap<String, Decimal>> = HashMap::new();
    for r in rows {
        let net = (r.opening_debit + r.period_debit) - (r.opening_credit + r.period_credit);
        *by_acc
            .entry(r.account_id)
            .or_default()
            .entry(r.currency_code.to_uppercase())
            .or_default() += net;
    }
    Ok(by_acc
        .into_iter()
        .map(|(acc_id, cur_map)| {
            let obj: serde_json::Map<String, serde_json::Value> = cur_map
                .into_iter()
                .map(|(k, v)| {
                    (
                        k,
                        serde_json::json!(v.to_string().parse::<f64>().unwrap_or(0.0)),
                    )
                })
                .collect();
            (acc_id, serde_json::Value::Object(obj))
        })
        .collect())
}

async fn insert_journal_lines(
    db: &impl ConnectionTrait,
    entry: &DomainJournalEntry,
) -> Result<(), DomainError> {
    if entry.lines.is_empty() {
        return Ok(());
    }
    JournalEntryLineEntity::insert_many(entry.lines.iter().enumerate().map(|(idx, line)| {
        let line_currency = line
            .currency_code
            .clone()
            .unwrap_or_else(|| entry.currency_code.clone());
        let rate = if line.exchange_rate > Decimal::ZERO {
            line.exchange_rate
        } else {
            entry.exchange_rate
        };
        let base_debit = if line.base_debit_amount > Decimal::ZERO {
            line.base_debit_amount
        } else if line.debit_amount > Decimal::ZERO {
            line.debit_amount * rate
        } else {
            Decimal::ZERO
        };
        let base_credit = if line.base_credit_amount > Decimal::ZERO {
            line.base_credit_amount
        } else if line.credit_amount > Decimal::ZERO {
            line.credit_amount * rate
        } else {
            Decimal::ZERO
        };
        journal_entry_line::ActiveModel {
            id: Set(line.id),
            journal_entry_id: Set(entry.id),
            account_id: Set(line.account_id),
            debit_amount: Set(line.debit_amount),
            credit_amount: Set(line.credit_amount),
            currency_code: Set(Some(line_currency)),
            exchange_rate: Set(rate),
            base_debit_amount: Set(base_debit),
            base_credit_amount: Set(base_credit),
            org_unit_id: Set(line.org_unit_id.or(entry.org_unit_id)),
            cost_center_id: Set(line.cost_center_id),
            line_index: Set(if line.line_index > 0 {
                line.line_index
            } else {
                idx as i32 + 1
            }),
            description: Set(line.description.clone()),
            entity_type: Set(line.entity_type.clone()),
            entity_id: Set(line.entity_id),
        }
    }))
    .exec(db)
    .await
    .map_err(|error| DomainError::Internal(error.to_string()))?;
    Ok(())
}

async fn apply_account_balance_deltas(
    db: &impl ConnectionTrait,
    entry: &DomainJournalEntry,
) -> Result<(), DomainError> {
    if !matches!(
        entry.status,
        JournalPostingStatus::Posted | JournalPostingStatus::Reconciled
    ) {
        return Ok(());
    }

    if entry.lines.is_empty() {
        return Ok(());
    }

    let now = Utc::now();
    for line in &entry.lines {
        let currency = line
            .currency_code
            .as_deref()
            .unwrap_or(&entry.currency_code)
            .to_uppercase();
        let org_unit_id = line.org_unit_id.or(entry.org_unit_id);
        let cost_center_id = line.cost_center_id;
        let calendar_id = entry.calendar_id;
        let balance_key =
            DomainAccountBalance::make_key(calendar_id, org_unit_id, cost_center_id, &currency);
        let rate = if line.exchange_rate > Decimal::ZERO {
            line.exchange_rate
        } else {
            entry.exchange_rate
        };
        let base_debit = if line.base_debit_amount > Decimal::ZERO {
            line.base_debit_amount
        } else if line.debit_amount > Decimal::ZERO {
            line.debit_amount * rate
        } else {
            Decimal::ZERO
        };
        let base_credit = if line.base_credit_amount > Decimal::ZERO {
            line.base_credit_amount
        } else if line.credit_amount > Decimal::ZERO {
            line.credit_amount * rate
        } else {
            Decimal::ZERO
        };

        let active = account_balance::ActiveModel {
            id: Set(Uuid::new_v4()),
            org_id: Set(entry.org_id),
            account_id: Set(line.account_id),
            calendar_id: Set(calendar_id),
            org_unit_id: Set(org_unit_id),
            cost_center_id: Set(cost_center_id),
            currency_code: Set(currency),
            balance_key: Set(balance_key),
            opening_debit: Set(Decimal::ZERO),
            opening_credit: Set(Decimal::ZERO),
            period_debit: Set(line.debit_amount),
            period_credit: Set(line.credit_amount),
            base_opening_debit: Set(Decimal::ZERO),
            base_opening_credit: Set(Decimal::ZERO),
            base_period_debit: Set(base_debit),
            base_period_credit: Set(base_credit),
            updated_at: Set(now),
        };

        AccountBalanceEntity::insert(active)
            .on_conflict(
                OnConflict::columns([
                    account_balance::Column::OrgId,
                    account_balance::Column::AccountId,
                    account_balance::Column::BalanceKey,
                ])
                .values([
                    (
                        account_balance::Column::PeriodDebit,
                        Expr::col((
                            account_balance::Entity,
                            account_balance::Column::PeriodDebit,
                        ))
                        .add(line.debit_amount),
                    ),
                    (
                        account_balance::Column::PeriodCredit,
                        Expr::col((
                            account_balance::Entity,
                            account_balance::Column::PeriodCredit,
                        ))
                        .add(line.credit_amount),
                    ),
                    (
                        account_balance::Column::BasePeriodDebit,
                        Expr::col((
                            account_balance::Entity,
                            account_balance::Column::BasePeriodDebit,
                        ))
                        .add(base_debit),
                    ),
                    (
                        account_balance::Column::BasePeriodCredit,
                        Expr::col((
                            account_balance::Entity,
                            account_balance::Column::BasePeriodCredit,
                        ))
                        .add(base_credit),
                    ),
                    (account_balance::Column::UpdatedAt, Expr::value(now)),
                ])
                .to_owned(),
            )
            .exec(db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
    }
    Ok(())
}

async fn load_journal_lines(
    db: &impl ConnectionTrait,
    headers: &[journal_entry::Model],
) -> Result<HashMap<Uuid, Vec<JournalEntryLine>>, DomainError> {
    let mut by_entry: HashMap<Uuid, Vec<JournalEntryLine>> = HashMap::new();
    for batch in headers.chunks(500) {
        let lines = JournalEntryLineEntity::find()
            .filter(
                journal_entry_line::Column::JournalEntryId
                    .is_in(batch.iter().map(|header| header.id)),
            )
            .order_by_asc(journal_entry_line::Column::Id)
            .all(db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        for line in lines {
            by_entry
                .entry(line.journal_entry_id)
                .or_default()
                .push(JournalEntryLine {
                    id: line.id,
                    account_id: line.account_id,
                    debit_amount: line.debit_amount,
                    credit_amount: line.credit_amount,
                    currency_code: line.currency_code,
                    exchange_rate: line.exchange_rate,
                    base_debit_amount: line.base_debit_amount,
                    base_credit_amount: line.base_credit_amount,
                    org_unit_id: line.org_unit_id,
                    cost_center_id: line.cost_center_id,
                    line_index: line.line_index,
                    description: line.description,
                    entity_type: line.entity_type,
                    entity_id: line.entity_id,
                });
        }
    }
    Ok(by_entry)
}

async fn inflate_journal_entries(
    db: &impl ConnectionTrait,
    models: Vec<journal_entry::Model>,
) -> Result<Vec<DomainJournalEntry>, DomainError> {
    let mut lines = load_journal_lines(db, &models).await?;
    Ok(models
        .into_iter()
        .map(|model| {
            let entry_lines = lines.remove(&model.id).unwrap_or_default();
            map_journal_entry_model_to_domain(model, entry_lines)
        })
        .collect())
}

async fn has_active_payroll_disbursement(
    db: &impl ConnectionTrait,
    org_id: Uuid,
    accrual_id: Uuid,
    voucher_reference: &str,
) -> Result<bool, DomainError> {
    JournalEntryEntity::find()
        .filter(journal_entry::Column::OrgId.eq(org_id))
        .filter(journal_entry::Column::SourceType.eq("disbursement_voucher"))
        .filter(
            Condition::any()
                .add(journal_entry::Column::SourceId.eq(accrual_id))
                .add(journal_entry::Column::ReferenceNumber.eq(voucher_reference)),
        )
        .filter(journal_entry::Column::Status.is_in(["posted", "reconciled"]))
        .filter(
            Condition::any()
                .add(journal_entry::Column::IsReversed.eq(false))
                .add(journal_entry::Column::IsReversed.is_null()),
        )
        .one(db)
        .await
        .map(|entry| entry.is_some())
        .map_err(|error| DomainError::Internal(error.to_string()))
}

fn journal_header(entry: &DomainJournalEntry) -> journal_entry::ActiveModel {
    journal_entry::ActiveModel {
        id: Set(entry.id),
        org_id: Set(entry.org_id),
        reference_number: Set(entry.reference_number.clone()),
        accounting_date: Set(entry.accounting_date),
        amount: Set(entry.amount),
        base_amount: Set(entry.base_amount),
        currency_code: Set(entry.currency_code.clone()),
        exchange_rate: Set(entry.exchange_rate),
        debit_account_id: Set(Some(entry.debit_account_id)),
        credit_account_id: Set(Some(entry.credit_account_id)),
        description: Set(entry.description.clone()),
        description_ar: Set(entry.description_ar.clone()),
        source_type: Set(Some(entry.source_type.clone())),
        source_id: Set(entry.source_id),
        status: Set(Some(entry.status.to_string())),
        is_reversed: Set(Some(entry.is_reversed)),
        reversed_by: Set(entry.reversed_by),
        reversal_reason: Set(entry.reversal_reason.clone()),
        created_by: Set(entry.created_by),
        updated_by: Set(entry.updated_by),
        org_unit_id: Set(entry.org_unit_id),
        calendar_id: Set(entry.calendar_id),
        period_id: Set(entry.period_id),
        document_type: Set(entry.document_type.clone()),
        version: Set(entry.version),
        created_at: Set(entry.created_at.into()),
        updated_at: Set(Some(entry.updated_at.into())),
    }
}

fn map_journal_entry_model_to_domain(
    m: journal_entry::Model,
    lines: Vec<JournalEntryLine>,
) -> DomainJournalEntry {
    DomainJournalEntry {
        id: m.id,
        org_id: m.org_id,
        reference_number: m.reference_number,
        accounting_date: m.accounting_date,
        amount: m.amount,
        base_amount: m.base_amount,
        currency_code: m.currency_code,
        exchange_rate: m.exchange_rate,
        debit_account_id: m.debit_account_id.unwrap_or_default(),
        credit_account_id: m.credit_account_id.unwrap_or_default(),
        description: m.description,
        description_ar: m.description_ar,
        source_type: m.source_type.unwrap_or_else(|| "manual".into()),
        source_id: m.source_id,
        status: match m.status.as_deref().unwrap_or("posted") {
            "draft" => JournalPostingStatus::Draft,
            "reconciled" => JournalPostingStatus::Reconciled,
            "reversed" => JournalPostingStatus::Reversed,
            _ => JournalPostingStatus::Posted,
        },
        lines,
        is_reversed: m.is_reversed.unwrap_or(false),
        reversed_by: m.reversed_by,
        reversal_reason: m.reversal_reason,
        created_by: m.created_by,
        created_at: m.created_at.into(),
        updated_at: m
            .updated_at
            .map(Into::into)
            .unwrap_or_else(|| m.created_at.into()),
        updated_by: m.updated_by,
        org_unit_id: m.org_unit_id,
        calendar_id: m.calendar_id,
        period_id: m.period_id,
        document_type: m.document_type,
        version: m.version,
    }
}

#[async_trait]
impl JournalEntryRepository for FinanceRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainJournalEntry>, DomainError> {
        let model = JournalEntryEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let Some(model) = model else {
            return Ok(None);
        };
        let mut lines = load_journal_lines(&self.db, std::slice::from_ref(&model)).await?;
        Ok(Some(map_journal_entry_model_to_domain(
            model,
            lines.remove(&id).unwrap_or_default(),
        )))
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DomainJournalEntry>, DomainError> {
        let models = JournalEntryEntity::find()
            .filter(journal_entry::Column::OrgId.eq(org_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        inflate_journal_entries(&self.db, models).await
    }

    async fn find_for_account_statement(
        &self,
        org_id: Uuid,
        account_id: Uuid,
        end_date: Option<chrono::NaiveDate>,
    ) -> Result<Vec<DomainJournalEntry>, DomainError> {
        let matching_lines = JournalEntryLineEntity::find()
            .select_only()
            .column(journal_entry_line::Column::JournalEntryId)
            .filter(journal_entry_line::Column::AccountId.eq(account_id))
            .into_query();
        let mut query = JournalEntryEntity::find()
            .filter(journal_entry::Column::OrgId.eq(org_id))
            .filter(
                Condition::any()
                    .add(journal_entry::Column::Id.in_subquery(matching_lines))
                    .add(journal_entry::Column::DebitAccountId.eq(account_id))
                    .add(journal_entry::Column::CreditAccountId.eq(account_id)),
            );
        if let Some(end_date) = end_date {
            query = query.filter(journal_entry::Column::AccountingDate.lte(end_date));
        }
        let models = query
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        inflate_journal_entries(&self.db, models).await
    }

    async fn find_by_source(
        &self,
        org_id: Uuid,
        source_type: &str,
        source_id: Uuid,
    ) -> Result<Vec<DomainJournalEntry>, DomainError> {
        let models = JournalEntryEntity::find()
            .filter(journal_entry::Column::OrgId.eq(org_id))
            .filter(journal_entry::Column::SourceType.eq(source_type))
            .filter(journal_entry::Column::SourceId.eq(source_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        inflate_journal_entries(&self.db, models).await
    }

    async fn account_balances_at(
        &self,
        org_id: Uuid,
        date: chrono::NaiveDate,
    ) -> Result<LedgerAccountBalances, DomainError> {
        let backend = self.db.get_database_backend();
        let postgres = backend == sea_orm::DatabaseBackend::Postgres;
        let (org_param, date_param) = if postgres { ("$1", "$2") } else { ("?", "?") };
        let (debit, credit, group) = if postgres {
            (
                "SUM(debit)",
                "SUM(credit)",
                "GROUP BY account_id, currency_code",
            )
        } else {
            ("debit", "credit", "")
        };
        // SQLite sums NUMERIC values using floating point, so sum its decimal rows in Rust.
        let sql = format!(
            "WITH posted AS (
                SELECT id, currency_code
                FROM journal_entries
                WHERE org_id = {org_param} AND accounting_date <= {date_param}
                    AND COALESCE(status, 'posted') <> 'draft'
             ), movements AS (
                SELECT line.account_id, COALESCE(line.currency_code, p.currency_code) AS currency_code, line.debit_amount AS debit, line.credit_amount AS credit
                FROM posted p JOIN journal_entry_lines line ON line.journal_entry_id = p.id
             )
             SELECT account_id, currency_code, CAST({debit} AS TEXT) AS debit,
                CAST({credit} AS TEXT) AS credit FROM movements {group}"
        );
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                backend,
                sql,
                [org_id.into(), date.into()],
            ))
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let mut balances = LedgerAccountBalances::new();
        for row in rows {
            let account_id = row
                .try_get::<Uuid>("", "account_id")
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            let currency = row
                .try_get::<String>("", "currency_code")
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            let amount = |column| -> Result<Decimal, DomainError> {
                let text = row
                    .try_get::<String>("", column)
                    .map_err(|error| DomainError::Internal(error.to_string()))?;
                text.parse()
                    .or_else(|_| Decimal::from_scientific(&text))
                    .map_err(|error| DomainError::Internal(error.to_string()))
            };
            *balances
                .entry(account_id)
                .or_default()
                .entry(currency)
                .or_default() += amount("debit")? - amount("credit")?;
        }
        Ok(balances)
    }

    async fn save(
        &self,
        ctx: &RequestContext,
        entry: &DomainJournalEntry,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != entry.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        entry.validate_balance().map_err(DomainError::Validation)?;
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if entry.source_type == "disbursement_voucher"
            && let Some(period) = entry.reference_number.strip_prefix("PAYROLL-DISB-")
            && let Some(accrual_id) = entry.source_id.filter(|id| *id != entry.id)
        {
            // Serializes settlement against attempts to reverse the same accrual.
            let locked = JournalEntryEntity::update_many()
                .col_expr(
                    journal_entry::Column::Version,
                    Expr::col(journal_entry::Column::Version).add(1),
                )
                .filter(journal_entry::Column::OrgId.eq(entry.org_id))
                .filter(journal_entry::Column::Id.eq(accrual_id))
                .filter(journal_entry::Column::SourceType.eq("payroll_accrual"))
                .filter(journal_entry::Column::ReferenceNumber.eq(format!("PAYROLL-{period}")))
                .filter(journal_entry::Column::Status.is_in(["posted", "reconciled"]))
                .filter(
                    Condition::any()
                        .add(journal_entry::Column::IsReversed.eq(false))
                        .add(journal_entry::Column::IsReversed.is_null()),
                )
                .exec(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            if locked.rows_affected != 1
                || has_active_payroll_disbursement(
                    &txn,
                    entry.org_id,
                    accrual_id,
                    &entry.reference_number,
                )
                .await?
            {
                return Err(DomainError::ConcurrencyConflict(
                    "Payroll is already settled or its accrual changed".into(),
                ));
            }
        }
        let active = journal_header(entry);
        let existing = JournalEntryEntity::find_by_id(entry.id)
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if existing.is_some() {
            return Err(DomainError::ConcurrencyConflict(
                "Journal entry already exists; use a reversal for posted entries".into(),
            ));
        }
        active
            .insert(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        insert_journal_lines(&txn, entry).await?;
        apply_account_balance_deltas(&txn, entry).await?;
        if entry.source_type == "closing" {
            use crate::models::academic_calendar;
            let calendar_id = entry
                .calendar_id
                .filter(|id| Some(*id) == entry.source_id)
                .ok_or_else(|| {
                    DomainError::Validation("Closing journal requires its calendar".into())
                })?;
            let locked = academic_calendar::Entity::update_many()
                .col_expr(
                    academic_calendar::Column::ClosingEntryId,
                    Expr::value(entry.id),
                )
                .col_expr(academic_calendar::Column::Status, Expr::value("closed"))
                .col_expr(academic_calendar::Column::IsLocked, Expr::value(true))
                .col_expr(
                    academic_calendar::Column::LockedAt,
                    Expr::value(entry.updated_at),
                )
                .col_expr(
                    academic_calendar::Column::LockedBy,
                    Expr::value(ctx.user_id()),
                )
                .col_expr(
                    academic_calendar::Column::UpdatedAt,
                    Expr::value(entry.updated_at),
                )
                .filter(academic_calendar::Column::Id.eq(calendar_id))
                .filter(academic_calendar::Column::OrgId.eq(entry.org_id))
                .filter(academic_calendar::Column::ClosingEntryId.is_null())
                .filter(academic_calendar::Column::IsLocked.eq(false))
                .filter(academic_calendar::Column::Status.is_not_in(["closed", "archived"]))
                .exec(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            if locked.rows_affected != 1 {
                return Err(DomainError::ConcurrencyConflict(
                    "Accounting calendar is already closed or locked".into(),
                ));
            }
            super::domain_event_persistence::insert_event(
                &txn,
                ctx,
                &DomainEvent::AcademicCalendarUpdated {
                    year_id: calendar_id,
                    org_id: entry.org_id,
                    timestamp: entry.updated_at,
                },
                entry.org_id,
                "academic_calendar",
                Some(calendar_id),
                None,
            )
            .await?;
        }
        let event = if entry.status == JournalPostingStatus::Posted {
            DomainEvent::JournalEntryPosted {
                entry_id: entry.id,
                amount: entry.amount,
                timestamp: entry.updated_at,
            }
        } else {
            DomainEvent::JournalEntrySaved {
                entry_id: entry.id,
                org_id: entry.org_id,
                status: entry.status.to_string(),
                timestamp: entry.updated_at,
            }
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            entry.org_id,
            "journal_entry",
            Some(entry.id),
            entry.org_unit_id,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn save_reversal(
        &self,
        ctx: &RequestContext,
        entry: &DomainJournalEntry,
        original_id: Uuid,
        reason: &str,
        receipt: Option<(Uuid, Option<(&DomainStudentFee, &DomainStudentFee)>)>,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != entry.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        entry.validate_balance().map_err(DomainError::Validation)?;
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let update = JournalEntryEntity::update_many()
            .col_expr(journal_entry::Column::IsReversed, Expr::value(true))
            .col_expr(
                journal_entry::Column::ReversedBy,
                Expr::value(entry.created_by),
            )
            .col_expr(
                journal_entry::Column::ReversalReason,
                Expr::value(reason.to_owned()),
            )
            .col_expr(
                journal_entry::Column::UpdatedAt,
                Expr::value(entry.updated_at),
            )
            .col_expr(
                journal_entry::Column::Version,
                Expr::col(journal_entry::Column::Version).add(1),
            )
            .filter(journal_entry::Column::Id.eq(original_id))
            .filter(journal_entry::Column::OrgId.eq(entry.org_id))
            .filter(
                Condition::any()
                    .add(journal_entry::Column::IsReversed.eq(false))
                    .add(journal_entry::Column::IsReversed.is_null()),
            );
        let update = update
            .filter(journal_entry::Column::Status.eq("posted"))
            .exec(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if update.rows_affected != 1 {
            return Err(DomainError::ConcurrencyConflict(
                "Journal entry was already reversed".into(),
            ));
        }
        let original = JournalEntryEntity::find_by_id(original_id)
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if let Some(original) =
            original.filter(|row| row.source_type.as_deref() == Some("payroll_accrual"))
            && let Some(period) = original.reference_number.strip_prefix("PAYROLL-")
            && has_active_payroll_disbursement(
                &txn,
                entry.org_id,
                original_id,
                &format!("PAYROLL-DISB-{period}"),
            )
            .await?
        {
            return Err(DomainError::Conflict(
                "Reverse the payroll disbursement before reversing its accrual".into(),
            ));
        }
        if let Some((payment_id, fee_update)) = receipt {
            if JournalEntryEntity::find()
                .filter(journal_entry::Column::OrgId.eq(entry.org_id))
                .filter(journal_entry::Column::SourceId.eq(payment_id))
                .filter(journal_entry::Column::SourceType.eq("student_fee_refund"))
                .one(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?
                .is_some()
            {
                return Err(DomainError::Conflict(
                    "A receipt with refunds cannot be corrected".into(),
                ));
            }
            if let Some((previous, updated)) = fee_update {
                update_fee_balance(&txn, previous, updated).await?;
            }
        }
        journal_header(entry)
            .insert(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        insert_journal_lines(&txn, entry).await?;
        apply_account_balance_deltas(&txn, entry).await?;
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::JournalEntryReversed {
                entry_id: original_id,
                reversal_id: entry.id,
                timestamp: entry.updated_at,
            },
            entry.org_id,
            "journal_entry",
            Some(original_id),
            entry.org_unit_id,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn delete(
        &self,
        ctx: &RequestContext,
        entry: &DomainJournalEntry,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != entry.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let id = entry.id;
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        JournalEntryLineEntity::delete_many()
            .filter(journal_entry_line::Column::JournalEntryId.eq(id))
            .exec(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let deleted = JournalEntryEntity::delete_by_id(id)
            .filter(journal_entry::Column::OrgId.eq(entry.org_id))
            .exec(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if deleted.rows_affected != 1 {
            return Err(DomainError::NotFound(format!(
                "Journal entry {} not found",
                id
            )));
        }
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::JournalEntryDeleted {
                entry_id: id,
                org_id: entry.org_id,
                timestamp: chrono::Utc::now(),
            },
            entry.org_id,
            "journal_entry",
            Some(id),
            entry.org_unit_id,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }
}

fn map_fee_template_model_to_domain(m: fee_template::Model) -> DomainFeeTemplate {
    DomainFeeTemplate {
        id: m.id,
        org_id: m.org_id,
        code: m.code.unwrap_or_default(),
        name: m.name,
        name_ar: m.name_ar,
        category: m.category.unwrap_or_else(|| "tuition".into()),
        default_amount: m.default_amount,
        currency_code: m.currency_code.unwrap_or_else(|| "SAR".into()),
        revenue_account_id: m.revenue_account_id,
        receivable_account_id: m.receivable_account_id,
        applicable_levels: m
            .applicable_levels
            .and_then(|v| serde_json::from_value(v).ok()),
        applicable_study_modes: m
            .applicable_study_modes
            .and_then(|v| serde_json::from_value(v).ok()),
        frequency: match m
            .frequency
            .as_deref()
            .unwrap_or("per_term")
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "once" => FeeFrequency::Once,
            "monthly" => FeeFrequency::Monthly,
            "annual" | "yearly" => FeeFrequency::Annual,
            _ => FeeFrequency::PerTerm,
        },
        is_mandatory: m.is_mandatory,
        is_active: m.is_active.unwrap_or(true),
        tax_rate: m.tax_rate,
        is_tax_inclusive: m.is_tax_inclusive,
        created_at: m.created_at.into(),
        updated_at: m.updated_at.into(),
    }
}

#[async_trait]
impl FeeTemplateRepository for FinanceRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainFeeTemplate>, DomainError> {
        let model = FeeTemplateEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_fee_template_model_to_domain))
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DomainFeeTemplate>, DomainError> {
        let models = FeeTemplateEntity::find()
            .filter(fee_template::Column::OrgId.eq(org_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_fee_template_model_to_domain)
            .collect())
    }

    async fn save(
        &self,
        ctx: &RequestContext,
        template: &DomainFeeTemplate,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != template.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let active = fee_template::ActiveModel {
            id: Set(template.id),
            org_id: Set(template.org_id),
            code: Set(Some(template.code.clone())),
            name: Set(template.name.clone()),
            name_ar: Set(template.name_ar.clone()),
            category: Set(Some(template.category.clone())),
            default_amount: Set(template.default_amount),
            currency_code: Set(Some(template.currency_code.clone())),
            revenue_account_id: Set(template.revenue_account_id),
            receivable_account_id: Set(template.receivable_account_id),
            applicable_levels: Set(template
                .applicable_levels
                .as_ref()
                .and_then(|v| serde_json::to_value(v).ok())),
            applicable_study_modes: Set(template
                .applicable_study_modes
                .as_ref()
                .and_then(|v| serde_json::to_value(v).ok())),
            frequency: Set(Some(template.frequency.to_string())),
            is_mandatory: Set(template.is_mandatory),
            is_active: Set(Some(template.is_active)),
            tax_rate: Set(template.tax_rate),
            is_tax_inclusive: Set(template.is_tax_inclusive),
            created_at: Set(template.created_at.into()),
            updated_at: Set(template.updated_at.into()),
        };

        let existing = FeeTemplateEntity::find_by_id(template.id)
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if existing
            .as_ref()
            .is_some_and(|stored| stored.org_id != template.org_id)
        {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let event = if existing.is_some() {
            active
                .update(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::FeeTemplateUpdated {
                template_id: template.id,
                org_id: template.org_id,
                timestamp: template.updated_at,
            }
        } else {
            active
                .insert(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::FeeTemplateCreated {
                template_id: template.id,
                org_id: template.org_id,
                code: template.code.clone(),
                timestamp: template.created_at,
            }
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            template.org_id,
            "fee_template",
            Some(template.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))
    }

    async fn delete(
        &self,
        ctx: &RequestContext,
        template: &DomainFeeTemplate,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != template.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let deleted = FeeTemplateEntity::delete_many()
            .filter(fee_template::Column::Id.eq(template.id))
            .filter(fee_template::Column::OrgId.eq(template.org_id))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if deleted.rows_affected != 1 {
            return Err(DomainError::NotFound(format!(
                "Fee template {} not found",
                template.id
            )));
        }
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::FeeTemplateDeleted {
                template_id: template.id,
                org_id: template.org_id,
                timestamp: chrono::Utc::now(),
            },
            template.org_id,
            "fee_template",
            Some(template.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))
    }
}

fn map_discount_template_model_to_domain(m: discount_template::Model) -> DomainDiscountTemplate {
    DomainDiscountTemplate {
        id: m.id,
        org_id: m.org_id,
        code: m.code,
        name: m.name,
        name_ar: m.name_ar,
        discount_type: match m.discount_type.as_str() {
            "fixed_amount" => DiscountType::FixedAmount,
            _ => DiscountType::Percentage,
        },
        value: m.value,
        eligibility_rules: m.eligibility_rules,
        is_approval_required: m.is_approval_required,
        is_auto_apply: m.is_auto_apply,
        is_stackable: m.is_stackable,
        priority: m.priority as u32,
        is_active: m.is_active,
        created_at: m.created_at.into(),
        updated_at: m.updated_at.into(),
    }
}

#[async_trait]
impl DiscountTemplateRepository for FinanceRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainDiscountTemplate>, DomainError> {
        let model = DiscountTemplateEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_discount_template_model_to_domain))
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DomainDiscountTemplate>, DomainError> {
        let models = DiscountTemplateEntity::find()
            .filter(discount_template::Column::OrgId.eq(org_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_discount_template_model_to_domain)
            .collect())
    }

    async fn save(
        &self,
        ctx: &RequestContext,
        d: &DomainDiscountTemplate,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != d.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let active = discount_template::ActiveModel {
            id: Set(d.id),
            org_id: Set(d.org_id),
            code: Set(d.code.clone()),
            name: Set(d.name.clone()),
            name_ar: Set(d.name_ar.clone()),
            discount_type: Set(match d.discount_type {
                DiscountType::FixedAmount => "fixed_amount".into(),
                DiscountType::Percentage => "percentage".into(),
            }),
            value: Set(d.value),
            eligibility_rules: Set(d.eligibility_rules.clone()),
            is_approval_required: Set(d.is_approval_required),
            is_auto_apply: Set(d.is_auto_apply),
            is_stackable: Set(d.is_stackable),
            priority: Set(d.priority as i32),
            is_active: Set(d.is_active),
            created_at: Set(d.created_at.into()),
            updated_at: Set(d.updated_at.into()),
        };

        let existing = DiscountTemplateEntity::find_by_id(d.id)
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if existing
            .as_ref()
            .is_some_and(|stored| stored.org_id != d.org_id)
        {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let event = if existing.is_some() {
            active
                .update(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::DiscountTemplateUpdated {
                template_id: d.id,
                org_id: d.org_id,
                timestamp: d.updated_at,
            }
        } else {
            active
                .insert(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::DiscountTemplateCreated {
                template_id: d.id,
                org_id: d.org_id,
                code: d.code.clone(),
                timestamp: d.created_at,
            }
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            d.org_id,
            "discount_template",
            Some(d.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))
    }

    async fn delete(
        &self,
        ctx: &RequestContext,
        template: &DomainDiscountTemplate,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != template.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let deleted = DiscountTemplateEntity::delete_many()
            .filter(discount_template::Column::Id.eq(template.id))
            .filter(discount_template::Column::OrgId.eq(template.org_id))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if deleted.rows_affected != 1 {
            return Err(DomainError::NotFound(format!(
                "Discount template {} not found",
                template.id
            )));
        }
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::DiscountTemplateDeleted {
                template_id: template.id,
                org_id: template.org_id,
                timestamp: chrono::Utc::now(),
            },
            template.org_id,
            "discount_template",
            Some(template.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))
    }
}

fn build_student_fee_list_query(
    org_id: Uuid,
    filter: &orbis_domain::queries::filters::StudentFeeFilter,
    backend: sea_orm::DatabaseBackend,
) -> sea_orm::Select<StudentFeeEntity> {
    let placeholder = |index| match backend {
        sea_orm::DatabaseBackend::Postgres => format!("${index}"),
        _ => "?".to_string(),
    };
    let mut query = StudentFeeEntity::find().filter(student_fee::Column::OrgId.eq(org_id));
    if let Some(student_id) = filter.student_id {
        query = query.filter(student_fee::Column::StudentId.eq(student_id));
    }
    if let Some(org_unit_id) = filter.org_unit_id {
        query = query.filter(Expr::cust_with_values(
            format!(
                "EXISTS (SELECT 1 FROM students s \
             WHERE s.id = student_fees.student_id \
               AND s.org_id = student_fees.org_id \
               AND s.org_unit_id = {})",
                placeholder(1)
            ),
            [org_unit_id],
        ));
    }
    if let Some(currency_code) = filter
        .currency_code
        .as_deref()
        .map(str::trim)
        .filter(|currency| !currency.is_empty())
    {
        query = query.filter(Expr::cust_with_values(
            format!(
                "EXISTS (SELECT 1 FROM fee_templates ft \
                 WHERE ft.id = student_fees.fee_template_id \
                   AND ft.org_id = student_fees.org_id \
                   AND ft.currency_code = {})",
                placeholder(1)
            ),
            [currency_code.to_string()],
        ));
    }
    if let Some(period_id) = filter.period_id {
        query = query.filter(student_fee::Column::PeriodId.eq(Some(period_id)));
    }
    if let Some(from_date) = filter.from_date {
        query = query.filter(student_fee::Column::DueDate.gte(from_date));
    }
    if let Some(to_date) = filter.to_date {
        query = query.filter(student_fee::Column::DueDate.lte(to_date));
    }
    if let Some(status) = filter.status.as_deref() {
        query = query.filter(student_fee::Column::Status.eq(status));
    }
    if filter.only_unpaid == Some(true) || filter.is_overdue == Some(true) {
        query = query
            .filter(Expr::cust(
                "COALESCE(balance_due, net_amount - COALESCE(paid_amount, 0)) > 0",
            ))
            .filter(student_fee::Column::Status.is_in(["pending", "partially_paid", "overdue"]));
    }
    if let Some(search) = filter
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let pattern = format!("%{search}%");
        query = query.filter(Expr::cust_with_values(
            format!(
                "(LOWER(CAST(student_fees.id AS TEXT)) LIKE LOWER({}) \
             OR LOWER(CAST(student_fees.student_id AS TEXT)) LIKE LOWER({}) \
             OR LOWER(CAST(student_fees.fee_template_id AS TEXT)) LIKE LOWER({}) \
             OR LOWER(CAST(student_fees.status AS TEXT)) LIKE LOWER({}) \
             OR EXISTS (SELECT 1 FROM students s \
               INNER JOIN persons p ON s.person_id = p.id \
               WHERE s.id = student_fees.student_id \
                 AND s.org_id = student_fees.org_id \
                 AND (LOWER(s.student_number) LIKE LOWER({}) \
                   OR LOWER(COALESCE(p.first_name, '') || ' ' || COALESCE(p.last_name, '')) LIKE LOWER({}) \
                   OR LOWER(COALESCE(p.first_name_ar, '') || ' ' || COALESCE(p.last_name_ar, '')) LIKE LOWER({}))) \
             OR EXISTS (SELECT 1 FROM fee_templates ft \
               WHERE ft.id = student_fees.fee_template_id \
                 AND ft.org_id = student_fees.org_id \
                 AND (LOWER(ft.name) LIKE LOWER({}) OR LOWER(ft.name_ar) LIKE LOWER({}))))",
                placeholder(1),
                placeholder(2),
                placeholder(3),
                placeholder(4),
                placeholder(5),
                placeholder(6),
                placeholder(7),
                placeholder(8),
                placeholder(9),
            ),
            [
                pattern.clone(),
                pattern.clone(),
                pattern.clone(),
                pattern.clone(),
                pattern.clone(),
                pattern.clone(),
                pattern.clone(),
                pattern.clone(),
                pattern,
            ],
        ));
    }
    query
}

fn build_payment_list_query(
    org_id: Uuid,
    filter: &orbis_domain::queries::filters::PaymentFilter,
    backend: sea_orm::DatabaseBackend,
) -> sea_orm::Select<PaymentEntity> {
    let placeholder = |index| match backend {
        sea_orm::DatabaseBackend::Postgres => format!("${index}"),
        _ => "?".to_string(),
    };
    let mut query = PaymentEntity::find().filter(payment::Column::OrgId.eq(org_id));
    if let Some(student_id) = filter.student_id {
        query = query.filter(payment::Column::StudentId.eq(student_id));
    }
    if let Some(org_unit_id) = filter.org_unit_id {
        query = query.filter(Expr::cust_with_values(
            format!(
                "COALESCE(payments.org_unit_id, (SELECT s.org_unit_id FROM students s WHERE s.id = payments.student_id AND s.org_id = payments.org_id)) = {}",
                placeholder(1),
            ),
            [org_unit_id],
        ));
    }
    if let Some(currency_code) = filter
        .currency_code
        .as_deref()
        .map(str::trim)
        .filter(|currency| !currency.is_empty())
    {
        query = query.filter(payment::Column::CurrencyCode.eq(currency_code));
    }
    if let Some(enrollment_id) = filter.enrollment_id {
        query = query.filter(payment::Column::EnrollmentId.eq(enrollment_id));
    }
    if let Some(fee_id) = filter.fee_id {
        query = query.filter(payment::Column::FeeId.eq(fee_id));
    }
    if let Some(method) = filter.method {
        query = query.filter(payment::Column::Method.eq(method.to_string()));
    }
    if let Some(from_date) = filter.from_date {
        query = query.filter(payment::Column::PaidAt.gte(from_date));
    }
    if let Some(to_date) = filter.to_date_exclusive {
        query = query.filter(payment::Column::PaidAt.lt(to_date));
    }
    if let Some(search) = filter
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let pattern = format!("%{search}%");
        query = query.filter(Expr::cust_with_values(
            format!(
                "(LOWER(CAST(payments.id AS TEXT)) LIKE LOWER({}) \
             OR LOWER(CAST(payments.student_id AS TEXT)) LIKE LOWER({}) \
             OR LOWER(payments.receipt_number) LIKE LOWER({}) \
             OR LOWER(payments.reference) LIKE LOWER({}) \
             OR LOWER(payments.payer_name) LIKE LOWER({}) \
             OR LOWER(payments.payer_phone) LIKE LOWER({}) \
             OR LOWER(payments.notes) LIKE LOWER({}) \
             OR LOWER(payments.method) LIKE LOWER({}) \
             OR EXISTS (SELECT 1 FROM students s \
               INNER JOIN persons p ON s.person_id = p.id \
               WHERE s.id = payments.student_id \
                 AND s.org_id = payments.org_id \
                 AND (LOWER(s.student_number) LIKE LOWER({}) \
                   OR LOWER(COALESCE(p.first_name, '') || ' ' || COALESCE(p.last_name, '')) LIKE LOWER({}) \
                   OR LOWER(COALESCE(p.first_name_ar, '') || ' ' || COALESCE(p.last_name_ar, '')) LIKE LOWER({}))))",
                placeholder(1),
                placeholder(2),
                placeholder(3),
                placeholder(4),
                placeholder(5),
                placeholder(6),
                placeholder(7),
                placeholder(8),
                placeholder(9),
                placeholder(10),
                placeholder(11),
            ),
            [
                pattern.clone(),
                pattern.clone(),
                pattern.clone(),
                pattern.clone(),
                pattern.clone(),
                pattern.clone(),
                pattern.clone(),
                pattern.clone(),
                pattern.clone(),
                pattern.clone(),
                pattern,
            ],
        ));
    }
    query
}

fn fee_model(fee: &DomainStudentFee) -> student_fee::ActiveModel {
    student_fee::ActiveModel {
        id: Set(fee.id),
        org_id: Set(fee.org_id),
        period_id: Set(Some(fee.period_id)),
        student_id: Set(fee.student_id),
        enrollment_id: Set(fee.enrollment_id),
        fee_template_id: Set(fee.fee_template_id),
        original_amount: Set(fee.original_amount),
        discount_amount: Set(fee.discount_amount),
        subtotal_amount: Set(fee.subtotal_amount),
        tax_rate: Set(fee.tax_rate),
        tax_amount: Set(fee.tax_amount),
        net_amount: Set(fee.net_amount),
        paid_amount: Set(Some(fee.paid_amount)),
        balance_due: Set(Some(fee.balance_due)),
        status: Set(fee.status.to_string()),
        due_date: Set(fee.due_date),
        discount_details: Set(fee.discount_details.clone()),
        installment_number: Set(fee.installment_number.map(|n| n as i32)),
        billing_key: Set(fee.billing_key.clone()),
        notes: Set(fee.notes.clone()),
        created_by: Set(fee.created_by),
        created_at: Set(fee.created_at.into()),
        updated_at: Set(fee.updated_at.into()),
    }
}

fn payment_model(p: &DomainPayment) -> payment::ActiveModel {
    payment::ActiveModel {
        id: Set(p.id),
        org_id: Set(p.org_id),
        fee_id: Set(p.fee_id),
        enrollment_id: Set(p.enrollment_id),
        student_id: Set(p.student_id),
        account_id: Set(p.account_id),
        amount: Set(p.amount),
        currency_code: Set(Some(p.currency_code.clone())),
        exchange_rate: Set(Some(p.exchange_rate)),
        base_amount: Set(Some(p.base_amount)),
        method: Set(p.method.to_string()),
        reference: Set(p.reference.clone()),
        receipt_number: Set(p.receipt_number.clone()),
        journal_entry_id: Set(p.journal_entry_id),
        payer_name: Set(p.payer_name.clone()),
        payer_phone: Set(p.payer_phone.clone()),
        notes: Set(p.notes.clone()),
        paid_at: Set(p.paid_at.into()),
        created_by: Set(p.created_by),
        org_unit_id: Set(p.org_unit_id),
        created_at: Set(p.created_at.into()),
        updated_at: Set(Some(p.updated_at.into())),
    }
}

const FEE_OVERVIEW_CURRENCY: &str = "COALESCE(NULLIF((SELECT je.currency_code FROM journal_entries je WHERE je.org_id = sf.org_id AND je.source_type = 'student_fee_invoice' AND je.source_id = sf.id ORDER BY je.created_at, je.id LIMIT 1), ''), NULLIF(ft.currency_code, ''), '')";
const FEE_OVERVIEW_BRANCH: &str = "COALESCE(sec.org_unit_id, s.org_unit_id)";

#[async_trait]
impl StudentFeeRepository for FinanceRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainStudentFee>, DomainError> {
        let model = StudentFeeEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(|m| DomainStudentFee {
            id: m.id,
            org_id: m.org_id,
            period_id: m.period_id.unwrap_or_default(),
            student_id: m.student_id,
            enrollment_id: m.enrollment_id,
            fee_template_id: m.fee_template_id,
            original_amount: m.original_amount,
            discount_amount: m.discount_amount,
            subtotal_amount: m.subtotal_amount,
            tax_rate: m.tax_rate,
            tax_amount: m.tax_amount,
            net_amount: m.net_amount,
            paid_amount: m.paid_amount.unwrap_or(Decimal::ZERO),
            balance_due: m.balance_due.unwrap_or(m.net_amount),
            status: match m.status.as_str() {
                "partially_paid" => FeeStatus::PartiallyPaid,
                "paid" => FeeStatus::Paid,
                "overdue" => FeeStatus::Overdue,
                "cancelled" => FeeStatus::Cancelled,
                "refunded" => FeeStatus::Refunded,
                _ => FeeStatus::Pending,
            },
            due_date: m.due_date,
            discount_details: m.discount_details,
            installment_number: m.installment_number.map(|n| n as u32),
            billing_key: m.billing_key,
            notes: m.notes,
            created_by: m.created_by,
            created_at: m.created_at.into(),
            updated_at: m.updated_at.into(),
        }))
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DomainStudentFee>, DomainError> {
        let models = StudentFeeEntity::find()
            .filter(student_fee::Column::OrgId.eq(org_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_student_fee_model_to_domain)
            .collect())
    }

    async fn find_by_student(
        &self,
        student_id: Uuid,
    ) -> Result<Vec<DomainStudentFee>, DomainError> {
        let models = StudentFeeEntity::find()
            .filter(student_fee::Column::StudentId.eq(student_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_student_fee_model_to_domain)
            .collect())
    }

    async fn list(
        &self,
        org_id: Uuid,
        filter: orbis_domain::queries::filters::StudentFeeFilter,
    ) -> Result<orbis_domain::queries::filters::PaginatedList<DomainStudentFee>, DomainError> {
        let mut query =
            build_student_fee_list_query(org_id, &filter, self.db.get_database_backend());
        let pagination = filter.pagination.unwrap_or_default();
        let order = if pagination
            .sort_dir
            .as_deref()
            .is_some_and(|direction| direction.eq_ignore_ascii_case("desc"))
        {
            Order::Desc
        } else {
            Order::Asc
        };
        query = match pagination.sort_by.as_deref() {
            Some("due_date") => query.order_by(student_fee::Column::DueDate, order),
            Some("original_amount") => query.order_by(student_fee::Column::OriginalAmount, order),
            Some("net_amount") => query.order_by(student_fee::Column::NetAmount, order),
            Some("paid_amount") => query.order_by(student_fee::Column::PaidAmount, order),
            Some("balance_due") => query.order_by(student_fee::Column::BalanceDue, order),
            Some("status") => query.order_by(student_fee::Column::Status, order),
            Some("created_at") => query.order_by(student_fee::Column::CreatedAt, order),
            _ => query,
        };
        let page = pagination.page();
        let page_size = pagination.page_size();
        let paginator = query.paginate(&self.db, page_size);
        let total_count = paginator
            .num_items()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let rows = paginator
            .fetch_page(page - 1)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let items = rows
            .into_iter()
            .map(map_student_fee_model_to_domain)
            .collect();
        Ok(orbis_domain::queries::filters::PaginatedList::new(
            items,
            total_count,
            page,
            page_size,
        ))
    }

    async fn summarize_by_currency(
        &self,
        org_id: Uuid,
        filter: orbis_domain::queries::filters::StudentFeeFilter,
    ) -> Result<Vec<StudentFeeCurrencySummary>, DomainError> {
        self.summarize_by_currency_with_mode(org_id, filter, false)
            .await
    }

    async fn finance_overview(
        &self,
        org_id: Uuid,
        today: chrono::NaiveDate,
        filter: orbis_domain::queries::filters::StudentFeeFilter,
    ) -> Result<FinanceOverviewSummary, DomainError> {
        use rust_decimal::prelude::ToPrimitive;

        let backend = self.db.get_database_backend();
        let treasury = self.treasury_overview(org_id, &filter).await?;
        if filter.ledger_cost_center_id.is_some() {
            return Ok(FinanceOverviewSummary {
                treasury,
                ..Default::default()
            });
        }
        let fee_summaries = self
            .summarize_by_currency_with_mode(org_id, filter.clone(), true)
            .await?;

        let placeholder = |index: usize| match backend {
            sea_orm::DatabaseBackend::Postgres => format!("${index}"),
            _ => "?".to_string(),
        };

        // 1. Receipts grouped by currency from payments table
        let mut pay_values: Vec<sea_orm::Value> = vec![org_id.into()];
        let payment_currency = "COALESCE(NULLIF(p.currency_code, ''), je.currency_code)";
        let mut pay_conditions = vec![
            format!("p.org_id = {}", placeholder(1)),
            "(p.journal_entry_id IS NULL OR (je.id IS NOT NULL AND COALESCE(je.is_reversed, FALSE) = FALSE AND COALESCE(je.status, 'posted') IN ('posted', 'reconciled')))".into(),
        ];
        if let Some(from_date) = filter.from_date {
            let from_dt = from_date.and_hms_opt(0, 0, 0).map(|dt| {
                chrono::DateTime::<chrono::Utc>::from_naive_utc_and_offset(dt, chrono::Utc)
            });
            if let Some(dt) = from_dt {
                pay_values.push(dt.into());
                pay_conditions.push(format!("p.paid_at >= {}", placeholder(pay_values.len())));
            }
        }
        if let Some(to_date) = filter.to_date {
            let next_day = to_date.succ_opt().unwrap_or(to_date);
            if let Some(dt) = next_day.and_hms_opt(0, 0, 0).map(|ndt| {
                chrono::DateTime::<chrono::Utc>::from_naive_utc_and_offset(ndt, chrono::Utc)
            }) {
                pay_values.push(dt.into());
                pay_conditions.push(format!("p.paid_at < {}", placeholder(pay_values.len())));
            }
        }
        if let Some(org_unit_id) = filter.org_unit_id {
            pay_values.push(org_unit_id.into());
            let ph = placeholder(pay_values.len());
            pay_conditions.push(format!(
                "COALESCE(p.org_unit_id, (SELECT s.org_unit_id FROM students s WHERE s.id = p.student_id AND s.org_id = p.org_id)) = {ph}"
            ));
        }
        if let Some(currency_code) = filter
            .currency_code
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty())
        {
            pay_values.push(currency_code.to_string().into());
            pay_conditions.push(format!(
                "{payment_currency} = {}",
                placeholder(pay_values.len())
            ));
        }

        let pay_sql = format!(
            "SELECT {payment_currency} AS currency, CAST(COALESCE(SUM(p.amount), 0) AS TEXT) AS total \
             FROM payments p LEFT JOIN journal_entries je ON je.id = p.journal_entry_id AND je.org_id = p.org_id \
             WHERE {} \
             GROUP BY {payment_currency}",
            pay_conditions.join(" AND ")
        );
        let pay_rows = self
            .db
            .query_all(Statement::from_sql_and_values(backend, pay_sql, pay_values))
            .await
            .map_err(|error| {
                DomainError::Internal(format!("Finance overview payments query failed: {error}"))
            })?;

        let mut receipts_map = std::collections::HashMap::<String, Decimal>::new();
        for row in pay_rows {
            let currency: String = row.try_get("", "currency").unwrap_or_default();
            let total_str: String = row.try_get("", "total").unwrap_or_else(|_| "0".to_string());
            let total: Decimal = total_str.parse().unwrap_or(Decimal::ZERO);
            if !currency.is_empty() {
                receipts_map.insert(currency, total);
            }
        }

        let mut summaries_by_currency: Vec<FinanceCurrencyOverview> = fee_summaries
            .into_iter()
            .map(|summary| {
                let receipts_total = receipts_map
                    .remove(&summary.currency)
                    .unwrap_or(Decimal::ZERO);
                let collection_rate = if summary.due > Decimal::ZERO {
                    ((summary.paid / summary.due) * Decimal::from(100))
                        .round()
                        .to_u32()
                        .unwrap_or(0)
                } else {
                    0
                };
                FinanceCurrencyOverview {
                    currency: summary.currency,
                    due: summary.due,
                    paid: summary.paid,
                    balance: summary.balance,
                    receipts_total,
                    collection_rate,
                }
            })
            .collect();

        for (currency, receipts_total) in receipts_map {
            summaries_by_currency.push(FinanceCurrencyOverview {
                currency,
                due: Decimal::ZERO,
                paid: Decimal::ZERO,
                balance: Decimal::ZERO,
                receipts_total,
                collection_rate: 0,
            });
        }
        summaries_by_currency.sort_by(|a, b| a.currency.cmp(&b.currency));

        // 2. Branch receivables grouped in SQL
        let mut sf_values: Vec<sea_orm::Value> = vec![org_id.into()];
        let mut sf_conditions = vec![
            format!("sf.org_id = {}", placeholder(1)),
            "sf.status NOT IN ('paid', 'cancelled')".into(),
        ];
        if let Some(org_unit_id) = filter.org_unit_id {
            sf_values.push(org_unit_id.into());
            let ph = placeholder(sf_values.len());
            sf_conditions.push(format!("{FEE_OVERVIEW_BRANCH} = {ph}"));
        }
        if let Some(currency_code) = filter
            .currency_code
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty())
        {
            sf_values.push(currency_code.to_string().into());
            sf_conditions.push(format!(
                "{FEE_OVERVIEW_CURRENCY} = {}",
                placeholder(sf_values.len())
            ));
        }
        sf_values.push(today.into());
        sf_conditions.push(format!("sf.due_date < {}", placeholder(sf_values.len())));
        let sf_where = sf_conditions.join(" AND ");

        let branch_sql = format!(
            "SELECT ou.id AS branch_id, ou.name AS branch_name, ou.name_ar AS branch_name_ar, \
                    {FEE_OVERVIEW_CURRENCY} AS currency, \
                    CAST(COALESCE(SUM(COALESCE(sf.balance_due, sf.net_amount - COALESCE(sf.paid_amount, 0))), 0) AS TEXT) AS balance \
             FROM student_fees sf \
             LEFT JOIN fee_templates ft ON ft.id = sf.fee_template_id AND ft.org_id = sf.org_id \
             LEFT JOIN students s ON s.id = sf.student_id AND s.org_id = sf.org_id \
             LEFT JOIN enrollments enr ON enr.id = sf.enrollment_id AND enr.org_id = sf.org_id \
             LEFT JOIN sections sec ON sec.id = enr.section_id AND sec.org_id = sf.org_id \
             INNER JOIN org_units ou ON ou.id = {FEE_OVERVIEW_BRANCH} AND ou.org_id = sf.org_id \
             WHERE {sf_where} \
               AND COALESCE(sf.balance_due, sf.net_amount - COALESCE(sf.paid_amount, 0)) > 0 \
             GROUP BY ou.id, ou.name, ou.name_ar, {FEE_OVERVIEW_CURRENCY} \
             ORDER BY SUM(COALESCE(sf.balance_due, sf.net_amount - COALESCE(sf.paid_amount, 0))) DESC"
        );
        let branch_rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                backend,
                branch_sql,
                sf_values.clone(),
            ))
            .await
            .map_err(|error| {
                DomainError::Internal(format!("Finance overview branch query failed: {error}"))
            })?;

        let mut branch_receivables = Vec::with_capacity(branch_rows.len());
        for row in branch_rows {
            let id: Uuid = row
                .try_get("", "branch_id")
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            let name: String = row.try_get("", "branch_name").unwrap_or_default();
            let name_ar: Option<String> = row.try_get("", "branch_name_ar").ok().flatten();
            let currency: String = row.try_get("", "currency").unwrap_or_default();
            let bal_str: String = row
                .try_get("", "balance")
                .unwrap_or_else(|_| "0".to_string());
            let balance: Decimal = bal_str.parse().unwrap_or(Decimal::ZERO);
            if balance > Decimal::ZERO {
                branch_receivables.push(BranchReceivableOverview {
                    id,
                    name,
                    name_ar,
                    balance,
                    currency,
                });
            }
        }

        // 3. Top overdue debtors grouped in SQL
        let overdue_sql = format!(
            "WITH debtors AS (SELECT sf.student_id AS student_id, s.student_number AS student_number, \
                    COALESCE(NULLIF(TRIM(COALESCE(per.first_name, '') || ' ' || COALESCE(per.last_name, '')), ''), per.display_name, s.student_number, '') AS student_name, \
                    NULLIF(TRIM(COALESCE(per.first_name_ar, '') || ' ' || COALESCE(per.last_name_ar, '')), '') AS student_name_ar, \
                    CASE WHEN COUNT(DISTINCT sec.id) = 1 THEN MAX(sec.name) END AS class_name, \
                    CASE WHEN COUNT(DISTINCT sec.id) = 1 THEN MAX(sec.name_ar) END AS class_name_ar, \
                    {FEE_OVERVIEW_CURRENCY} AS currency, \
                    MIN(sf.due_date) AS earliest_due_date, \
                    CAST(COALESCE(SUM(COALESCE(sf.balance_due, sf.net_amount - COALESCE(sf.paid_amount, 0))), 0) AS TEXT) AS remaining \
             FROM student_fees sf \
             LEFT JOIN fee_templates ft ON ft.id = sf.fee_template_id AND ft.org_id = sf.org_id \
             INNER JOIN students s ON s.id = sf.student_id AND s.org_id = sf.org_id \
             LEFT JOIN persons per ON per.id = s.person_id \
             LEFT JOIN enrollments enr ON enr.id = sf.enrollment_id AND enr.org_id = sf.org_id \
             LEFT JOIN sections sec ON sec.id = enr.section_id AND sec.org_id = sf.org_id \
             WHERE {sf_where} \
               AND COALESCE(sf.balance_due, sf.net_amount - COALESCE(sf.paid_amount, 0)) > 0 \
             GROUP BY sf.student_id, s.student_number, per.first_name, per.last_name, per.display_name, per.first_name_ar, per.last_name_ar, {FEE_OVERVIEW_CURRENCY}), \
             ranked AS (SELECT debtors.*, ROW_NUMBER() OVER (PARTITION BY currency \
                 ORDER BY CAST(remaining AS NUMERIC) DESC, earliest_due_date, student_id) AS position FROM debtors) \
             SELECT * FROM ranked WHERE position <= 3 ORDER BY currency, position"
        );
        let overdue_rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                backend,
                overdue_sql,
                sf_values,
            ))
            .await
            .map_err(|error| {
                DomainError::Internal(format!("Finance overview overdue query failed: {error}"))
            })?;

        let mut overdue_debtors = Vec::with_capacity(overdue_rows.len());
        for row in overdue_rows {
            let student_id: Uuid = row
                .try_get("", "student_id")
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            let student_number: Option<String> = row.try_get("", "student_number").ok().flatten();
            let student_name: String = row.try_get("", "student_name").unwrap_or_default();
            let student_name_ar: Option<String> = row.try_get("", "student_name_ar").ok().flatten();
            let class_name: Option<String> = row.try_get("", "class_name").ok().flatten();
            let class_name_ar: Option<String> = row.try_get("", "class_name_ar").ok().flatten();
            let currency: String = row.try_get("", "currency").unwrap_or_default();
            let earliest_due: Option<chrono::NaiveDate> =
                row.try_get("", "earliest_due_date").ok().flatten();
            let due_date_str = earliest_due
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_default();
            let days_late = earliest_due
                .map(|d| (today - d).num_days().max(0))
                .unwrap_or(0);
            let rem_str: String = row
                .try_get("", "remaining")
                .unwrap_or_else(|_| "0".to_string());
            let remaining: Decimal = rem_str.parse().unwrap_or(Decimal::ZERO);
            if remaining > Decimal::ZERO && days_late > 0 {
                overdue_debtors.push(OverdueDebtorOverview {
                    student_id,
                    student_number,
                    student_name,
                    student_name_ar,
                    class_name,
                    class_name_ar,
                    remaining,
                    days_late,
                    due_date: due_date_str,
                    currency,
                });
            }
        }

        Ok(FinanceOverviewSummary {
            treasury,
            summaries_by_currency,
            branch_receivables,
            overdue_debtors,
        })
    }

    async fn delete_fee_posting(
        &self,
        ctx: &RequestContext,
        fee: &DomainStudentFee,
    ) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let deleted = StudentFeeEntity::delete_many()
            .filter(student_fee::Column::Id.eq(fee.id))
            .filter(student_fee::Column::OrgId.eq(fee.org_id))
            .filter(student_fee::Column::InstallmentNumber.is_null())
            .filter(
                Condition::any()
                    .add(student_fee::Column::PaidAmount.eq(Decimal::ZERO))
                    .add(student_fee::Column::PaidAmount.is_null()),
            )
            .exec(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if deleted.rows_affected != 1 {
            return Err(DomainError::ConcurrencyConflict(
                "Fee has changed or is part of an installment schedule".into(),
            ));
        }
        if PaymentEntity::find()
            .filter(payment::Column::OrgId.eq(fee.org_id))
            .filter(payment::Column::FeeId.eq(fee.id))
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .is_some()
        {
            return Err(DomainError::Validation(
                "A fee with payment history cannot be deleted".into(),
            ));
        }
        let invoices = JournalEntryEntity::find()
            .filter(journal_entry::Column::OrgId.eq(fee.org_id))
            .filter(journal_entry::Column::SourceType.eq("student_fee_invoice"))
            .filter(journal_entry::Column::SourceId.eq(fee.id))
            .all(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        for invoice in invoices {
            delete_unreconciled_journal(&txn, invoice.id, fee.org_id).await?;
        }
        let event = DomainEvent::StudentFeeDeleted {
            fee_id: fee.id,
            org_id: fee.org_id,
            timestamp: chrono::Utc::now(),
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            fee.org_id,
            "student_fee",
            Some(fee.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn save_fee_installments(
        &self,
        ctx: &RequestContext,
        original: &DomainStudentFee,
        installments: &[DomainStudentFee],
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != original.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let Some((first, rest)) = installments.split_first() else {
            return Err(DomainError::Validation("Missing installments".into()));
        };
        let distinct_ids: HashSet<Uuid> = installments.iter().map(|fee| fee.id).collect();
        if rest.is_empty()
            || first.id != original.id
            || distinct_ids.len() != installments.len()
            || installments.iter().any(|fee| {
                fee.org_id != original.org_id
                    || fee.student_id != original.student_id
                    || fee.period_id != original.period_id
                    || fee.enrollment_id != original.enrollment_id
                    || fee.fee_template_id != original.fee_template_id
                    || fee.original_amount != fee.net_amount + fee.discount_amount
                    || fee.paid_amount != Decimal::ZERO
                    || fee.balance_due != fee.net_amount
            })
            || installments
                .windows(2)
                .any(|fees| fees[0].due_date >= fees[1].due_date)
            || installments
                .iter()
                .enumerate()
                .any(|(index, fee)| fee.installment_number != Some(index as u32 + 1))
            || installments
                .iter()
                .map(|fee| fee.net_amount)
                .sum::<Decimal>()
                != original.net_amount
            || installments
                .iter()
                .map(|fee| fee.discount_amount)
                .sum::<Decimal>()
                != original.discount_amount
        {
            return Err(DomainError::Validation(
                "Invalid installment schedule".into(),
            ));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let reserved = StudentFeeEntity::update_many()
            .col_expr(
                student_fee::Column::InstallmentNumber,
                Expr::value(first.installment_number.map(|number| number as i32)),
            )
            .filter(student_fee::Column::Id.eq(original.id))
            .filter(student_fee::Column::OrgId.eq(original.org_id))
            .filter(student_fee::Column::NetAmount.eq(original.net_amount))
            .filter(student_fee::Column::Status.eq(original.status.to_string()))
            .filter(student_fee::Column::InstallmentNumber.is_null())
            .filter(
                Condition::any()
                    .add(student_fee::Column::PaidAmount.eq(Decimal::ZERO))
                    .add(student_fee::Column::PaidAmount.is_null()),
            )
            .exec(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if reserved.rows_affected != 1 {
            return Err(DomainError::ConcurrencyConflict(
                "Fee has changed or is already split".into(),
            ));
        }
        fee_model(first)
            .update(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        StudentFeeEntity::insert_many(rest.iter().map(fee_model))
            .exec(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::StudentFeeInstallmentsScheduled {
                fee_id: original.id,
                org_id: original.org_id,
                installment_ids: installments.iter().map(|fee| fee.id).collect(),
                timestamp: first.updated_at,
            },
            original.org_id,
            "student_fee",
            Some(original.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn save_fee_refund(
        &self,
        ctx: &RequestContext,
        previous: &DomainStudentFee,
        updated: &DomainStudentFee,
        entry: &DomainJournalEntry,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != previous.org_id
            || previous.org_id != updated.org_id
            || previous.org_id != entry.org_id
            || previous.id != updated.id
        {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let refund_amount = previous.paid_amount - updated.paid_amount;
        if refund_amount <= Decimal::ZERO || refund_amount != entry.amount {
            return Err(DomainError::Validation(
                "Refund amount does not match the journal".into(),
            ));
        }
        entry.validate_balance().map_err(DomainError::Validation)?;
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let payment_id = entry
            .source_id
            .ok_or_else(|| DomainError::Validation("Refund has no original payment".into()))?;
        let payment = PaymentEntity::find_by_id(payment_id)
            .filter(payment::Column::OrgId.eq(entry.org_id))
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .ok_or_else(|| DomainError::Conflict("Original payment no longer exists".into()))?;
        let journal_id = payment
            .journal_entry_id
            .ok_or_else(|| DomainError::Conflict("Original payment journal is missing".into()))?;
        let updated_original = JournalEntryEntity::update_many()
            .col_expr(
                journal_entry::Column::Version,
                Expr::col(journal_entry::Column::Version).add(1),
            )
            .filter(journal_entry::Column::Id.eq(journal_id))
            .filter(journal_entry::Column::OrgId.eq(entry.org_id))
            .filter(
                Condition::any()
                    .add(journal_entry::Column::IsReversed.eq(false))
                    .add(journal_entry::Column::IsReversed.is_null()),
            )
            .exec(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if updated_original.rows_affected != 1 {
            return Err(DomainError::Conflict(
                "Original payment journal is missing or reversed".into(),
            ));
        }
        update_fee_balance(&txn, previous, updated).await?;
        journal_header(entry)
            .insert(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        insert_journal_lines(&txn, entry).await?;
        apply_account_balance_deltas(&txn, entry).await?;
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::StudentFeeRefunded {
                fee_id: updated.id,
                org_id: updated.org_id,
                amount: refund_amount,
                timestamp: updated.updated_at,
            },
            updated.org_id,
            "student_fee",
            Some(updated.id),
            None,
        )
        .await?;
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::JournalEntryPosted {
                entry_id: entry.id,
                amount: entry.amount,
                timestamp: entry.updated_at,
            },
            entry.org_id,
            "journal_entry",
            Some(entry.id),
            entry.org_unit_id,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn save_fee_invoice(
        &self,
        ctx: &RequestContext,
        fee: &DomainStudentFee,
        entry: &DomainJournalEntry,
    ) -> Result<DomainStudentFee, DomainError> {
        entry.validate_balance().map_err(DomainError::Validation)?;
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if let Some(enrollment_id) = fee.enrollment_id {
            use crate::models::enrollment;
            // A withdrawal or hold must serialize against invoice creation.
            let reserved = enrollment::Entity::update_many()
                .col_expr(enrollment::Column::Status, Expr::value("active"))
                .filter(enrollment::Column::Id.eq(enrollment_id))
                .filter(enrollment::Column::OrgId.eq(fee.org_id))
                .filter(enrollment::Column::StudentId.eq(fee.student_id))
                .filter(enrollment::Column::PeriodId.eq(fee.period_id))
                .filter(enrollment::Column::Status.eq("active"))
                .exec(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            if reserved.rows_affected != 1 {
                return Err(DomainError::Conflict(
                    "Enrollment is no longer active for this invoice".into(),
                ));
            }
        }
        let inserted_rows = if fee.billing_key.is_some() {
            StudentFeeEntity::insert(fee_model(fee))
                .on_conflict(
                    OnConflict::columns([
                        student_fee::Column::OrgId,
                        student_fee::Column::BillingKey,
                    ])
                    .target_and_where(Expr::col(student_fee::Column::BillingKey).is_not_null())
                    .do_nothing()
                    .to_owned(),
                )
                .exec_without_returning(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?
        } else {
            fee_model(fee)
                .insert(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            1
        };
        if inserted_rows == 0 {
            let billing_key = fee.billing_key.as_deref().ok_or_else(|| {
                DomainError::Internal("Fee idempotency conflict has no billing key".into())
            })?;
            let existing = StudentFeeEntity::find()
                .filter(student_fee::Column::OrgId.eq(fee.org_id))
                .filter(student_fee::Column::BillingKey.eq(billing_key))
                .one(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?
                .ok_or_else(|| {
                    DomainError::Internal("Fee billing key conflicted but row was not found".into())
                })?;
            txn.commit()
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            return Ok(map_student_fee_model_to_domain(existing));
        }
        journal_header(entry)
            .insert(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        insert_journal_lines(&txn, entry).await?;
        apply_account_balance_deltas(&txn, entry).await?;
        let journal_event = DomainEvent::JournalEntryPosted {
            entry_id: entry.id,
            amount: entry.amount,
            timestamp: entry.created_at,
        };
        let fee_event = DomainEvent::StudentFeeGenerated {
            fee_id: fee.id,
            student_id: fee.student_id,
            enrollment_id: fee.enrollment_id,
            net_amount: fee.net_amount,
            timestamp: fee.created_at,
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &journal_event,
            fee.org_id,
            "journal_entry",
            Some(entry.id),
            entry.org_unit_id,
        )
        .await?;
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &fee_event,
            fee.org_id,
            "student_fee",
            Some(fee.id),
            None,
        )
        .await?;
        super::domain_event_persistence::enqueue_dispatch(
            &txn,
            ctx,
            fee.org_id,
            &[fee_event],
            Uuid::new_v4(),
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(fee.clone())
    }

    async fn save_fee_cancellation(
        &self,
        ctx: &RequestContext,
        previous: &DomainStudentFee,
        updated: &DomainStudentFee,
        reversal_entry: &DomainJournalEntry,
        original_journal_id: Option<Uuid>,
        reason: &str,
    ) -> Result<(), DomainError> {
        reversal_entry
            .validate_balance()
            .map_err(DomainError::Validation)?;
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        update_fee_balance(&txn, previous, updated).await?;
        if let Some(orig_id) = original_journal_id {
            let update = JournalEntryEntity::update_many()
                .col_expr(journal_entry::Column::IsReversed, Expr::value(true))
                .col_expr(
                    journal_entry::Column::ReversedBy,
                    Expr::value(Some(reversal_entry.id)),
                )
                .col_expr(
                    journal_entry::Column::ReversalReason,
                    Expr::value(reason.to_owned()),
                )
                .col_expr(
                    journal_entry::Column::UpdatedAt,
                    Expr::value(reversal_entry.updated_at),
                )
                .col_expr(
                    journal_entry::Column::Version,
                    Expr::col(journal_entry::Column::Version).add(1),
                )
                .filter(journal_entry::Column::Id.eq(orig_id))
                .filter(journal_entry::Column::OrgId.eq(reversal_entry.org_id))
                .filter(
                    Condition::any()
                        .add(journal_entry::Column::IsReversed.eq(false))
                        .add(journal_entry::Column::IsReversed.is_null()),
                )
                .exec(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            if update.rows_affected != 1 {
                return Err(DomainError::ConcurrencyConflict(
                    "Original fee invoice journal was already reversed".into(),
                ));
            }
        }
        journal_header(reversal_entry)
            .insert(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        insert_journal_lines(&txn, reversal_entry).await?;
        let fee_event = DomainEvent::StudentFeeCancelled {
            fee_id: previous.id,
            org_id: previous.org_id,
            reason: reason.to_owned(),
            timestamp: updated.updated_at,
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &fee_event,
            previous.org_id,
            "student_fee",
            Some(previous.id),
            None,
        )
        .await?;
        if let Some(original_id) = original_journal_id {
            let reversal_event = DomainEvent::JournalEntryReversed {
                entry_id: original_id,
                reversal_id: reversal_entry.id,
                timestamp: reversal_entry.created_at,
            };
            super::domain_event_persistence::insert_event(
                &txn,
                ctx,
                &reversal_event,
                previous.org_id,
                "journal_entry",
                Some(original_id),
                reversal_entry.org_unit_id,
            )
            .await?;
        }
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }
}

async fn delete_unreconciled_journal(
    db: &impl ConnectionTrait,
    journal_id: Uuid,
    org_id: Uuid,
) -> Result<(), DomainError> {
    JournalEntryLineEntity::delete_many()
        .filter(journal_entry_line::Column::JournalEntryId.eq(journal_id))
        .exec(db)
        .await
        .map_err(|error| DomainError::Internal(error.to_string()))?;
    let deleted = JournalEntryEntity::delete_many()
        .filter(journal_entry::Column::Id.eq(journal_id))
        .filter(journal_entry::Column::OrgId.eq(org_id))
        .filter(
            Condition::any()
                .add(journal_entry::Column::IsReversed.eq(false))
                .add(journal_entry::Column::IsReversed.is_null()),
        )
        .filter(
            Condition::any()
                .add(journal_entry::Column::Status.ne("reconciled"))
                .add(journal_entry::Column::Status.is_null()),
        )
        .exec(db)
        .await
        .map_err(|error| DomainError::Internal(error.to_string()))?;
    if deleted.rows_affected != 1 {
        return Err(DomainError::ConcurrencyConflict(
            "Journal is missing, reversed or reconciled".into(),
        ));
    }
    Ok(())
}

async fn update_fee_balance(
    db: &impl ConnectionTrait,
    previous: &DomainStudentFee,
    updated: &DomainStudentFee,
) -> Result<(), DomainError> {
    let paid_amount_filter = if previous.paid_amount == Decimal::ZERO {
        Condition::any()
            .add(student_fee::Column::PaidAmount.eq(Some(Decimal::ZERO)))
            .add(student_fee::Column::PaidAmount.is_null())
    } else {
        Condition::all().add(student_fee::Column::PaidAmount.eq(Some(previous.paid_amount)))
    };
    let balance_due_filter = if previous.balance_due == previous.net_amount {
        Condition::any()
            .add(student_fee::Column::BalanceDue.eq(Some(previous.balance_due)))
            .add(student_fee::Column::BalanceDue.is_null())
    } else {
        Condition::all().add(student_fee::Column::BalanceDue.eq(Some(previous.balance_due)))
    };
    let update = StudentFeeEntity::update_many()
        .col_expr(
            student_fee::Column::PaidAmount,
            Expr::value(Some(updated.paid_amount)),
        )
        .col_expr(
            student_fee::Column::BalanceDue,
            Expr::value(Some(updated.balance_due)),
        )
        .col_expr(
            student_fee::Column::Status,
            Expr::value(updated.status.to_string()),
        )
        .col_expr(
            student_fee::Column::Notes,
            Expr::value(updated.notes.clone()),
        )
        .col_expr(
            student_fee::Column::UpdatedAt,
            Expr::value(Some(updated.updated_at)),
        )
        .filter(student_fee::Column::Id.eq(previous.id))
        .filter(student_fee::Column::OrgId.eq(previous.org_id))
        .filter(paid_amount_filter)
        .filter(balance_due_filter)
        .exec(db)
        .await
        .map_err(|error| DomainError::Internal(error.to_string()))?;

    if update.rows_affected != 1 {
        return Err(DomainError::ConcurrencyConflict(
            "Student fee changed while the payment was being processed".into(),
        ));
    }
    Ok(())
}

#[async_trait]
impl PaymentRepository for FinanceRepoImpl {
    async fn gateway_payment_status(
        &self,
        org_id: Uuid,
        actor_id: Uuid,
        id: Uuid,
    ) -> Result<Option<String>, DomainError> {
        use crate::models::jobs;
        jobs::Entity::find_by_id(id)
            .filter(jobs::Column::OrgId.eq(org_id))
            .filter(jobs::Column::RequestedBy.eq(actor_id))
            .filter(jobs::Column::JobType.eq(jobs::GATEWAY_PAYMENT_JOB_TYPE))
            .one(&self.db)
            .await
            .map(|job| job.map(|job| job.status))
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn reserve_gateway_payment(
        &self,
        plan: &GatewayPaymentPlan,
    ) -> Result<GatewayPaymentPlan, DomainError> {
        use super::job_persistence::NewJob;
        use crate::models::jobs;
        let payment = &plan.payment;
        let now = Utc::now();
        let job = NewJob {
            id: payment.id,
            org_id: payment.org_id,
            job_type: jobs::GATEWAY_PAYMENT_JOB_TYPE.into(),
            status: "pending".into(),
            payload: serde_json::to_value(plan)
                .map_err(|error| DomainError::Internal(error.to_string()))?,
            result: serde_json::json!({}),
            progress: 0,
            attempts: 0,
            max_attempts: 24,
            requested_by: payment.created_by,
            idempotency_key: Some(payment.id.to_string()),
            scheduled_at: Some(now + chrono::Duration::seconds(20)),
            started_at: None,
            heartbeat_at: None,
            completed_at: None,
            error_message: None,
            created_at: now,
            updated_at: now,
        };
        jobs::Entity::insert(job.into_active_model())
            .on_conflict(OnConflict::column(jobs::Column::Id).do_nothing().to_owned())
            .do_nothing()
            .exec(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if PaymentEntity::find_by_id(payment.id)
            .one(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .is_some()
        {
            return Err(DomainError::Conflict(
                "Payment attempt was already posted".into(),
            ));
        }
        let stored = jobs::Entity::find_by_id(payment.id)
            .one(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .filter(|job| {
                job.org_id == payment.org_id && job.job_type == jobs::GATEWAY_PAYMENT_JOB_TYPE
            })
            .ok_or_else(|| DomainError::Conflict("Payment attempt key is unavailable".into()))?;
        if stored.status == "completed" {
            return Err(DomainError::Conflict(
                "Payment attempt was already posted".into(),
            ));
        }
        let reserved: GatewayPaymentPlan = serde_json::from_value(stored.payload)
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if reserved.request_fingerprint != plan.request_fingerprint {
            return Err(DomainError::Conflict(
                "Payment attempt key is already bound to another receipt".into(),
            ));
        }
        if stored.status == "failed" {
            jobs::Entity::update_many()
                .col_expr(jobs::Column::Status, Expr::value("pending"))
                .col_expr(
                    jobs::Column::MaxAttempts,
                    Expr::col(jobs::Column::Attempts).add(24),
                )
                .col_expr(jobs::Column::ScheduledAt, Expr::value(now))
                .col_expr(jobs::Column::UpdatedAt, Expr::value(now))
                .filter(jobs::Column::Id.eq(payment.id))
                .filter(jobs::Column::OrgId.eq(payment.org_id))
                .filter(jobs::Column::JobType.eq(jobs::GATEWAY_PAYMENT_JOB_TYPE))
                .filter(jobs::Column::Status.eq("failed"))
                .exec(&self.db)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
        }
        Ok(reserved)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainPayment>, DomainError> {
        let model = PaymentEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_payment_model_to_domain))
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DomainPayment>, DomainError> {
        let models = PaymentEntity::find()
            .filter(payment::Column::OrgId.eq(org_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_payment_model_to_domain)
            .collect())
    }

    async fn find_by_student(&self, student_id: Uuid) -> Result<Vec<DomainPayment>, DomainError> {
        let models = PaymentEntity::find()
            .filter(payment::Column::StudentId.eq(student_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_payment_model_to_domain)
            .collect())
    }

    async fn list(
        &self,
        org_id: Uuid,
        filter: orbis_domain::queries::filters::PaymentFilter,
    ) -> Result<orbis_domain::queries::filters::PaginatedList<DomainPayment>, DomainError> {
        let mut query = build_payment_list_query(org_id, &filter, self.db.get_database_backend());
        let pagination = filter.pagination.unwrap_or_default();
        let order = if pagination
            .sort_dir
            .as_deref()
            .is_some_and(|direction| direction.eq_ignore_ascii_case("desc"))
        {
            Order::Desc
        } else {
            Order::Asc
        };
        query = match pagination.sort_by.as_deref() {
            Some("paid_at") => query.order_by(payment::Column::PaidAt, order),
            Some("amount") => query.order_by(payment::Column::Amount, order),
            Some("method") => query.order_by(payment::Column::Method, order),
            Some("receipt_number") => query.order_by(payment::Column::ReceiptNumber, order),
            Some("currency_code") => query.order_by(payment::Column::CurrencyCode, order),
            Some("created_at") => query.order_by(payment::Column::CreatedAt, order),
            _ => query.order_by_desc(payment::Column::PaidAt),
        }
        .order_by_desc(payment::Column::CreatedAt)
        .order_by_asc(payment::Column::Id);
        let page = pagination.page();
        let page_size = pagination.page_size();
        let paginator = query.paginate(&self.db, page_size);
        let total_count = paginator
            .num_items()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let rows = paginator
            .fetch_page(page - 1)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let items = rows.into_iter().map(map_payment_model_to_domain).collect();
        Ok(orbis_domain::queries::filters::PaginatedList::new(
            items,
            total_count,
            page,
            page_size,
        ))
    }

    async fn update_payment_reference(
        &self,
        ctx: &RequestContext,
        payment: &DomainPayment,
        reference: Option<String>,
        reason: &str,
    ) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let journal_id = payment
            .journal_entry_id
            .ok_or_else(|| DomainError::Conflict("Receipt journal is missing".into()))?;
        let reserved = JournalEntryEntity::update_many()
            .col_expr(
                journal_entry::Column::Version,
                Expr::col(journal_entry::Column::Version).add(1),
            )
            .filter(journal_entry::Column::Id.eq(journal_id))
            .filter(journal_entry::Column::OrgId.eq(ctx.tenant_id))
            .filter(journal_entry::Column::Status.eq("posted"))
            .filter(
                Condition::any()
                    .add(journal_entry::Column::IsReversed.eq(false))
                    .add(journal_entry::Column::IsReversed.is_null()),
            )
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if reserved.rows_affected != 1 {
            return Err(DomainError::Conflict("Receipt status has changed".into()));
        }
        let now = Utc::now();
        let changed = PaymentEntity::update_many()
            .col_expr(payment::Column::Reference, Expr::value(reference.clone()))
            .col_expr(payment::Column::UpdatedAt, Expr::value(now))
            .filter(payment::Column::Id.eq(payment.id))
            .filter(payment::Column::OrgId.eq(ctx.tenant_id))
            .filter(payment::Column::UpdatedAt.eq(payment.updated_at))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if changed.rows_affected != 1 {
            return Err(DomainError::ConcurrencyConflict(
                "Payment reference was changed by another user".into(),
            ));
        }
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::PaymentReferenceUpdated {
                payment_id: payment.id,
                previous_reference: payment.reference.clone(),
                reference,
                reason: reason.to_owned(),
                timestamp: now,
            },
            ctx.tenant_id,
            "payment",
            Some(payment.id),
            payment.org_unit_id,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))
    }

    async fn delete_payment_posting(
        &self,
        ctx: &RequestContext,
        payment: &DomainPayment,
        fee_updates: &[(DomainStudentFee, DomainStudentFee)],
    ) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let deleted = PaymentEntity::delete_many()
            .filter(payment::Column::Id.eq(payment.id))
            .filter(payment::Column::OrgId.eq(payment.org_id))
            .exec(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if deleted.rows_affected != 1 {
            return Err(DomainError::ConcurrencyConflict(
                "Payment was already removed".into(),
            ));
        }
        for (previous, updated) in fee_updates {
            update_fee_balance(&txn, previous, updated).await?;
        }
        if JournalEntryEntity::find()
            .filter(journal_entry::Column::OrgId.eq(payment.org_id))
            .filter(journal_entry::Column::SourceId.eq(payment.id))
            .filter(journal_entry::Column::SourceType.eq("student_fee_refund"))
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .is_some()
        {
            return Err(DomainError::Validation(
                "A payment with refunds cannot be deleted".into(),
            ));
        }
        if let Some(journal_id) = payment.journal_entry_id {
            delete_unreconciled_journal(&txn, journal_id, payment.org_id).await?;
        }
        let event = DomainEvent::PaymentDeleted {
            payment_id: payment.id,
            org_id: payment.org_id,
            timestamp: chrono::Utc::now(),
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            payment.org_id,
            "payment",
            Some(payment.id),
            payment.org_unit_id,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn save_payment_posting(
        &self,
        ctx: &RequestContext,
        payment_record: &DomainPayment,
        entry: &DomainJournalEntry,
        fee_updates: &[(DomainStudentFee, DomainStudentFee)],
    ) -> Result<(), DomainError> {
        entry.validate_balance().map_err(DomainError::Validation)?;
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;

        let result = async {
            use crate::models::jobs;
            if let Some(job) = jobs::Entity::find_by_id(payment_record.id)
                .filter(jobs::Column::JobType.eq(jobs::GATEWAY_PAYMENT_JOB_TYPE))
                .one(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?
            {
                let reserved: GatewayPaymentPlan =
                    serde_json::from_value(job.payload).map_err(|_| {
                        DomainError::Conflict("Payment attempt was already posted".into())
                    })?;
                if job.org_id != payment_record.org_id
                    || reserved.payment.method != payment_record.method
                    || reserved.journal.id != entry.id
                {
                    return Err(DomainError::Conflict(
                        "Payment does not match its gateway reservation".into(),
                    ));
                }
            }

            for (previous, updated) in fee_updates {
                update_fee_balance(&txn, previous, updated).await?;
            }

            journal_header(entry)
                .insert(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;

            insert_journal_lines(&txn, entry).await?;
            apply_account_balance_deltas(&txn, entry).await?;

            payment_model(payment_record)
                .insert(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;

            let journal_event = DomainEvent::JournalEntryPosted {
                entry_id: entry.id,
                amount: entry.amount,
                timestamp: entry.created_at,
            };
            let payment_event = DomainEvent::PaymentReceived {
                payment_id: payment_record.id,
                fee_id: payment_record.fee_id,
                amount: payment_record.amount,
                timestamp: payment_record.created_at,
            };
            super::domain_event_persistence::insert_event(
                &txn,
                ctx,
                &journal_event,
                payment_record.org_id,
                "journal_entry",
                Some(entry.id),
                entry.org_unit_id,
            )
            .await?;
            super::domain_event_persistence::insert_event(
                &txn,
                ctx,
                &payment_event,
                payment_record.org_id,
                "payment",
                Some(payment_record.id),
                payment_record.org_unit_id,
            )
            .await?;
            super::domain_event_persistence::enqueue_dispatch(
                &txn,
                ctx,
                payment_record.org_id,
                &[payment_event],
                Uuid::new_v4(),
            )
            .await?;

            if matches!(
                payment_record.method,
                PaymentMethod::CreditCard | PaymentMethod::Mada | PaymentMethod::ApplePay
            ) {
                use crate::models::jobs;
                jobs::Entity::update_many()
                    .col_expr(jobs::Column::Status, Expr::value("completed"))
                    .col_expr(jobs::Column::Progress, Expr::value(100))
                    .col_expr(jobs::Column::Payload, Expr::value(serde_json::json!({})))
                    .col_expr(jobs::Column::CompletedAt, Expr::value(Utc::now()))
                    .col_expr(jobs::Column::UpdatedAt, Expr::value(Utc::now()))
                    .filter(jobs::Column::Id.eq(payment_record.id))
                    .filter(jobs::Column::OrgId.eq(payment_record.org_id))
                    .filter(jobs::Column::JobType.eq(jobs::GATEWAY_PAYMENT_JOB_TYPE))
                    .exec(&txn)
                    .await
                    .map_err(|error| DomainError::Internal(error.to_string()))?;
            }

            Ok::<(), DomainError>(())
        }
        .await;

        match result {
            Ok(()) => txn
                .commit()
                .await
                .map_err(|error| DomainError::Internal(error.to_string())),
            Err(error) => {
                if let Err(rollback_error) = txn.rollback().await {
                    return Err(DomainError::Internal(format!(
                        "{error}; transaction rollback failed: {rollback_error}"
                    )));
                }
                Err(error)
            }
        }
    }
}

#[async_trait]
impl CurrencyRepository for FinanceRepoImpl {
    async fn find_by_code(
        &self,
        _org_id: Uuid,
        code: &str,
    ) -> Result<Option<DomainCurrency>, DomainError> {
        let base_currency_row = self
            .db
            .query_one(sea_orm::Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT base_currency_code FROM organizations WHERE id = $1 LIMIT 1",
                vec![_org_id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let base_code = base_currency_row
            .and_then(|row| row.try_get("", "base_currency_code").ok())
            .unwrap_or_else(|| "YER".to_string());

        let model = CurrencyEntity::find_by_id(code.to_string())
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(|m| DomainCurrency {
            code: m.id.clone(),
            org_id: _org_id,
            name: m.name,
            name_ar: m.name_ar,
            symbol: m.symbol,
            symbol_position: m.symbol_position,
            decimal_places: m.decimal_places as u32,
            is_base: m.id.eq_ignore_ascii_case(&base_code),
            is_active: m.is_active,
            updated_at: m.created_at,
        }))
    }

    async fn find_by_org(&self, _org_id: Uuid) -> Result<Vec<DomainCurrency>, DomainError> {
        let base_currency_row = self
            .db
            .query_one(sea_orm::Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT base_currency_code FROM organizations WHERE id = $1 LIMIT 1",
                vec![_org_id.into()],
            ))
            .await
            .ok()
            .flatten();

        let base_code: String = base_currency_row
            .and_then(|r| r.try_get("", "base_currency_code").ok())
            .unwrap_or_else(|| "YER".into());

        let models = CurrencyEntity::find()
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(|m| {
                let is_base = m.id.to_uppercase() == base_code.to_uppercase();
                DomainCurrency {
                    code: m.id.clone(),
                    org_id: _org_id,
                    name: m.name,
                    name_ar: m.name_ar,
                    symbol: m.symbol,
                    symbol_position: m.symbol_position,
                    decimal_places: m.decimal_places as u32,
                    is_base,
                    is_active: is_base || m.is_active,
                    updated_at: m.created_at,
                }
            })
            .collect())
    }

    async fn save(&self, c: &DomainCurrency) -> Result<(), DomainError> {
        upsert_currency(&self.db, c).await
    }

    async fn save_base_currency(
        &self,
        ctx: &RequestContext,
        c: &DomainCurrency,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != c.org_id || !c.is_base {
            return Err(DomainError::NotFound("Organization not found".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let organization = OrganizationEntity::find_by_id(ctx.tenant_id)
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Organization not found".into()))?;
        if organization
            .base_currency_code
            .as_deref()
            .is_none_or(|base| !base.eq_ignore_ascii_case(&c.code))
            && txn
                .query_one(Statement::from_sql_and_values(
                    txn.get_database_backend(),
                    "SELECT 1 FROM journal_entries WHERE org_id = $1 LIMIT 1",
                    [ctx.tenant_id.into()],
                ))
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?
                .is_some()
        {
            return Err(DomainError::BusinessRule(
                "Base currency cannot change after journal entries exist".into(),
            ));
        }
        let mut settings: OrganizationSettings = organization
            .settings
            .clone()
            .map(serde_json::from_value)
            .transpose()
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .unwrap_or_default();
        settings.finance.currency = c.code.clone();
        let settings_json = serde_json::to_value(settings)
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        upsert_currency(&txn, c).await?;
        OrganizationEntity::update(organization::ActiveModel {
            id: Set(ctx.tenant_id),
            base_currency_code: Set(Some(c.code.clone())),
            settings: Set(Some(settings_json)),
            updated_at: Set(c.updated_at),
            ..Default::default()
        })
        .exec(&txn)
        .await
        .map_err(|error| DomainError::Internal(error.to_string()))?;
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::OrganizationUpdated {
                org_id: ctx.tenant_id,
                timestamp: c.updated_at,
            },
            ctx.tenant_id,
            "organization",
            Some(ctx.tenant_id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn save_currency_with_rate(
        &self,
        ctx: &RequestContext,
        currency: &DomainCurrency,
        rate: &DomainExchangeRate,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != currency.org_id
            || ctx.tenant_id != rate.org_id
            || currency.is_base
            || rate.to_currency != currency.code
            || rate.from_currency == rate.to_currency
            || rate.rate <= Decimal::ZERO
        {
            return Err(DomainError::Validation(
                "Invalid exchange rate scope".into(),
            ));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let organization = OrganizationEntity::find_by_id(ctx.tenant_id)
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Organization not found".into()))?;
        if organization.base_currency_code.as_deref() != Some(rate.from_currency.as_str()) {
            return Err(DomainError::ConcurrencyConflict(
                "Base currency changed; refresh and retry".into(),
            ));
        }
        if ExchangeRateEntity::find_by_id(rate.id)
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .is_some()
        {
            return Err(DomainError::Conflict(
                "Exchange rate ID already exists".into(),
            ));
        }
        upsert_currency(&txn, currency).await?;
        let active = exchange_rate::ActiveModel {
            id: Set(rate.id),
            org_id: Set(rate.org_id),
            base_currency_id: Set(rate.from_currency.clone()),
            target_currency_id: Set(rate.to_currency.clone()),
            rate: Set(rate.rate),
            effective_date: Set(rate.effective_date),
            created_at: Set(rate.created_at),
        };
        active
            .insert(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::ExchangeRateConfigured {
                rate_id: rate.id,
                org_id: ctx.tenant_id,
                from_currency: rate.from_currency.clone(),
                to_currency: rate.to_currency.clone(),
                rate: rate.rate,
                timestamp: rate.effective_date,
            },
            ctx.tenant_id,
            "exchange_rate",
            Some(rate.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn get_rate(
        &self,
        from_id: Uuid,
        _to_id: Uuid,
    ) -> Result<Option<DomainExchangeRate>, DomainError> {
        let model = ExchangeRateEntity::find_by_id(from_id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(|m| DomainExchangeRate {
            id: m.id,
            org_id: m.org_id,
            from_currency: m.base_currency_id,
            to_currency: m.target_currency_id,
            rate: m.rate,
            effective_date: m.effective_date,
            created_at: m.created_at,
        }))
    }

    async fn get_exchange_rate(
        &self,
        org_id: Uuid,
        from: &str,
        to: &str,
    ) -> Result<Option<DomainExchangeRate>, DomainError> {
        let model = ExchangeRateEntity::find()
            .filter(exchange_rate::Column::OrgId.eq(org_id))
            .filter(exchange_rate::Column::BaseCurrencyId.eq(from))
            .filter(exchange_rate::Column::TargetCurrencyId.eq(to))
            .filter(exchange_rate::Column::EffectiveDate.lte(chrono::Utc::now()))
            .order_by_desc(exchange_rate::Column::EffectiveDate)
            .order_by_desc(exchange_rate::Column::CreatedAt)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(|m| DomainExchangeRate {
            id: m.id,
            org_id: m.org_id,
            from_currency: m.base_currency_id,
            to_currency: m.target_currency_id,
            rate: m.rate,
            effective_date: m.effective_date,
            created_at: m.created_at,
        }))
    }

    async fn get_exchange_rate_on(
        &self,
        org_id: Uuid,
        from: &str,
        to: &str,
        date: chrono::NaiveDate,
    ) -> Result<Option<DomainExchangeRate>, DomainError> {
        let cutoff = date
            .succ_opt()
            .ok_or_else(|| DomainError::Validation("Invalid exchange rate date".into()))?
            .and_hms_opt(0, 0, 0)
            .ok_or_else(|| DomainError::Validation("Invalid exchange rate date".into()))?
            .and_utc();
        let model = ExchangeRateEntity::find()
            .filter(exchange_rate::Column::OrgId.eq(org_id))
            .filter(exchange_rate::Column::BaseCurrencyId.eq(from))
            .filter(exchange_rate::Column::TargetCurrencyId.eq(to))
            .filter(exchange_rate::Column::EffectiveDate.lt(cutoff))
            .order_by_desc(exchange_rate::Column::EffectiveDate)
            .order_by_desc(exchange_rate::Column::CreatedAt)
            .one(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(model.map(|m| DomainExchangeRate {
            id: m.id,
            org_id: m.org_id,
            from_currency: m.base_currency_id,
            to_currency: m.target_currency_id,
            rate: m.rate,
            effective_date: m.effective_date,
            created_at: m.created_at,
        }))
    }
}

fn map_student_fee_model_to_domain(m: student_fee::Model) -> DomainStudentFee {
    DomainStudentFee {
        id: m.id,
        org_id: m.org_id,
        period_id: m.period_id.unwrap_or_default(),
        student_id: m.student_id,
        enrollment_id: m.enrollment_id,
        fee_template_id: m.fee_template_id,
        original_amount: m.original_amount,
        discount_amount: m.discount_amount,
        subtotal_amount: m.subtotal_amount,
        tax_rate: m.tax_rate,
        tax_amount: m.tax_amount,
        net_amount: m.net_amount,
        paid_amount: m.paid_amount.unwrap_or(Decimal::ZERO),
        balance_due: m.balance_due.unwrap_or(m.net_amount),
        status: match m.status.as_str() {
            "partially_paid" => FeeStatus::PartiallyPaid,
            "paid" => FeeStatus::Paid,
            "overdue" => FeeStatus::Overdue,
            "cancelled" => FeeStatus::Cancelled,
            "refunded" => FeeStatus::Refunded,
            _ => FeeStatus::Pending,
        },
        due_date: m.due_date,
        discount_details: m.discount_details,
        installment_number: m.installment_number.map(|n| n as u32),
        billing_key: m.billing_key,
        notes: m.notes,
        created_by: m.created_by,
        created_at: m.created_at.into(),
        updated_at: m.updated_at.into(),
    }
}

fn map_payment_model_to_domain(m: payment::Model) -> DomainPayment {
    DomainPayment {
        id: m.id,
        org_id: m.org_id,
        fee_id: m.fee_id,
        enrollment_id: m.enrollment_id,
        student_id: m.student_id,
        account_id: m.account_id,
        amount: m.amount,
        currency_code: m.currency_code.unwrap_or_else(|| "SAR".into()),
        exchange_rate: m.exchange_rate.unwrap_or(Decimal::ONE),
        base_amount: m.base_amount.unwrap_or(m.amount),
        method: match m.method.to_lowercase().as_str() {
            "bank_transfer" => PaymentMethod::BankTransfer,
            "check" => PaymentMethod::Check,
            "credit_card" => PaymentMethod::CreditCard,
            "mada" => PaymentMethod::Mada,
            "apple_pay" => PaymentMethod::ApplePay,
            _ => PaymentMethod::Cash,
        },
        reference: m.reference,
        receipt_number: m.receipt_number,
        journal_entry_id: m.journal_entry_id,
        payer_name: m.payer_name,
        payer_phone: m.payer_phone,
        notes: m.notes,
        paid_at: m.paid_at.into(),
        created_by: m.created_by,
        created_at: m.created_at.into(),
        updated_at: m
            .updated_at
            .map(Into::into)
            .unwrap_or_else(|| m.created_at.into()),
        org_unit_id: m.org_unit_id,
    }
}

fn map_cost_center_model_to_domain(m: cost_center::Model) -> DomainCostCenter {
    DomainCostCenter {
        id: m.id,
        org_id: m.org_id,
        parent_id: m.parent_id,
        path: m.path,
        depth: m.depth,
        code: m.code,
        name: m.name,
        name_ar: m.name_ar,
        center_type: m.center_type,
        org_unit_id: m.org_unit_id,
        is_active: m.is_active,
        created_by: m.created_by,
        updated_by: m.updated_by,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

#[async_trait]
impl CostCenterRepository for FinanceRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainCostCenter>, DomainError> {
        let model = CostCenterEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_cost_center_model_to_domain))
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DomainCostCenter>, DomainError> {
        let models = CostCenterEntity::find()
            .filter(cost_center::Column::OrgId.eq(org_id))
            .order_by_asc(cost_center::Column::Code)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_cost_center_model_to_domain)
            .collect())
    }

    async fn find_by_code(
        &self,
        org_id: Uuid,
        code: &str,
    ) -> Result<Option<DomainCostCenter>, DomainError> {
        let model = CostCenterEntity::find()
            .filter(cost_center::Column::OrgId.eq(org_id))
            .filter(cost_center::Column::Code.eq(code))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_cost_center_model_to_domain))
    }

    async fn save(&self, ctx: &RequestContext, cc: &DomainCostCenter) -> Result<(), DomainError> {
        if ctx.tenant_id != cc.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let existing = CostCenterEntity::find_by_id(cc.id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let active = cost_center::ActiveModel {
            id: Set(cc.id),
            org_id: Set(cc.org_id),
            parent_id: Set(cc.parent_id),
            path: Set(cc.path.clone()),
            depth: Set(cc.depth),
            code: Set(cc.code.clone()),
            name: Set(cc.name.clone()),
            name_ar: Set(cc.name_ar.clone()),
            center_type: Set(cc.center_type.clone()),
            org_unit_id: Set(cc.org_unit_id),
            is_active: Set(cc.is_active),
            created_by: Set(cc.created_by),
            updated_by: Set(cc.updated_by),
            created_at: Set(cc.created_at),
            updated_at: Set(cc.updated_at),
        };
        if existing.is_some() {
            active
                .update(&self.db)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
        } else {
            active
                .insert(&self.db)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
        }
        Ok(())
    }

    async fn delete(&self, ctx: &RequestContext, cc: &DomainCostCenter) -> Result<(), DomainError> {
        if ctx.tenant_id != cc.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        if CostCenterEntity::find()
            .filter(cost_center::Column::OrgId.eq(cc.org_id))
            .filter(cost_center::Column::ParentId.eq(cc.id))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
            .is_some()
        {
            return Err(DomainError::Validation(
                "Cannot delete cost center with children".into(),
            ));
        }
        CostCenterEntity::delete_many()
            .filter(cost_center::Column::Id.eq(cc.id))
            .filter(cost_center::Column::OrgId.eq(cc.org_id))
            .exec(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(())
    }
}

fn map_account_balance_model_to_domain(m: account_balance::Model) -> DomainAccountBalance {
    DomainAccountBalance {
        id: m.id,
        org_id: m.org_id,
        account_id: m.account_id,
        calendar_id: m.calendar_id,
        org_unit_id: m.org_unit_id,
        cost_center_id: m.cost_center_id,
        currency_code: m.currency_code,
        balance_key: m.balance_key,
        opening_debit: m.opening_debit,
        opening_credit: m.opening_credit,
        period_debit: m.period_debit,
        period_credit: m.period_credit,
        base_opening_debit: m.base_opening_debit,
        base_opening_credit: m.base_opening_credit,
        base_period_debit: m.base_period_debit,
        base_period_credit: m.base_period_credit,
        updated_at: m.updated_at,
    }
}

#[async_trait]
impl AccountBalanceRepository for FinanceRepoImpl {
    async fn find_by_org(
        &self,
        org_id: Uuid,
        calendar_id: Option<Uuid>,
        org_unit_id: Option<Uuid>,
        cost_center_id: Option<Uuid>,
        currency_code: Option<&str>,
    ) -> Result<Vec<DomainAccountBalance>, DomainError> {
        let mut q = AccountBalanceEntity::find().filter(account_balance::Column::OrgId.eq(org_id));
        if let Some(cal) = calendar_id {
            q = q.filter(account_balance::Column::CalendarId.eq(cal));
        }
        if let Some(ou) = org_unit_id {
            q = q.filter(account_balance::Column::OrgUnitId.eq(ou));
        }
        if let Some(cc) = cost_center_id {
            q = q.filter(account_balance::Column::CostCenterId.eq(cc));
        }
        if let Some(cur) = currency_code {
            q = q.filter(account_balance::Column::CurrencyCode.eq(cur.to_uppercase()));
        }
        let rows = q
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(rows
            .into_iter()
            .map(map_account_balance_model_to_domain)
            .collect())
    }

    async fn find_by_account(
        &self,
        org_id: Uuid,
        account_id: Uuid,
        calendar_id: Option<Uuid>,
    ) -> Result<Vec<DomainAccountBalance>, DomainError> {
        let mut q = AccountBalanceEntity::find()
            .filter(account_balance::Column::OrgId.eq(org_id))
            .filter(account_balance::Column::AccountId.eq(account_id));
        if let Some(cal) = calendar_id {
            q = q.filter(account_balance::Column::CalendarId.eq(cal));
        }
        let rows = q
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(rows
            .into_iter()
            .map(map_account_balance_model_to_domain)
            .collect())
    }

    async fn upsert_opening_balance(&self, b: &DomainAccountBalance) -> Result<(), DomainError> {
        let active = account_balance::ActiveModel {
            id: Set(b.id),
            org_id: Set(b.org_id),
            account_id: Set(b.account_id),
            calendar_id: Set(b.calendar_id),
            org_unit_id: Set(b.org_unit_id),
            cost_center_id: Set(b.cost_center_id),
            currency_code: Set(b.currency_code.to_uppercase()),
            balance_key: Set(b.balance_key.clone()),
            opening_debit: Set(b.opening_debit),
            opening_credit: Set(b.opening_credit),
            period_debit: Set(b.period_debit),
            period_credit: Set(b.period_credit),
            base_opening_debit: Set(b.base_opening_debit),
            base_opening_credit: Set(b.base_opening_credit),
            base_period_debit: Set(b.base_period_debit),
            base_period_credit: Set(b.base_period_credit),
            updated_at: Set(b.updated_at),
        };
        AccountBalanceEntity::insert(active)
            .on_conflict(
                OnConflict::columns([
                    account_balance::Column::OrgId,
                    account_balance::Column::AccountId,
                    account_balance::Column::BalanceKey,
                ])
                .values([
                    (
                        account_balance::Column::OpeningDebit,
                        Expr::value(b.opening_debit),
                    ),
                    (
                        account_balance::Column::OpeningCredit,
                        Expr::value(b.opening_credit),
                    ),
                    (
                        account_balance::Column::BaseOpeningDebit,
                        Expr::value(b.base_opening_debit),
                    ),
                    (
                        account_balance::Column::BaseOpeningCredit,
                        Expr::value(b.base_opening_credit),
                    ),
                    (
                        account_balance::Column::UpdatedAt,
                        Expr::value(b.updated_at),
                    ),
                ])
                .to_owned(),
            )
            .exec(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use sea_orm::{Database, QueryTrait, Schema};

    #[tokio::test]
    async fn base_currency_and_organization_audit_commit_together() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        for table in [
            schema
                .create_table_from_entity(OrganizationEntity)
                .to_owned(),
            schema.create_table_from_entity(CurrencyEntity).to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .to_owned(),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        let organization = orbis_domain::entities::organization::Organization::new(
            "Institution".into(),
            "institution".into(),
            "UTC".into(),
            "en".into(),
        )
        .unwrap();
        let ctx = test_context(organization.id);
        orbis_app::ports::repositories::OrganizationRepository::save(
            &super::super::org_repo::OrgRepoImpl { db: db.clone() },
            &ctx,
            &organization,
        )
        .await
        .unwrap();
        db.execute(Statement::from_string(
            backend,
            "CREATE TABLE journal_entries (id uuid PRIMARY KEY, org_id uuid NOT NULL)",
        ))
        .await
        .unwrap();
        let repo = FinanceRepoImpl { db };
        let mut currency = DomainCurrency {
            code: "USD".into(),
            org_id: organization.id,
            name: "US Dollar".into(),
            name_ar: None,
            symbol: "$".into(),
            symbol_position: "before".into(),
            decimal_places: 2,
            is_base: true,
            is_active: true,
            updated_at: Utc::now(),
        };
        CurrencyRepository::save_base_currency(&repo, &ctx, &currency)
            .await
            .unwrap();
        assert_eq!(
            OrganizationEntity::find_by_id(ctx.tenant_id)
                .one(&repo.db)
                .await
                .unwrap()
                .unwrap()
                .base_currency_code
                .as_deref(),
            Some("USD")
        );
        assert_eq!(
            crate::repositories::settings_repo::load_settings(&repo.db, ctx.tenant_id)
                .await
                .unwrap()
                .finance
                .currency,
            "USD"
        );
        repo.db
            .execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO journal_entries (id, org_id) VALUES (?, ?)",
                [Uuid::new_v4().into(), ctx.tenant_id.into()],
            ))
            .await
            .unwrap();
        currency.code = "EUR".into();
        let change_result = CurrencyRepository::save_base_currency(&repo, &ctx, &currency).await;
        assert!(
            matches!(change_result, Err(DomainError::BusinessRule(_))),
            "{change_result:?}"
        );
        repo.db
            .execute(Statement::from_string(
                backend,
                "DELETE FROM journal_entries",
            ))
            .await
            .unwrap();
        repo.db
            .execute(Statement::from_string(backend, "DROP TABLE audit_events"))
            .await
            .unwrap();
        assert!(
            CurrencyRepository::save_base_currency(&repo, &ctx, &currency)
                .await
                .is_err()
        );
        assert!(
            CurrencyEntity::find_by_id("EUR".to_string())
                .one(&repo.db)
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(
            OrganizationEntity::find_by_id(ctx.tenant_id)
                .one(&repo.db)
                .await
                .unwrap()
                .unwrap()
                .base_currency_code
                .as_deref(),
            Some("USD")
        );
    }

    #[tokio::test]
    async fn currency_rate_and_audit_commit_together() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        for table in [
            schema
                .create_table_from_entity(OrganizationEntity)
                .to_owned(),
            schema.create_table_from_entity(CurrencyEntity).to_owned(),
            schema
                .create_table_from_entity(ExchangeRateEntity)
                .to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .to_owned(),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        let mut organization = orbis_domain::entities::organization::Organization::new(
            "Institution".into(),
            "institution".into(),
            "UTC".into(),
            "en".into(),
        )
        .unwrap();
        organization.base_currency_code = Some("USD".into());
        let ctx = test_context(organization.id);
        orbis_app::ports::repositories::OrganizationRepository::save(
            &super::super::org_repo::OrgRepoImpl { db: db.clone() },
            &ctx,
            &organization,
        )
        .await
        .unwrap();
        let repo = FinanceRepoImpl { db };
        let now = Utc::now();
        let currency = DomainCurrency {
            code: "EUR".into(),
            org_id: organization.id,
            name: "Euro".into(),
            name_ar: None,
            symbol: "€".into(),
            symbol_position: "after".into(),
            decimal_places: 2,
            is_base: false,
            is_active: true,
            updated_at: now,
        };
        let rate = DomainExchangeRate {
            id: Uuid::new_v4(),
            org_id: organization.id,
            from_currency: "USD".into(),
            to_currency: "EUR".into(),
            rate: Decimal::new(92, 2),
            effective_date: now - chrono::Duration::days(2),
            created_at: now - chrono::Duration::days(2),
        };
        CurrencyRepository::save_currency_with_rate(&repo, &ctx, &currency, &rate)
            .await
            .unwrap();
        assert!(
            CurrencyEntity::find_by_id("EUR".to_string())
                .one(&repo.db)
                .await
                .unwrap()
                .is_some()
        );
        assert_eq!(
            ExchangeRateEntity::find_by_id(rate.id)
                .one(&repo.db)
                .await
                .unwrap()
                .unwrap()
                .rate,
            Decimal::new(92, 2)
        );
        let newer = DomainExchangeRate {
            id: Uuid::new_v4(),
            rate: Decimal::new(88, 2),
            effective_date: now - chrono::Duration::days(1),
            created_at: now - chrono::Duration::days(1),
            ..rate.clone()
        };
        CurrencyRepository::save_currency_with_rate(&repo, &ctx, &currency, &newer)
            .await
            .unwrap();
        assert_eq!(
            CurrencyRepository::get_exchange_rate(&repo, ctx.tenant_id, "USD", "EUR")
                .await
                .unwrap()
                .unwrap()
                .id,
            newer.id
        );
        assert_eq!(
            CurrencyRepository::get_exchange_rate_on(
                &repo,
                ctx.tenant_id,
                "USD",
                "EUR",
                (now - chrono::Duration::days(2)).date_naive(),
            )
            .await
            .unwrap()
            .unwrap()
            .id,
            rate.id
        );
        repo.db
            .execute(Statement::from_string(backend, "DROP TABLE audit_events"))
            .await
            .unwrap();
        let failed = DomainExchangeRate {
            id: Uuid::new_v4(),
            rate: Decimal::new(85, 2),
            effective_date: now,
            created_at: now,
            ..rate.clone()
        };
        assert!(
            CurrencyRepository::save_currency_with_rate(&repo, &ctx, &currency, &failed)
                .await
                .is_err()
        );
        assert!(
            ExchangeRateEntity::find_by_id(failed.id)
                .one(&repo.db)
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(
            ExchangeRateEntity::find_by_id(rate.id)
                .one(&repo.db)
                .await
                .unwrap()
                .unwrap()
                .rate,
            Decimal::new(92, 2)
        );
        assert_eq!(
            ExchangeRateEntity::find_by_id(newer.id)
                .one(&repo.db)
                .await
                .unwrap()
                .unwrap()
                .rate,
            Decimal::new(88, 2)
        );
    }

    fn test_context(org_id: Uuid) -> RequestContext {
        RequestContext {
            tenant_id: org_id,
            actor: orbis_domain::iam::actor::Actor::User(Uuid::new_v4()),
            request_id: "finance-test".into(),
            source: orbis_app::context::ActionSource::Api,
            org_unit_path: None,
        }
    }

    async fn insert_test_fee(repo: &FinanceRepoImpl, fee: &DomainStudentFee) {
        fee_model(fee).insert(&repo.db).await.unwrap();
    }

    async fn insert_test_payment(repo: &FinanceRepoImpl, payment: &DomainPayment) {
        payment_model(payment).insert(&repo.db).await.unwrap();
    }

    async fn register_test_org(db: &DatabaseConnection, org_id: Uuid) {
        db.execute(Statement::from_sql_and_values(
            db.get_database_backend(),
            "INSERT INTO organizations (id) VALUES (?)",
            [org_id.into()],
        ))
        .await
        .unwrap();
    }

    fn test_fee(org_id: Uuid, now: chrono::DateTime<Utc>) -> DomainStudentFee {
        DomainStudentFee {
            id: Uuid::new_v4(),
            org_id,
            period_id: Uuid::new_v4(),
            student_id: Uuid::new_v4(),
            enrollment_id: None,
            fee_template_id: Uuid::new_v4(),
            original_amount: Decimal::new(10000, 2),
            discount_amount: Decimal::ZERO,
            subtotal_amount: Decimal::new(10000, 2),
            tax_rate: Decimal::ZERO,
            tax_amount: Decimal::ZERO,
            net_amount: Decimal::new(10000, 2),
            paid_amount: Decimal::ZERO,
            balance_due: Decimal::new(10000, 2),
            status: FeeStatus::Pending,
            due_date: chrono::NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
            discount_details: None,
            installment_number: None,
            billing_key: None,
            notes: None,
            created_by: None,
            created_at: now,
            updated_at: now,
        }
    }

    fn test_entry(org_id: Uuid, id: Uuid, now: chrono::DateTime<Utc>) -> DomainJournalEntry {
        let debit_account_id = Uuid::new_v4();
        let credit_account_id = Uuid::new_v4();
        let amount = Decimal::new(4000, 2);
        DomainJournalEntry {
            id,
            org_id,
            reference_number: format!("PAY-{}", id),
            accounting_date: now.date_naive(),
            amount,
            currency_code: "SAR".into(),
            exchange_rate: Decimal::ONE,
            base_amount: amount,
            debit_account_id,
            credit_account_id,
            description: "Test payment".into(),
            description_ar: None,
            source_type: "student_payment".into(),
            source_id: Some(id),
            status: JournalPostingStatus::Posted,
            lines: vec![
                JournalEntryLine {
                    id: Uuid::new_v4(),
                    account_id: debit_account_id,
                    debit_amount: amount,
                    credit_amount: Decimal::ZERO,
                    currency_code: Some("SAR".into()),
                    exchange_rate: Decimal::ONE,
                    base_debit_amount: amount,
                    base_credit_amount: Decimal::ZERO,
                    org_unit_id: None,
                    cost_center_id: None,
                    line_index: 1,
                    description: Some("Test payment".into()),
                    entity_type: None,
                    entity_id: None,
                },
                JournalEntryLine {
                    id: Uuid::new_v4(),
                    account_id: credit_account_id,
                    debit_amount: Decimal::ZERO,
                    credit_amount: amount,
                    currency_code: Some("SAR".into()),
                    exchange_rate: Decimal::ONE,
                    base_debit_amount: Decimal::ZERO,
                    base_credit_amount: amount,
                    org_unit_id: None,
                    cost_center_id: None,
                    line_index: 2,
                    description: Some("Test payment".into()),
                    entity_type: None,
                    entity_id: None,
                },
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
        }
    }

    fn test_payment(
        org_id: Uuid,
        fee_id: Uuid,
        id: Uuid,
        journal_id: Uuid,
        now: chrono::DateTime<Utc>,
    ) -> DomainPayment {
        DomainPayment {
            id,
            org_id,
            fee_id: Some(fee_id),
            enrollment_id: None,
            student_id: None,
            account_id: Uuid::new_v4(),
            amount: Decimal::new(4000, 2),
            currency_code: "SAR".into(),
            exchange_rate: Decimal::ONE,
            base_amount: Decimal::new(4000, 2),
            method: PaymentMethod::Cash,
            reference: None,
            receipt_number: None,
            journal_entry_id: Some(journal_id),
            payer_name: None,
            payer_phone: None,
            notes: None,
            paid_at: now,
            created_by: None,
            created_at: now,
            updated_at: now,
            org_unit_id: None,
        }
    }

    async fn create_payment_tables(db: &DatabaseConnection) {
        db.execute(Statement::from_string(
            db.get_database_backend(),
            "CREATE TABLE IF NOT EXISTS organizations (id TEXT PRIMARY KEY)",
        ))
        .await
        .unwrap();
        let schema = Schema::new(db.get_database_backend());
        for statement in [
            schema
                .create_table_from_entity(StudentFeeEntity)
                .if_not_exists()
                .to_owned(),
            schema
                .create_table_from_entity(JournalEntryEntity)
                .if_not_exists()
                .to_owned(),
            schema
                .create_table_from_entity(JournalEntryLineEntity)
                .if_not_exists()
                .to_owned(),
            schema
                .create_table_from_entity(PaymentEntity)
                .if_not_exists()
                .to_owned(),
            schema
                .create_table_from_entity(FeeTemplateEntity)
                .if_not_exists()
                .to_owned(),
            schema
                .create_table_from_entity(DiscountTemplateEntity)
                .if_not_exists()
                .to_owned(),
            schema
                .create_table_from_entity(AccountEntity)
                .if_not_exists()
                .to_owned(),
            schema
                .create_table_from_entity(AccountBalanceEntity)
                .if_not_exists()
                .to_owned(),
            schema
                .create_table_from_entity(CostCenterEntity)
                .if_not_exists()
                .to_owned(),
            schema
                .create_table_from_entity(crate::models::jobs::Entity)
                .if_not_exists()
                .to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .if_not_exists()
                .to_owned(),
        ] {
            db.execute(db.get_database_backend().build(&statement))
                .await
                .unwrap();
        }
        db.execute_unprepared(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_account_balances_unique_key ON account_balances (org_id, account_id, balance_key);",
        )
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn account_statement_includes_line_accounts_and_legacy_headers_through_end_date() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db };
        let org_id = Uuid::new_v4();
        let ctx = test_context(org_id);
        register_test_org(&repo.db, org_id).await;
        let now = Utc::now();
        let mut legacy = test_entry(org_id, Uuid::new_v4(), now);
        let account_id = legacy.debit_account_id;
        legacy.accounting_date = now.date_naive().pred_opt().unwrap();
        let mut detailed = test_entry(org_id, Uuid::new_v4(), now);
        detailed.lines.push(JournalEntryLine {
            id: Uuid::new_v4(),
            account_id,
            debit_amount: Decimal::ONE,
            credit_amount: Decimal::ZERO,
            currency_code: None,
            exchange_rate: Decimal::ONE,
            base_debit_amount: Decimal::ONE,
            base_credit_amount: Decimal::ZERO,
            org_unit_id: None,
            cost_center_id: None,
            line_index: 1,
            description: None,
            entity_type: None,
            entity_id: None,
        });
        detailed.lines.push(JournalEntryLine {
            id: Uuid::new_v4(),
            account_id: detailed.credit_account_id,
            debit_amount: Decimal::ZERO,
            credit_amount: Decimal::ONE,
            currency_code: None,
            exchange_rate: Decimal::ONE,
            base_debit_amount: Decimal::ZERO,
            base_credit_amount: Decimal::ONE,
            org_unit_id: None,
            cost_center_id: None,
            line_index: 2,
            description: None,
            entity_type: None,
            entity_id: None,
        });
        let mut future = test_entry(org_id, Uuid::new_v4(), now);
        future.credit_account_id = account_id;
        future.accounting_date = now.date_naive().succ_opt().unwrap();
        let unrelated = test_entry(org_id, Uuid::new_v4(), now);

        for entry in [&legacy, &detailed, &future, &unrelated] {
            JournalEntryRepository::save(&repo, &ctx, entry)
                .await
                .unwrap();
        }
        let fetched = repo
            .find_for_account_statement(org_id, account_id, Some(now.date_naive()))
            .await
            .unwrap();
        assert_eq!(
            fetched.iter().map(|entry| entry.id).collect::<HashSet<_>>(),
            HashSet::from([legacy.id, detailed.id]),
        );
        assert!(
            repo.find_for_account_statement(Uuid::new_v4(), account_id, None)
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn gateway_attempt_survives_rollback_and_completes_with_the_receipt() {
        use crate::models::jobs;
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db };
        let now = Utc::now();
        let org_id = Uuid::new_v4();
        let ctx = test_context(org_id);
        repo.db
            .execute(Statement::from_sql_and_values(
                repo.db.get_database_backend(),
                "INSERT INTO organizations (id) VALUES ($1)",
                [org_id.into()],
            ))
            .await
            .unwrap();
        let mut journal = test_entry(org_id, Uuid::new_v4(), now);
        let id = Uuid::new_v4();
        let mut payment = test_payment(org_id, Uuid::new_v4(), id, journal.id, now);
        payment.fee_id = None;
        payment.method = PaymentMethod::CreditCard;
        payment.reference = Some(id.to_string());
        journal.source_id = Some(id);
        let plan = GatewayPaymentPlan {
            payment,
            journal,
            request_fingerprint: "first".into(),
            gateway_account_scope: "test".into(),
        };
        repo.reserve_gateway_payment(&plan).await.unwrap();
        let mut conflicting = plan.clone();
        conflicting.request_fingerprint = "second".into();
        assert!(matches!(
            repo.reserve_gateway_payment(&conflicting).await,
            Err(DomainError::Conflict(_))
        ));
        repo.db
            .execute_unprepared("DROP TABLE audit_events")
            .await
            .unwrap();
        assert!(
            repo.save_payment_posting(&ctx, &plan.payment, &plan.journal, &[])
                .await
                .is_err()
        );
        assert!(
            PaymentRepository::find_by_id(&repo, id)
                .await
                .unwrap()
                .is_none()
        );
        let pending = jobs::Entity::find_by_id(id)
            .one(&repo.db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(pending.status, "pending");

        create_payment_tables(&repo.db).await;
        repo.save_payment_posting(&ctx, &plan.payment, &plan.journal, &[])
            .await
            .unwrap();
        let completed = jobs::Entity::find_by_id(id)
            .one(&repo.db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(completed.status, "completed");
        assert_eq!(completed.payload, serde_json::json!({}));
        assert!(
            PaymentRepository::find_by_id(&repo, id)
                .await
                .unwrap()
                .is_some()
        );
    }

    #[tokio::test]
    async fn fee_template_changes_require_audit_in_same_transaction() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db };
        let org_id = Uuid::new_v4();
        let ctx = test_context(org_id);
        let now = Utc::now();
        let mut template = DomainFeeTemplate {
            id: Uuid::new_v4(),
            org_id,
            code: "TEST-FEE".into(),
            name: "Test fee".into(),
            name_ar: None,
            category: "general".into(),
            default_amount: Decimal::from(10),
            currency_code: "YER".into(),
            revenue_account_id: Uuid::new_v4(),
            receivable_account_id: Uuid::new_v4(),
            applicable_levels: None,
            applicable_study_modes: None,
            frequency: FeeFrequency::Annual,
            is_mandatory: false,
            is_active: true,
            tax_rate: Decimal::ZERO,
            is_tax_inclusive: false,
            created_at: now,
            updated_at: now,
        };
        FeeTemplateRepository::save(&repo, &ctx, &template)
            .await
            .unwrap();
        template.default_amount = Decimal::from(20);
        FeeTemplateRepository::save(&repo, &ctx, &template)
            .await
            .unwrap();
        let events = crate::models::audit_event::Entity::find()
            .filter(crate::models::audit_event::Column::EntityId.eq(template.id))
            .all(&repo.db)
            .await
            .unwrap();
        assert_eq!(events.len(), 2);
        assert!(
            events
                .iter()
                .any(|event| event.action == "fee_template.created")
        );
        assert!(
            events
                .iter()
                .any(|event| event.action == "fee_template.updated")
        );

        repo.db
            .execute(Statement::from_string(
                sea_orm::DatabaseBackend::Sqlite,
                "DROP TABLE audit_events".to_string(),
            ))
            .await
            .unwrap();
        assert!(
            FeeTemplateRepository::delete(&repo, &ctx, &template)
                .await
                .is_err()
        );
        assert!(
            FeeTemplateRepository::find_by_id(&repo, template.id)
                .await
                .unwrap()
                .is_some()
        );
        template.id = Uuid::new_v4();
        assert!(
            FeeTemplateRepository::save(&repo, &ctx, &template)
                .await
                .is_err()
        );
        assert!(
            FeeTemplateRepository::find_by_id(&repo, template.id)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn discount_template_creation_rolls_back_when_audit_fails() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db };
        let org_id = Uuid::new_v4();
        let ctx = test_context(org_id);
        let now = Utc::now();
        let template = DomainDiscountTemplate {
            id: Uuid::new_v4(),
            org_id,
            code: "TEST-DISC".into(),
            name: "Test discount".into(),
            name_ar: None,
            discount_type: DiscountType::Percentage,
            value: Decimal::from(10),
            eligibility_rules: None,
            is_approval_required: false,
            is_auto_apply: false,
            is_stackable: false,
            priority: 1,
            is_active: true,
            created_at: now,
            updated_at: now,
        };
        DiscountTemplateRepository::save(&repo, &ctx, &template)
            .await
            .unwrap();
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .filter(crate::models::audit_event::Column::EntityId.eq(template.id))
                .count(&repo.db)
                .await
                .unwrap(),
            1
        );
        repo.db
            .execute(Statement::from_string(
                sea_orm::DatabaseBackend::Sqlite,
                "DROP TABLE audit_events".to_string(),
            ))
            .await
            .unwrap();
        assert!(
            DiscountTemplateRepository::delete(&repo, &ctx, &template)
                .await
                .is_err()
        );
        assert!(
            DiscountTemplateRepository::find_by_id(&repo, template.id)
                .await
                .unwrap()
                .is_some()
        );
    }

    #[tokio::test]
    async fn account_creation_and_deletion_require_audit() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db };
        let org_id = Uuid::new_v4();
        repo.db
            .execute(Statement::from_sql_and_values(
                repo.db.get_database_backend(),
                "INSERT INTO organizations (id) VALUES ($1)",
                [org_id.into()],
            ))
            .await
            .unwrap();
        let ctx = test_context(org_id);
        let now = Utc::now();
        let account = DomainAccount {
            id: Uuid::new_v4(),
            org_id,
            code: "1001".into(),
            name: "Cash".into(),
            name_ar: None,
            account_type: AccountType::Asset,
            sub_type: Some("cash".into()),
            parent_id: None,
            path: "/1001/".into(),
            depth: 0,
            currency_code: Some("YER".into()),
            allow_multi_currency: true,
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
        AccountRepository::save(&repo, &ctx, &account)
            .await
            .unwrap();
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .filter(crate::models::audit_event::Column::EntityId.eq(account.id))
                .count(&repo.db)
                .await
                .unwrap(),
            1
        );
        let mut child = account.clone();
        child.id = Uuid::new_v4();
        child.sub_type = None;
        child.parent_id = Some(account.id);
        assert!(matches!(
            AccountRepository::save(&repo, &ctx, &child).await,
            Err(DomainError::Conflict(_))
        ));
        child.code = "100101".into();
        AccountRepository::save(&repo, &ctx, &child).await.unwrap();
        assert!(matches!(
            AccountRepository::delete(&repo, &ctx, &account).await,
            Err(DomainError::Validation(_))
        ));
        let mut changed = account.clone();
        changed.code = "1002".into();
        changed.version += 1;
        assert!(matches!(
            AccountRepository::save(&repo, &ctx, &changed).await,
            Err(DomainError::Validation(_))
        ));
        AccountRepository::delete(&repo, &ctx, &child)
            .await
            .unwrap();

        repo.db
            .execute(Statement::from_string(
                sea_orm::DatabaseBackend::Sqlite,
                "DROP TABLE audit_events".to_string(),
            ))
            .await
            .unwrap();
        assert!(
            AccountRepository::delete(&repo, &ctx, &account)
                .await
                .is_err()
        );
        assert!(
            AccountRepository::find_by_id(&repo, account.id)
                .await
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn student_fee_query_applies_organization_period_and_unpaid_filters() {
        let org_id = Uuid::new_v4();
        let period_id = Uuid::new_v4();
        let org_unit_id = Uuid::new_v4();
        let filter = orbis_domain::queries::filters::StudentFeeFilter {
            period_id: Some(period_id),
            org_unit_id: Some(org_unit_id),
            currency_code: Some("SAR".to_string()),
            from_date: Some(chrono::NaiveDate::from_ymd_opt(2026, 11, 1).unwrap()),
            to_date: Some(chrono::NaiveDate::from_ymd_opt(2026, 11, 30).unwrap()),
            only_unpaid: Some(true),
            ..Default::default()
        };

        for backend in [
            sea_orm::DatabaseBackend::Postgres,
            sea_orm::DatabaseBackend::Sqlite,
        ] {
            let statement = build_student_fee_list_query(org_id, &filter, backend).build(backend);
            let values = format!("{:?}", statement.values);
            assert!(statement.sql.contains("org_id"));
            assert!(statement.sql.contains("period_id"));
            assert!(statement.sql.contains("due_date"));
            assert!(statement.sql.contains("org_unit_id"));
            assert!(statement.sql.contains("fee_templates"));
            assert!(statement.sql.contains("balance_due"));
            assert!(values.contains("partially_paid"));
            assert!(values.contains(&org_id.to_string()));
            assert!(values.contains(&period_id.to_string()));
            assert!(values.contains(&org_unit_id.to_string()));
            assert!(values.contains("SAR"));
        }
    }

    #[test]
    fn student_fee_query_searches_student_and_fee_template_fields() {
        let org_id = Uuid::new_v4();
        let filter = orbis_domain::queries::filters::StudentFeeFilter {
            search: Some("Rana".to_string()),
            ..Default::default()
        };

        for backend in [
            sea_orm::DatabaseBackend::Postgres,
            sea_orm::DatabaseBackend::Sqlite,
        ] {
            let statement = build_student_fee_list_query(org_id, &filter, backend).build(backend);
            let values = format!("{:?}", statement.values);
            assert!(statement.sql.contains("student_fees"));
            assert!(statement.sql.contains("students"));
            assert!(statement.sql.contains("fee_templates"));
            assert!(values.contains("%Rana%"), "query values: {values}");
            assert!(values.contains(&org_id.to_string()));
        }
    }

    #[test]
    fn payment_query_applies_search_and_method_filters_before_pagination() {
        let org_id = Uuid::new_v4();
        let org_unit_id = Uuid::new_v4();
        let filter = orbis_domain::queries::filters::PaymentFilter {
            org_unit_id: Some(org_unit_id),
            currency_code: Some("SAR".to_string()),
            method: Some(PaymentMethod::Cash),
            search: Some("receipt-7".to_string()),
            ..Default::default()
        };

        for backend in [
            sea_orm::DatabaseBackend::Postgres,
            sea_orm::DatabaseBackend::Sqlite,
        ] {
            let statement = build_payment_list_query(org_id, &filter, backend).build(backend);
            let values = format!("{:?}", statement.values);

            assert!(statement.sql.contains("payments.method"));
            assert!(statement.sql.contains("org_unit_id"));
            assert!(statement.sql.contains("currency_code"));
            assert!(statement.sql.contains("payments.receipt_number"));
            assert!(statement.sql.contains("students"));
            assert!(values.contains("cash"));
            assert!(values.contains("%receipt-7%"), "query values: {values}");
            assert!(values.contains(&org_unit_id.to_string()));
            assert!(values.contains("SAR"));
            assert!(values.contains(&org_id.to_string()));
        }
    }

    #[tokio::test]
    async fn payment_day_filter_includes_local_midnight_and_fractional_last_second() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db };
        let org_id = Uuid::new_v4();
        let start = "2026-11-24T21:00:00Z"
            .parse::<chrono::DateTime<Utc>>()
            .unwrap();
        let end = start + chrono::Duration::days(1);
        let entries = [
            (start - chrono::Duration::seconds(1), false),
            (start, true),
            (end - chrono::Duration::milliseconds(100), true),
            (end, false),
        ];
        let mut expected = Vec::new();
        for (paid_at, included) in entries {
            let id = Uuid::new_v4();
            let mut payment = test_payment(org_id, Uuid::new_v4(), id, Uuid::new_v4(), paid_at);
            payment.fee_id = None;
            payment.journal_entry_id = None;
            insert_test_payment(&repo, &payment).await;
            if included {
                expected.push(id);
            }
        }
        expected.reverse();
        let page = PaymentRepository::list(
            &repo,
            org_id,
            orbis_domain::queries::filters::PaymentFilter {
                from_date: Some(start),
                to_date_exclusive: Some(end),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(
            page.items
                .into_iter()
                .map(|payment| payment.id)
                .collect::<Vec<_>>(),
            expected
        );
    }

    #[tokio::test]
    async fn treasury_overview_scopes_postings_and_disbursement_allocations() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared(
            "CREATE TABLE accounts (id TEXT, org_id TEXT, account_type TEXT, sub_type TEXT, code TEXT, org_unit_id TEXT);
             CREATE TABLE journal_entries (id TEXT, org_id TEXT, status TEXT, accounting_date TEXT, currency_code TEXT, org_unit_id TEXT, source_type TEXT, source_id TEXT);
             CREATE TABLE journal_entry_lines (id TEXT, journal_entry_id TEXT, account_id TEXT, currency_code TEXT, org_unit_id TEXT, cost_center_id TEXT, debit_amount REAL, credit_amount REAL, entity_type TEXT);
             INSERT INTO accounts VALUES
                ('cash', X'aaaaaaaaaaaa4aaaaaaaaaaaaaaaaaaa', 'asset', 'cash', 'X1', NULL),
                ('expense', X'aaaaaaaaaaaa4aaaaaaaaaaaaaaaaaaa', 'expense', NULL, 'X2', NULL);
             INSERT INTO journal_entries VALUES
                ('voucher', X'aaaaaaaaaaaa4aaaaaaaaaaaaaaaaaaa', 'posted', '2026-02-10', 'SAR', X'bbbbbbbbbbbb4bbbbbbbbbbbbbbbbbbb', 'disbursement_voucher', NULL),
                ('reversal', X'aaaaaaaaaaaa4aaaaaaaaaaaaaaaaaaa', 'posted', '2026-03-10', 'SAR', X'bbbbbbbbbbbb4bbbbbbbbbbbbbbbbbbb', 'reversal', 'voucher'),
                ('draft', X'aaaaaaaaaaaa4aaaaaaaaaaaaaaaaaaa', 'draft', '2026-03-10', 'SAR', X'bbbbbbbbbbbb4bbbbbbbbbbbbbbbbbbb', 'manual', NULL),
                ('transfer', X'aaaaaaaaaaaa4aaaaaaaaaaaaaaaaaaa', 'posted', '2026-03-10', 'SAR', X'dddddddddddd4ddddddddddddddddddd', 'inter_branch', NULL),
                ('other_org', X'eeeeeeeeeeee4eeeeeeeeeeeeeeeeeee', 'posted', '2026-03-10', 'SAR', X'bbbbbbbbbbbb4bbbbbbbbbbbbbbbbbbb', 'manual', NULL);
             INSERT INTO journal_entry_lines VALUES
                ('1', 'voucher', 'cash', NULL, NULL, NULL, 0, 100.30, 'treasury'),
                ('2', 'voucher', 'expense', NULL, NULL, X'cccccccccccc4ccccccccccccccccccc', 20.10, 0, NULL),
                ('3', 'voucher', 'expense', NULL, NULL, NULL, 80.20, 0, NULL),
                ('4', 'reversal', 'cash', NULL, NULL, NULL, 100.30, 0, 'treasury'),
                ('5', 'reversal', 'expense', NULL, NULL, X'cccccccccccc4ccccccccccccccccccc', 0, 20.10, NULL),
                ('6', 'reversal', 'expense', NULL, NULL, NULL, 0, 80.20, NULL),
                ('7', 'draft', 'cash', NULL, NULL, X'cccccccccccc4ccccccccccccccccccc', 900, 0, NULL),
                ('8', 'transfer', 'cash', 'USD', X'bbbbbbbbbbbb4bbbbbbbbbbbbbbbbbbb', X'cccccccccccc4ccccccccccccccccccc', 10, 0, NULL),
                ('9', 'transfer', 'cash', 'USD', NULL, X'cccccccccccc4ccccccccccccccccccc', 0, 10, NULL),
                ('10', 'other_org', 'cash', NULL, NULL, X'cccccccccccc4ccccccccccccccccccc', 800, 0, NULL);",
        )
        .await
        .unwrap();

        let repo = FinanceRepoImpl { db };
        let org_id = "aaaaaaaa-aaaa-4aaa-aaaa-aaaaaaaaaaaa".parse().unwrap();
        let mut filter = orbis_domain::queries::filters::StudentFeeFilter {
            org_unit_id: Some("bbbbbbbb-bbbb-4bbb-bbbb-bbbbbbbbbbbb".parse().unwrap()),
            from_date: Some("2026-02-01".parse().unwrap()),
            to_date: Some("2026-03-10".parse().unwrap()),
            ..Default::default()
        };

        let unallocated = repo.treasury_overview(org_id, &filter).await.unwrap();
        assert_eq!(unallocated[0].currency, "SAR");
        assert_eq!(unallocated[0].totals.credits, Decimal::new(10030, 2));
        assert_eq!(unallocated[0].totals.net, Decimal::ZERO);

        filter.ledger_cost_center_id =
            Some("cccccccc-cccc-4ccc-cccc-cccccccccccc".parse().unwrap());
        let scoped = repo.treasury_overview(org_id, &filter).await.unwrap();
        assert_eq!(scoped.len(), 2);
        assert_eq!(scoped[0].periods[0].date, "2026-02-01");
        assert_eq!(scoped[0].periods[0].movement.net, Decimal::new(-2010, 2));
        assert_eq!(scoped[0].periods[1].movement.net, Decimal::new(2010, 2));
        assert_eq!(scoped[0].chart_max, Decimal::new(2010, 2));
        assert_eq!(scoped[1].currency, "USD");
        assert_eq!(scoped[1].totals.net, Decimal::from(10));

        filter.from_date = Some("2026-03-01".parse().unwrap());
        let daily = repo.treasury_overview(org_id, &filter).await.unwrap();
        assert!(daily[0].daily);
        assert_eq!(daily[0].periods[0].date, "2026-03-10");
    }

    #[tokio::test]
    async fn student_fee_summary_aggregates_by_currency_in_database() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared(
            "CREATE TABLE student_fees (
                id INTEGER PRIMARY KEY,
                status TEXT NOT NULL DEFAULT 'pending',
                org_id TEXT NOT NULL,
                student_id TEXT NOT NULL,
                enrollment_id TEXT,
                fee_template_id TEXT NOT NULL,
                due_date TEXT NOT NULL,
                created_at TEXT,
                net_amount DECIMAL NOT NULL,
                paid_amount DECIMAL,
                balance_due DECIMAL
            )",
        )
        .await
        .unwrap();
        db.execute_unprepared(
            "CREATE TABLE fee_templates (
                id TEXT NOT NULL,
                org_id TEXT NOT NULL,
                currency_code TEXT NOT NULL
            )",
        )
        .await
        .unwrap();
        db.execute_unprepared(
            "CREATE TABLE students (
            id TEXT NOT NULL,
            org_id TEXT NOT NULL,
            org_unit_id TEXT,
            student_number TEXT,
            person_id TEXT
        )",
        )
        .await
        .unwrap();

        db.execute_unprepared(
            "CREATE TABLE journal_entries (
                id INTEGER PRIMARY KEY,
                org_id TEXT NOT NULL,
                source_type TEXT NOT NULL,
                source_id INTEGER NOT NULL,
                created_at TEXT NOT NULL,
                currency_code TEXT NOT NULL,
                accounting_date TEXT,
                status TEXT,
                is_reversed BOOLEAN,
                org_unit_id TEXT
            )",
        )
        .await
        .unwrap();

        db.execute_unprepared(
            "CREATE TABLE enrollments (id TEXT, org_id TEXT, section_id TEXT);
             CREATE TABLE sections (id TEXT, org_id TEXT, org_unit_id TEXT, name TEXT, name_ar TEXT);
             CREATE TABLE org_units (id TEXT, org_id TEXT, name TEXT, name_ar TEXT);
             CREATE TABLE persons (id TEXT, first_name TEXT, last_name TEXT, first_name_ar TEXT, last_name_ar TEXT, display_name TEXT);
             CREATE TABLE payments (org_id TEXT, journal_entry_id TEXT, paid_at TEXT, amount NUMERIC, currency_code TEXT, student_id TEXT, org_unit_id TEXT);
             CREATE TABLE accounts (id TEXT, org_id TEXT, account_type TEXT, sub_type TEXT, code TEXT, org_unit_id TEXT);
             CREATE TABLE journal_entry_lines (journal_entry_id INTEGER, account_id TEXT, currency_code TEXT, org_unit_id TEXT, debit_amount NUMERIC, credit_amount NUMERIC);",
        )
        .await
        .unwrap();

        let org_id = Uuid::new_v4();
        let other_org_id = Uuid::new_v4();
        let branch_one_id = Uuid::new_v4();
        let branch_two_id = Uuid::new_v4();
        let yer_template_id = Uuid::new_v4();
        let sar_template_id = Uuid::new_v4();
        let students = [
            (Uuid::new_v4(), org_id, branch_one_id),
            (Uuid::new_v4(), org_id, branch_two_id),
            (Uuid::new_v4(), org_id, branch_one_id),
            (Uuid::new_v4(), other_org_id, branch_one_id),
        ];
        let backend = db.get_database_backend();
        for (student_id, student_org_id, org_unit_id) in students {
            db.execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO students (id, org_id, org_unit_id) VALUES (?, ?, ?)",
                vec![student_id.into(), student_org_id.into(), org_unit_id.into()],
            ))
            .await
            .unwrap();
        }
        for (template_id, currency) in [(yer_template_id, "YER"), (sar_template_id, "SAR")] {
            db.execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO fee_templates (id, org_id, currency_code) VALUES (?, ?, ?)",
                vec![template_id.into(), org_id.into(), currency.into()],
            ))
            .await
            .unwrap();
        }
        for (fee_org_id, student, template_id, date, due, paid, balance) in [
            (
                org_id,
                students[0].0,
                yer_template_id,
                "2026-01-15",
                100,
                25,
                75,
            ),
            (
                org_id,
                students[1].0,
                yer_template_id,
                "2026-02-15",
                50,
                10,
                40,
            ),
            (
                org_id,
                students[2].0,
                sar_template_id,
                "2026-02-20",
                200,
                80,
                120,
            ),
            (
                other_org_id,
                students[3].0,
                yer_template_id,
                "2026-01-10",
                1000,
                0,
                1000,
            ),
        ] {
            db.execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO student_fees
                    (org_id, student_id, fee_template_id, due_date, net_amount, paid_amount, balance_due)
                    VALUES (?, ?, ?, ?, ?, ?, ?)",
                vec![
                    fee_org_id.into(),
                    student.into(),
                    template_id.into(),
                    date.into(),
                    Decimal::from(due).into(),
                    Decimal::from(paid).into(),
                    Decimal::from(balance).into(),
                ],
            ))
            .await
            .unwrap();
        }

        for branch in [branch_one_id, branch_two_id] {
            db.execute(Statement::from_sql_and_values(
                backend,
                "INSERT INTO org_units (id, org_id, name) VALUES (?, ?, 'Branch')",
                [branch.into(), org_id.into()],
            ))
            .await
            .unwrap();
        }
        let repo = FinanceRepoImpl { db };
        let summary = repo
            .summarize_by_currency(
                org_id,
                orbis_domain::queries::filters::StudentFeeFilter::default(),
            )
            .await
            .unwrap();

        assert_eq!(summary.len(), 2);
        assert_eq!(summary[0].currency, "SAR");
        assert_eq!(summary[0].due, Decimal::from(200));
        assert_eq!(summary[0].paid, Decimal::from(80));
        assert_eq!(summary[0].balance, Decimal::from(120));
        assert_eq!(summary[1].currency, "YER");
        assert_eq!(summary[1].due, Decimal::from(150));
        assert_eq!(summary[1].paid, Decimal::from(35));
        assert_eq!(summary[1].balance, Decimal::from(115));

        let branch_summary = repo
            .summarize_by_currency(
                org_id,
                orbis_domain::queries::filters::StudentFeeFilter {
                    org_unit_id: Some(branch_one_id),
                    from_date: Some(chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()),
                    to_date: Some(chrono::NaiveDate::from_ymd_opt(2026, 1, 31).unwrap()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(branch_summary.len(), 1);
        assert_eq!(branch_summary[0].currency, "YER");
        assert_eq!(branch_summary[0].due, Decimal::from(100));
        assert_eq!(branch_summary[0].paid, Decimal::from(25));
        assert_eq!(branch_summary[0].balance, Decimal::from(75));
        repo.db.execute(Statement::from_sql_and_values(
            backend,
            "INSERT INTO journal_entries (org_id, source_type, source_id, created_at, currency_code)
             VALUES (?, 'student_fee_invoice', 1, '2026-01-15', 'USD')",
            vec![org_id.into()],
        )).await.unwrap();
        let student_summary = repo
            .summarize_by_currency(
                org_id,
                orbis_domain::queries::filters::StudentFeeFilter {
                    student_id: Some(students[0].0),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(student_summary.len(), 1);
        assert_eq!(student_summary[0].currency, "USD");
        assert_eq!(student_summary[0].balance, Decimal::from(75));

        let overview = repo
            .finance_overview(
                org_id,
                "2026-02-16".parse().unwrap(),
                orbis_domain::queries::filters::StudentFeeFilter {
                    from_date: Some("2026-02-01".parse().unwrap()),
                    org_unit_id: Some(branch_one_id),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        // The future SAR fee is due in the selected window. The older USD
        // invoice still appears in aging, using its posted currency.
        assert_eq!(overview.summaries_by_currency[0].currency, "SAR");
        assert_eq!(overview.branch_receivables.len(), 1);
        assert_eq!(overview.branch_receivables[0].currency, "USD");
        assert_eq!(overview.branch_receivables[0].balance, Decimal::from(75));
        assert_eq!(overview.overdue_debtors.len(), 1);
        assert_eq!(overview.overdue_debtors[0].student_id, students[0].0);
        assert_eq!(overview.overdue_debtors[0].days_late, 32);
    }

    #[tokio::test]
    async fn payroll_disbursement_reserves_accrual_and_blocks_duplicate_or_unsafe_reversal() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db };
        let org_id = Uuid::new_v4();
        let ctx = test_context(org_id);
        let now = Utc::now();
        let mut accrual = test_entry(org_id, Uuid::new_v4(), now);
        accrual.source_type = "payroll_accrual".into();
        accrual.reference_number = "PAYROLL-2026-12".into();
        JournalEntryRepository::save(&repo, &ctx, &accrual)
            .await
            .unwrap();

        let mut voucher = test_entry(org_id, Uuid::new_v4(), now);
        voucher.source_type = "disbursement_voucher".into();
        voucher.source_id = Some(accrual.id);
        voucher.reference_number = "PAYROLL-DISB-2026-12".into();
        JournalEntryRepository::save(&repo, &ctx, &voucher)
            .await
            .unwrap();
        let mut duplicate = voucher.clone();
        duplicate.id = Uuid::new_v4();
        assert!(matches!(
            JournalEntryRepository::save(&repo, &ctx, &duplicate).await,
            Err(DomainError::ConcurrencyConflict(_))
        ));
        let reversal = test_entry(org_id, Uuid::new_v4(), now);
        assert!(matches!(
            repo.save_reversal(&ctx, &reversal, accrual.id, "test", None)
                .await,
            Err(DomainError::Conflict(_))
        ));
        assert!(
            !JournalEntryRepository::find_by_id(&repo, accrual.id)
                .await
                .unwrap()
                .unwrap()
                .is_reversed
        );
    }

    #[tokio::test]
    async fn journal_lines_and_reversal_are_committed_together() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db };
        let now = Utc::now();
        let org_id = Uuid::new_v4();
        let mut original = test_entry(org_id, Uuid::new_v4(), now);
        let debit_a = original.debit_account_id;
        let debit_b = Uuid::new_v4();
        let credit = original.credit_account_id;
        let line = |account_id, debit_amount, credit_amount| JournalEntryLine {
            id: Uuid::new_v4(),
            account_id,
            debit_amount,
            credit_amount,
            currency_code: None,
            exchange_rate: Decimal::ONE,
            base_debit_amount: debit_amount,
            base_credit_amount: credit_amount,
            org_unit_id: None,
            cost_center_id: None,
            line_index: 0,
            description: None,
            entity_type: None,
            entity_id: None,
        };
        original.lines = vec![
            line(debit_a, Decimal::ONE, Decimal::ZERO),
            line(debit_b, original.amount - Decimal::ONE, Decimal::ZERO),
            line(credit, Decimal::ZERO, original.amount),
        ];
        let ctx = test_context(org_id);
        JournalEntryRepository::save(&repo, &ctx, &original)
            .await
            .unwrap();
        assert!(matches!(
            JournalEntryRepository::save(&repo, &ctx, &original).await,
            Err(DomainError::ConcurrencyConflict(_))
        ));
        let stored = JournalEntryRepository::find_by_id(&repo, original.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stored.lines.len(), 3);
        let balances = repo
            .account_balances_at(org_id, now.date_naive())
            .await
            .unwrap();
        assert_eq!(balances[&debit_a]["SAR"], Decimal::ONE);
        assert_eq!(balances[&credit]["SAR"], -original.amount);

        let mut reversal = original.clone();
        reversal.lines = original
            .lines
            .iter()
            .map(|item| line(item.account_id, item.credit_amount, item.debit_amount))
            .collect();
        assert!(
            repo.save_reversal(&ctx, &reversal, original.id, "duplicate ID", None)
                .await
                .is_err()
        );
        let stored = JournalEntryRepository::find_by_id(&repo, original.id)
            .await
            .unwrap()
            .unwrap();
        assert!(!stored.is_reversed);

        reversal.id = Uuid::new_v4();
        repo.save_reversal(&ctx, &reversal, original.id, "test", None)
            .await
            .unwrap();
        assert!(
            repo.save_reversal(&ctx, &reversal, original.id, "second reversal", None)
                .await
                .is_err()
        );
        let entries = JournalEntryRepository::find_by_org(&repo, org_id)
            .await
            .unwrap();
        assert_eq!(entries.len(), 2);
        let balances = repo
            .account_balances_at(org_id, now.date_naive())
            .await
            .unwrap();
        assert!(
            balances
                .values()
                .flatten()
                .all(|(_, amount)| amount.is_zero())
        );
        assert!(
            entries
                .iter()
                .any(|entry| entry.id == original.id && entry.is_reversed)
        );
        assert!(
            entries
                .iter()
                .any(|entry| entry.id == reversal.id && entry.lines.len() == 3)
        );
    }

    #[tokio::test]
    async fn journal_posting_requires_audit_in_same_transaction() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db };
        let org_id = Uuid::new_v4();
        let ctx = test_context(org_id);
        let first = test_entry(org_id, Uuid::new_v4(), Utc::now());
        JournalEntryRepository::save(&repo, &ctx, &first)
            .await
            .unwrap();
        let audit_count = crate::models::audit_event::Entity::find()
            .filter(crate::models::audit_event::Column::EntityId.eq(first.id))
            .count(&repo.db)
            .await
            .unwrap();
        assert_eq!(audit_count, 1);

        repo.db
            .execute(Statement::from_string(
                sea_orm::DatabaseBackend::Sqlite,
                "DROP TABLE audit_events".to_string(),
            ))
            .await
            .unwrap();
        let second = test_entry(org_id, Uuid::new_v4(), Utc::now());
        assert!(
            JournalEntryRepository::save(&repo, &ctx, &second)
                .await
                .is_err()
        );
        assert!(
            JournalEntryRepository::find_by_id(&repo, second.id)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn fee_invoice_and_installments_reject_partial_writes() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db: db.clone() };
        let now = Utc::now();
        let org_id = Uuid::new_v4();
        register_test_org(&db, org_id).await;
        let mut invoice = test_entry(org_id, Uuid::new_v4(), now);
        let fee = test_fee(org_id, now);
        invoice.source_type = "student_fee_invoice".into();
        invoice.source_id = Some(fee.id);
        repo.save_fee_invoice(&test_context(org_id), &fee, &invoice)
            .await
            .unwrap();
        assert_eq!(
            crate::models::jobs::Entity::find()
                .count(&db)
                .await
                .unwrap(),
            1
        );

        let queued = crate::models::jobs::Entity::find()
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        let events: Vec<DomainEvent> =
            serde_json::from_value(queued.payload["events"].clone()).unwrap();
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .count(&db)
                .await
                .unwrap(),
            2
        );
        assert!(
            events
                .iter()
                .any(|event| matches!(event, DomainEvent::StudentFeeGenerated { .. }))
        );

        let duplicate = test_fee(org_id, now);
        assert!(
            repo.save_fee_invoice(&test_context(org_id), &duplicate, &invoice)
                .await
                .is_err()
        );
        assert_eq!(
            crate::models::jobs::Entity::find()
                .count(&db)
                .await
                .unwrap(),
            1
        );
        assert!(
            StudentFeeRepository::find_by_id(&repo, duplicate.id)
                .await
                .unwrap()
                .is_none()
        );

        let mut first = fee.clone();
        first.installment_number = Some(1);
        first.net_amount = fee.net_amount / Decimal::from(2);
        first.original_amount = first.net_amount;
        first.balance_due = first.net_amount;
        let mut second = first.clone();
        second.installment_number = Some(2);
        second.due_date = first.due_date.succ_opt().unwrap();
        assert!(
            repo.save_fee_installments(
                &test_context(org_id),
                &fee,
                &[first.clone(), second.clone()]
            )
            .await
            .is_err()
        );
        let stored = StudentFeeRepository::find_by_id(&repo, fee.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stored.net_amount, fee.net_amount);
        assert_eq!(stored.installment_number, None);
        second.id = Uuid::new_v4();
        repo.save_fee_installments(&test_context(org_id), &fee, &[first, second])
            .await
            .unwrap();
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .filter(
                    crate::models::audit_event::Column::Action
                        .eq("student_fee.installments_scheduled")
                )
                .count(&repo.db)
                .await
                .unwrap(),
            1
        );
        assert_eq!(
            StudentFeeRepository::find_by_org(&repo, org_id)
                .await
                .unwrap()
                .len(),
            2
        );
        let unsplit = test_fee(org_id, now);
        insert_test_fee(&repo, &unsplit).await;
        let mut next_first = unsplit.clone();
        next_first.installment_number = Some(1);
        next_first.net_amount = unsplit.net_amount / Decimal::from(2);
        next_first.original_amount = next_first.net_amount;
        next_first.balance_due = next_first.net_amount;
        let mut next_second = next_first.clone();
        next_second.id = Uuid::new_v4();
        next_second.installment_number = Some(2);
        next_second.due_date = next_first.due_date.succ_opt().unwrap();
        repo.db
            .execute(Statement::from_string(
                sea_orm::DatabaseBackend::Sqlite,
                "DROP TABLE audit_events".to_string(),
            ))
            .await
            .unwrap();
        assert!(
            repo.save_fee_installments(
                &test_context(org_id),
                &unsplit,
                &[next_first, next_second.clone()]
            )
            .await
            .is_err()
        );
        let unchanged = StudentFeeRepository::find_by_id(&repo, unsplit.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(unchanged.installment_number, None);
        assert_eq!(unchanged.net_amount, unsplit.net_amount);
        assert!(
            StudentFeeRepository::find_by_id(&repo, next_second.id)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn calendar_closing_commits_journal_and_lock_together() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        db.execute_unprepared(
            "CREATE TABLE academic_calendars (
            id BLOB PRIMARY KEY, org_id BLOB NOT NULL, status TEXT NOT NULL,
            is_locked BOOLEAN NOT NULL, closing_entry_id BLOB NULL,
            locked_at TEXT, locked_by BLOB, updated_at TEXT
        )",
        )
        .await
        .unwrap();
        let repo = FinanceRepoImpl { db: db.clone() };
        let org_id = Uuid::new_v4();
        register_test_org(&db, org_id).await;
        let ctx = test_context(org_id);
        let calendar = Uuid::new_v4();
        db.execute(Statement::from_sql_and_values(
            sea_orm::DbBackend::Sqlite,
            "INSERT INTO academic_calendars (id, org_id, status, is_locked) VALUES (?, ?, 'active', FALSE)",
            [calendar.into(), org_id.into()],
        )).await.unwrap();
        let mut closing = test_entry(org_id, Uuid::new_v4(), Utc::now());
        closing.calendar_id = Some(calendar);
        closing.source_id = Some(calendar);
        closing.source_type = "closing".into();
        JournalEntryRepository::save(&repo, &ctx, &closing)
            .await
            .unwrap();
        let row = db
            .query_one(Statement::from_sql_and_values(
                sea_orm::DbBackend::Sqlite,
                "SELECT closing_entry_id, status, is_locked FROM academic_calendars WHERE id = ?",
                [calendar.into()],
            ))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            row.try_get::<Uuid>("", "closing_entry_id").unwrap(),
            closing.id
        );
        assert_eq!(row.try_get::<String>("", "status").unwrap(), "closed");
        assert!(row.try_get::<bool>("", "is_locked").unwrap());

        let mut duplicate = closing.clone();
        duplicate.id = Uuid::new_v4();
        duplicate.reference_number = format!("CLOSE-{}", duplicate.id);
        for line in &mut duplicate.lines {
            line.id = Uuid::new_v4();
        }
        assert!(
            JournalEntryRepository::save(&repo, &ctx, &duplicate)
                .await
                .is_err()
        );
        assert!(
            JournalEntryRepository::find_by_id(&repo, duplicate.id)
                .await
                .unwrap()
                .is_none()
        );
        let balances = account_balance::Entity::find()
            .filter(account_balance::Column::OrgId.eq(org_id))
            .all(&db)
            .await
            .unwrap();
        assert_eq!(balances.len(), 2);
        assert!(
            balances
                .iter()
                .all(|row| row.period_debit + row.period_credit == closing.amount)
        );
    }

    #[tokio::test]
    async fn fee_billing_key_retries_keep_one_invoice_and_one_ledger_posting() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        db.execute_unprepared("CREATE UNIQUE INDEX idx_fee_cycle_test ON student_fees (org_id, billing_key) WHERE billing_key IS NOT NULL")
            .await.unwrap();
        let repo = FinanceRepoImpl { db: db.clone() };
        let now = Utc::now();
        let org_id = Uuid::new_v4();
        register_test_org(&db, org_id).await;
        let ctx = test_context(org_id);
        let mut fee = test_fee(org_id, now);
        fee.billing_key = Some(format!(
            "mandatory:{}:student:{}:month:2026-12",
            fee.fee_template_id, fee.student_id
        ));
        let mut invoice = test_entry(org_id, Uuid::new_v4(), now);
        invoice.source_type = "student_fee_invoice".into();
        invoice.source_id = Some(fee.id);
        let first = repo.save_fee_invoice(&ctx, &fee, &invoice).await.unwrap();
        let mut retry = fee.clone();
        retry.id = Uuid::new_v4();
        let mut retry_invoice = test_entry(org_id, Uuid::new_v4(), now);
        retry_invoice.source_type = "student_fee_invoice".into();
        retry_invoice.source_id = Some(retry.id);
        let second = repo
            .save_fee_invoice(&ctx, &retry, &retry_invoice)
            .await
            .unwrap();
        assert_eq!(first.id, second.id);
        assert_eq!(StudentFeeEntity::find().count(&db).await.unwrap(), 1);
        assert_eq!(JournalEntryEntity::find().count(&db).await.unwrap(), 1);
        let balances = account_balance::Entity::find().all(&db).await.unwrap();
        assert_eq!(balances.len(), 2);
        assert!(
            balances
                .iter()
                .all(|row| row.period_debit + row.period_credit == invoice.amount)
        );
    }

    #[tokio::test]
    async fn receipt_reference_edit_preserves_the_ledger_and_audits_the_change() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db: db.clone() };
        let now = Utc::now();
        let org_id = Uuid::new_v4();
        register_test_org(&db, org_id).await;
        let ctx = test_context(org_id);
        let fee = test_fee(org_id, now);
        insert_test_fee(&repo, &fee).await;
        let entry = test_entry(org_id, Uuid::new_v4(), now);
        let payment = test_payment(org_id, fee.id, entry.debit_account_id, entry.id, now);
        let mut paid_fee = fee.clone();
        paid_fee.apply_payment(payment.amount);
        repo.save_payment_posting(&ctx, &payment, &entry, &[(fee, paid_fee)])
            .await
            .unwrap();
        let stored = PaymentRepository::find_by_id(&repo, payment.id)
            .await
            .unwrap()
            .unwrap();
        repo.update_payment_reference(&ctx, &stored, Some("BANK-18".into()), "Corrected typo")
            .await
            .unwrap();
        let updated = PaymentRepository::find_by_id(&repo, payment.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(updated.reference.as_deref(), Some("BANK-18"));
        assert_eq!(updated.amount, payment.amount);
        assert_eq!(updated.journal_entry_id, payment.journal_entry_id);
        let journal = JournalEntryRepository::find_by_org(&repo, org_id)
            .await
            .unwrap();
        assert_eq!(journal.len(), 1);
        assert!(!journal[0].is_reversed);
        let audit = crate::models::audit_event::Entity::find()
            .filter(crate::models::audit_event::Column::Action.eq("payment.reference_updated"))
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert!(audit.metadata.is_some());
    }

    #[tokio::test]
    async fn receipt_correction_preserves_payment_and_reverses_balances_once() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db: db.clone() };
        let now = Utc::now();
        let org_id = Uuid::new_v4();
        register_test_org(&db, org_id).await;
        let ctx = test_context(org_id);
        let fee = test_fee(org_id, now);
        insert_test_fee(&repo, &fee).await;
        let mut entry = test_entry(org_id, Uuid::new_v4(), now);
        let payment = test_payment(org_id, fee.id, entry.debit_account_id, entry.id, now);
        entry.source_id = Some(payment.id);
        let mut paid_fee = fee.clone();
        paid_fee.apply_payment(payment.amount);
        repo.save_payment_posting(&ctx, &payment, &entry, &[(fee.clone(), paid_fee.clone())])
            .await
            .unwrap();

        let mut reversal = entry.clone();
        reversal.id = Uuid::new_v4();
        reversal.reference_number = format!("REV-{}", entry.reference_number);
        reversal.source_type = "receipt_correction".into();
        reversal.source_id = Some(entry.id);
        for line in &mut reversal.lines {
            line.id = Uuid::new_v4();
            std::mem::swap(&mut line.debit_amount, &mut line.credit_amount);
            std::mem::swap(&mut line.base_debit_amount, &mut line.base_credit_amount);
        }
        let correction = Some((payment.id, Some((&paid_fee, &fee))));
        repo.save_reversal(&ctx, &reversal, entry.id, "Wrong amount", correction)
            .await
            .unwrap();
        assert!(
            repo.save_reversal(&ctx, &reversal, entry.id, "Retry", correction)
                .await
                .is_err()
        );
        assert!(
            PaymentEntity::find_by_id(payment.id)
                .one(&db)
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            JournalEntryRepository::find_by_id(&repo, entry.id)
                .await
                .unwrap()
                .unwrap()
                .is_reversed
        );
        assert_eq!(
            StudentFeeRepository::find_by_id(&repo, fee.id)
                .await
                .unwrap()
                .unwrap()
                .paid_amount,
            fee.paid_amount
        );
        let balances = account_balance::Entity::find()
            .filter(account_balance::Column::OrgId.eq(org_id))
            .all(&db)
            .await
            .unwrap();
        assert_eq!(balances.len(), 2);
        assert!(
            balances
                .iter()
                .all(|balance| balance.period_debit == balance.period_credit
                    && balance.base_period_debit == balance.base_period_credit)
        );
    }

    #[tokio::test]
    async fn fee_refund_rolls_back_when_the_journal_cannot_be_written() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db };
        let now = Utc::now();
        let org_id = Uuid::new_v4();
        register_test_org(&repo.db, org_id).await;
        let fee = test_fee(org_id, now);
        insert_test_fee(&repo, &fee).await;
        let original = test_entry(org_id, Uuid::new_v4(), now);
        let payment = test_payment(org_id, fee.id, original.debit_account_id, original.id, now);
        let mut paid_fee = fee.clone();
        paid_fee.apply_payment(payment.amount);
        repo.save_payment_posting(
            &test_context(org_id),
            &payment,
            &original,
            &[(fee, paid_fee.clone())],
        )
        .await
        .unwrap();
        let mut refund = test_entry(org_id, Uuid::new_v4(), now);
        refund.source_id = Some(payment.id);
        refund.amount = Decimal::from(20);
        refund.base_amount = refund.amount;
        JournalEntryRepository::save(&repo, &test_context(refund.org_id), &refund)
            .await
            .unwrap();
        let mut updated = paid_fee.clone();
        updated.paid_amount = Decimal::from(20);
        updated.balance_due = updated.net_amount - updated.paid_amount;
        assert!(
            repo.save_fee_refund(&test_context(org_id), &paid_fee, &updated, &refund)
                .await
                .is_err()
        );
        let stored = StudentFeeRepository::find_by_id(&repo, paid_fee.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stored.paid_amount, paid_fee.paid_amount);
        refund.id = Uuid::new_v4();
        for line in &mut refund.lines {
            line.id = Uuid::new_v4();
        }
        repo.save_fee_refund(&test_context(org_id), &paid_fee, &updated, &refund)
            .await
            .unwrap();
        let stored = StudentFeeRepository::find_by_id(&repo, paid_fee.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stored.paid_amount, updated.paid_amount);

        repo.db
            .execute(Statement::from_string(
                sea_orm::DatabaseBackend::Sqlite,
                "DROP TABLE audit_events".to_string(),
            ))
            .await
            .unwrap();
        let mut next_fee = updated.clone();
        next_fee.paid_amount = Decimal::from(10);
        next_fee.balance_due = next_fee.net_amount - next_fee.paid_amount;
        let mut next_refund = refund.clone();
        next_refund.id = Uuid::new_v4();
        next_refund.amount = Decimal::from(10);
        next_refund.base_amount = next_refund.amount;
        assert!(
            repo.save_fee_refund(&test_context(org_id), &updated, &next_fee, &next_refund)
                .await
                .is_err()
        );
        let stored = StudentFeeRepository::find_by_id(&repo, paid_fee.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stored.paid_amount, updated.paid_amount);
        assert!(
            JournalEntryEntity::find_by_id(next_refund.id)
                .one(&repo.db)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn payment_posting_rolls_back_as_a_unit_and_rejects_stale_fee_balance() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db: db.clone() };
        let now = Utc::now();
        let org_id = Uuid::new_v4();
        register_test_org(&db, org_id).await;
        let fee = test_fee(org_id, now);
        insert_test_fee(&repo, &fee).await;

        let failed_entry = test_entry(org_id, Uuid::new_v4(), now);
        let failed_payment = test_payment(org_id, fee.id, Uuid::new_v4(), Uuid::new_v4(), now);
        insert_test_payment(&repo, &failed_payment).await;
        let mut updated_fee = fee.clone();
        updated_fee.apply_payment(failed_payment.amount);
        assert!(
            repo.save_payment_posting(
                &test_context(org_id),
                &failed_payment,
                &failed_entry,
                &[(fee.clone(), updated_fee)],
            )
            .await
            .is_err()
        );
        let unchanged_fee = StudentFeeRepository::find_by_id(&repo, fee.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(unchanged_fee.paid_amount, Decimal::ZERO);
        assert_eq!(unchanged_fee.balance_due, fee.balance_due);
        assert!(
            JournalEntryEntity::find_by_id(failed_entry.id)
                .one(&db)
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(
            crate::models::jobs::Entity::find()
                .count(&db)
                .await
                .unwrap(),
            0
        );

        let entry = test_entry(org_id, Uuid::new_v4(), now);
        let payment = test_payment(org_id, fee.id, Uuid::new_v4(), entry.id, now);
        let mut updated_fee = fee.clone();
        updated_fee.apply_payment(payment.amount);
        repo.save_payment_posting(
            &test_context(org_id),
            &payment,
            &entry,
            &[(fee.clone(), updated_fee)],
        )
        .await
        .unwrap();
        assert_eq!(
            crate::models::jobs::Entity::find()
                .count(&db)
                .await
                .unwrap(),
            1
        );

        let queued = crate::models::jobs::Entity::find()
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        let events: Vec<DomainEvent> =
            serde_json::from_value(queued.payload["events"].clone()).unwrap();
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .count(&db)
                .await
                .unwrap(),
            2
        );
        assert!(
            events
                .iter()
                .any(|event| matches!(event, DomainEvent::PaymentReceived { .. }))
        );

        let stale_entry = test_entry(org_id, Uuid::new_v4(), now);
        let stale_payment = test_payment(org_id, fee.id, Uuid::new_v4(), stale_entry.id, now);
        let mut stale_updated_fee = fee.clone();
        stale_updated_fee.apply_payment(stale_payment.amount);
        assert!(matches!(
            repo.save_payment_posting(
                &test_context(org_id),
                &stale_payment,
                &stale_entry,
                &[(fee.clone(), stale_updated_fee)],
            )
            .await,
            Err(DomainError::ConcurrencyConflict(_))
        ));
        assert_eq!(
            crate::models::jobs::Entity::find()
                .count(&db)
                .await
                .unwrap(),
            1
        );
        let final_fee = StudentFeeRepository::find_by_id(&repo, fee.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(final_fee.paid_amount, payment.amount);
        assert_eq!(PaymentEntity::find().all(&db).await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn payment_posting_rolls_back_when_event_job_cannot_be_saved() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db: db.clone() };
        let now = Utc::now();
        let org_id = Uuid::new_v4();
        register_test_org(&db, org_id).await;
        let fee = test_fee(org_id, now);
        insert_test_fee(&repo, &fee).await;
        db.execute(Statement::from_string(
            db.get_database_backend(),
            "DROP TABLE jobs",
        ))
        .await
        .unwrap();

        let entry = test_entry(org_id, Uuid::new_v4(), now);
        let payment = test_payment(org_id, fee.id, Uuid::new_v4(), entry.id, now);
        let mut updated_fee = fee.clone();
        updated_fee.apply_payment(payment.amount);
        assert!(
            repo.save_payment_posting(
                &test_context(org_id),
                &payment,
                &entry,
                &[(fee.clone(), updated_fee)],
            )
            .await
            .is_err()
        );
        let stored = StudentFeeRepository::find_by_id(&repo, fee.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stored.balance_due, fee.balance_due);
        assert!(
            JournalEntryEntity::find_by_id(entry.id)
                .one(&db)
                .await
                .unwrap()
                .is_none()
        );
        assert!(
            PaymentEntity::find_by_id(payment.id)
                .one(&db)
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .count(&db)
                .await
                .unwrap(),
            0
        );
    }

    #[tokio::test]
    async fn fee_invoice_rolls_back_when_event_job_cannot_be_saved() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db: db.clone() };
        let now = Utc::now();
        let org_id = Uuid::new_v4();
        register_test_org(&db, org_id).await;
        db.execute(Statement::from_string(
            db.get_database_backend(),
            "DROP TABLE jobs",
        ))
        .await
        .unwrap();

        let fee = test_fee(org_id, now);
        let mut invoice = test_entry(org_id, Uuid::new_v4(), now);
        invoice.source_type = "student_fee_invoice".into();
        invoice.source_id = Some(fee.id);
        assert!(
            repo.save_fee_invoice(&test_context(org_id), &fee, &invoice)
                .await
                .is_err()
        );
        assert!(
            StudentFeeRepository::find_by_id(&repo, fee.id)
                .await
                .unwrap()
                .is_none()
        );
        assert!(
            JournalEntryEntity::find_by_id(invoice.id)
                .one(&db)
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .count(&db)
                .await
                .unwrap(),
            0
        );
    }

    #[tokio::test]
    async fn deleting_payment_restores_fee_and_writes_audit_in_one_transaction() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db: db.clone() };
        let now = Utc::now();
        let org_id = Uuid::new_v4();
        register_test_org(&db, org_id).await;
        let ctx = test_context(org_id);
        let fee = test_fee(org_id, now);
        insert_test_fee(&repo, &fee).await;
        let entry = test_entry(org_id, Uuid::new_v4(), now);
        let payment = test_payment(org_id, fee.id, Uuid::new_v4(), entry.id, now);
        let mut paid_fee = fee.clone();
        paid_fee.apply_payment(payment.amount);
        repo.save_payment_posting(&ctx, &payment, &entry, &[(fee.clone(), paid_fee.clone())])
            .await
            .unwrap();

        repo.delete_payment_posting(&ctx, &payment, &[(paid_fee, fee.clone())])
            .await
            .unwrap();
        let stored = StudentFeeRepository::find_by_id(&repo, fee.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stored.balance_due, fee.balance_due);
        assert!(
            PaymentEntity::find_by_id(payment.id)
                .one(&db)
                .await
                .unwrap()
                .is_none()
        );
        assert!(
            JournalEntryEntity::find_by_id(entry.id)
                .one(&db)
                .await
                .unwrap()
                .is_none()
        );
        let audit = crate::models::audit_event::Entity::find()
            .filter(crate::models::audit_event::Column::EntityId.eq(payment.id))
            .all(&db)
            .await
            .unwrap();
        assert!(audit.iter().any(|event| event.action == "payment.deleted"));
    }

    #[tokio::test]
    async fn cancelling_fee_preserves_reversal_and_audit_together() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db: db.clone() };
        let now = Utc::now();
        let org_id = Uuid::new_v4();
        register_test_org(&db, org_id).await;
        let ctx = test_context(org_id);
        let fee = test_fee(org_id, now);
        let mut invoice = test_entry(org_id, Uuid::new_v4(), now);
        invoice.source_type = "student_fee_invoice".into();
        invoice.source_id = Some(fee.id);
        repo.save_fee_invoice(&ctx, &fee, &invoice).await.unwrap();

        let mut cancelled = fee.clone();
        cancelled.status = FeeStatus::Cancelled;
        cancelled.balance_due = Decimal::ZERO;
        cancelled.updated_at = now;
        let mut reversal = test_entry(org_id, Uuid::new_v4(), now);
        reversal.source_type = "journal_reversal".into();
        reversal.source_id = Some(invoice.id);
        repo.save_fee_cancellation(
            &ctx,
            &fee,
            &cancelled,
            &reversal,
            Some(invoice.id),
            "cancelled",
        )
        .await
        .unwrap();

        let stored = StudentFeeRepository::find_by_id(&repo, fee.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(stored.status, FeeStatus::Cancelled);
        assert_eq!(
            JournalEntryEntity::find_by_id(invoice.id)
                .one(&db)
                .await
                .unwrap()
                .unwrap()
                .is_reversed,
            Some(true)
        );
        assert!(
            JournalEntryEntity::find_by_id(reversal.id)
                .one(&db)
                .await
                .unwrap()
                .is_some()
        );
        let actions = crate::models::audit_event::Entity::find()
            .all(&db)
            .await
            .unwrap()
            .into_iter()
            .map(|event| event.action)
            .collect::<Vec<_>>();
        assert!(actions.contains(&"student_fee.cancelled".to_string()));
        assert!(actions.contains(&"journal_entry.reversed".to_string()));
    }

    #[tokio::test]
    async fn deleting_unpaid_fee_requires_audit_in_same_transaction() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        create_payment_tables(&db).await;
        let repo = FinanceRepoImpl { db: db.clone() };
        let now = Utc::now();
        let org_id = Uuid::new_v4();
        register_test_org(&db, org_id).await;
        let ctx = test_context(org_id);
        let fee = test_fee(org_id, now);
        let second = test_fee(org_id, now);
        insert_test_fee(&repo, &fee).await;
        insert_test_fee(&repo, &second).await;

        repo.delete_fee_posting(&ctx, &fee).await.unwrap();
        let audit = crate::models::audit_event::Entity::find()
            .one(&db)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(audit.action, "student_fee.deleted");
        db.execute(Statement::from_string(
            db.get_database_backend(),
            "DROP TABLE audit_events",
        ))
        .await
        .unwrap();
        assert!(repo.delete_fee_posting(&ctx, &second).await.is_err());
        assert!(
            StudentFeeRepository::find_by_id(&repo, second.id)
                .await
                .unwrap()
                .is_some()
        );
    }
}
