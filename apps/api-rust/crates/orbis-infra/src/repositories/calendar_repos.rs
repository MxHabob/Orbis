use async_trait::async_trait;
use chrono::Utc;
use orbis_app::context::RequestContext;
use orbis_app::ports::repositories::{
    AcademicCalendarRepository, AcademicPeriodRepository, PeriodTypeRepository,
};
use orbis_domain::entities::academic_calendar::AcademicCalendar as DomainYear;
use orbis_domain::entities::academic_period::AcademicPeriod as DomainPeriod;
use orbis_domain::entities::period_type::PeriodType as DomainTemplate;
use orbis_domain::errors::DomainError;
use orbis_domain::events::DomainEvent;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
    Set, SqlErr, TransactionTrait,
};
use uuid::Uuid;

use crate::models::{
    academic_calendar::{self, Entity as YearEntity},
    academic_period::{self, Entity as PeriodEntity},
    period_type::{self, Entity as TemplateEntity},
};

pub struct CalendarRepoImpl {
    pub db: DatabaseConnection,
}

#[async_trait]
impl AcademicCalendarRepository for CalendarRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainYear>, DomainError> {
        let model = YearEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(|m| DomainYear {
            id: m.id,
            org_id: m.org_id,
            code: m.code,
            name: m.name,
            name_ar: m.name_ar,
            start_date: m.start_date,
            end_date: m.end_date,
            starts_at: Some(m.start_date),
            ends_at: Some(m.end_date),
            hijri_start: m.hijri_start,
            hijri_end: m.hijri_end,
            status: m.status.as_str().into(),
            is_locked: m.is_locked,
            locked_at: m.locked_at,
            locked_by: m.locked_by,
            lock_reason: m.lock_reason,
            current_period_id: m.current_period_id,
            closing_entry_id: m.closing_entry_id,
            archived_at: m.archived_at,
            archived_by: m.archived_by,
            notes: m.notes,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }))
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DomainYear>, DomainError> {
        let models = YearEntity::find()
            .filter(academic_calendar::Column::OrgId.eq(org_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(|m| DomainYear {
                id: m.id,
                org_id: m.org_id,
                code: m.code,
                name: m.name,
                name_ar: m.name_ar,
                start_date: m.start_date,
                end_date: m.end_date,
                starts_at: Some(m.start_date),
                ends_at: Some(m.end_date),
                hijri_start: m.hijri_start,
                hijri_end: m.hijri_end,
                status: m.status.as_str().into(),
                is_locked: m.is_locked,
                locked_at: m.locked_at,
                locked_by: m.locked_by,
                lock_reason: m.lock_reason,
                current_period_id: m.current_period_id,
                closing_entry_id: m.closing_entry_id,
                archived_at: m.archived_at,
                archived_by: m.archived_by,
                notes: m.notes,
                created_at: m.created_at,
                updated_at: m.updated_at,
            })
            .collect())
    }

    async fn find_current(&self, org_id: Uuid) -> Result<Option<DomainYear>, DomainError> {
        let model = YearEntity::find()
            .filter(academic_calendar::Column::OrgId.eq(org_id))
            .filter(academic_calendar::Column::Status.eq("active"))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(|m| DomainYear {
            id: m.id,
            org_id: m.org_id,
            code: m.code,
            name: m.name,
            name_ar: m.name_ar,
            start_date: m.start_date,
            end_date: m.end_date,
            starts_at: Some(m.start_date),
            ends_at: Some(m.end_date),
            hijri_start: m.hijri_start,
            hijri_end: m.hijri_end,
            status: m.status.as_str().into(),
            is_locked: m.is_locked,
            locked_at: m.locked_at,
            locked_by: m.locked_by,
            lock_reason: m.lock_reason,
            current_period_id: m.current_period_id,
            closing_entry_id: m.closing_entry_id,
            archived_at: m.archived_at,
            archived_by: m.archived_by,
            notes: m.notes,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }))
    }

    async fn save(&self, ctx: &RequestContext, year: &DomainYear) -> Result<(), DomainError> {
        if year.org_id != ctx.tenant_id {
            return Err(DomainError::NotFound("Academic calendar not found".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let mut active = academic_calendar::ActiveModel {
            id: Set(year.id),
            org_id: Set(year.org_id),
            code: Set(year.code.clone()),
            name: Set(year.name.clone()),
            name_ar: Set(year.name_ar.clone()),
            start_date: Set(year.start_date),
            end_date: Set(year.end_date),
            hijri_start: Set(year.hijri_start.clone()),
            hijri_end: Set(year.hijri_end.clone()),
            status: Set(year.status.to_string()),
            is_locked: Set(year.is_locked),
            locked_at: Set(year.locked_at),
            locked_by: Set(year.locked_by),
            lock_reason: Set(year.lock_reason.clone()),
            current_period_id: Set(year.current_period_id),
            closing_entry_id: Set(year.closing_entry_id),
            archived_at: Set(year.archived_at),
            archived_by: Set(year.archived_by),
            notes: Set(year.notes.clone()),
            metadata: Set(None),
            created_at: Set(year.created_at),
            updated_at: Set(year.updated_at),
        };

        let existing = YearEntity::find_by_id(year.id)
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let event = if let Some(previous) = existing {
            if previous.org_id != ctx.tenant_id {
                return Err(DomainError::NotFound("Academic calendar not found".into()));
            }
            active.metadata = Set(previous.metadata);
            active
                .update(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::AcademicCalendarUpdated {
                year_id: year.id,
                org_id: year.org_id,
                timestamp: year.updated_at,
            }
        } else {
            active
                .insert(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::AcademicCalendarCreated {
                year_id: year.id,
                org_id: year.org_id,
                timestamp: year.created_at,
            }
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            year.org_id,
            "academic_calendar",
            Some(year.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn delete(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let year = YearEntity::find_by_id(id)
            .filter(academic_calendar::Column::OrgId.eq(ctx.tenant_id))
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Academic calendar not found".into()))?;
        if PeriodEntity::find()
            .filter(academic_period::Column::CalendarId.eq(id))
            .count(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            > 0
        {
            return Err(DomainError::Validation(
                "Cannot delete a calendar with periods".into(),
            ));
        }
        let deleted = YearEntity::delete_many()
            .filter(academic_calendar::Column::Id.eq(id))
            .filter(academic_calendar::Column::OrgId.eq(ctx.tenant_id))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if deleted.rows_affected != 1 {
            return Err(DomainError::NotFound("Academic calendar not found".into()));
        }
        let event = DomainEvent::AcademicCalendarDeleted {
            year_id: id,
            org_id: year.org_id,
            timestamp: Utc::now(),
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            year.org_id,
            "academic_calendar",
            Some(id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }
}

use orbis_domain::entities::academic_period::{AcademicPeriodState, PeriodKind, PeriodType};

fn str_to_period_state(s: &str) -> AcademicPeriodState {
    match s {
        "planning" => AcademicPeriodState::Planning,
        "enrollment_open" => AcademicPeriodState::EnrollmentOpen,
        "active_teaching" => AcademicPeriodState::ActiveTeaching,
        "final_exams" => AcademicPeriodState::FinalExams,
        "grade_submission" => AcademicPeriodState::GradeSubmission,
        "archived" => AcademicPeriodState::Archived,
        _ => AcademicPeriodState::Closed,
    }
}

fn map_period_model_to_domain(m: academic_period::Model) -> DomainPeriod {
    let period_type = m
        .metadata
        .as_ref()
        .and_then(|meta| {
            meta.get("period_type")
                .and_then(|v| v.as_str())
                .map(PeriodType::from_str)
        })
        .unwrap_or_else(|| {
            if m.parent_id.is_none() {
                PeriodType::Semester
            } else {
                PeriodType::Month
            }
        });

    let mut period = DomainPeriod {
        id: m.id,
        org_id: m.org_id,
        year_id: m.calendar_id,
        parent_id: m.parent_id,
        name: m.name,
        name_ar: m.name_ar,
        code: m.code,
        period_type,
        period_kind: PeriodKind::from_str(&m.period_kind),
        state: str_to_period_state(&m.status),
        start_date: m.start_date.unwrap_or(m.created_at),
        end_date: m.end_date.unwrap_or(m.created_at),
        hijri_start: m.hijri_start,
        hijri_end: m.hijri_end,
        enrollment_starts_at: m.enrollment_starts_at,
        enrollment_ends_at: m.enrollment_ends_at,
        is_enrollment_open: m.is_enrollment_open,
        grade_entry_starts_at: m.grade_entry_starts_at,
        grade_entry_ends_at: m.grade_entry_ends_at,
        is_grade_entry_open: m.is_grade_entry_open,
        exam_starts_at: m.exam_starts_at,
        exam_ends_at: m.exam_ends_at,
        is_locked: m.is_locked,
        locked_at: m.locked_at,
        locked_by: m.locked_by,
        sort_order: m.sort_order,
        metadata: m.metadata,
        created_at: m.created_at,
        updated_at: m.updated_at,
    };
    if let Some(scheme_id) = m.assessment_scheme_id {
        period.set_assessment_scheme_id(Some(scheme_id));
    }
    period
}

#[async_trait]
impl AcademicPeriodRepository for CalendarRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainPeriod>, DomainError> {
        let model = PeriodEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_period_model_to_domain))
    }

    async fn find_by_year(&self, year_id: Uuid) -> Result<Vec<DomainPeriod>, DomainError> {
        let models = PeriodEntity::find()
            .filter(academic_period::Column::CalendarId.eq(year_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(map_period_model_to_domain).collect())
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DomainPeriod>, DomainError> {
        let models = PeriodEntity::find()
            .filter(academic_period::Column::OrgId.eq(org_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(map_period_model_to_domain).collect())
    }

    async fn find_current(&self, org_id: Uuid) -> Result<Option<DomainPeriod>, DomainError> {
        let model = PeriodEntity::find()
            .filter(academic_period::Column::OrgId.eq(org_id))
            .filter(
                academic_period::Column::Status
                    .eq("active")
                    .or(academic_period::Column::Status.eq("open")),
            )
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_period_model_to_domain))
    }

    async fn save(&self, ctx: &RequestContext, period: &DomainPeriod) -> Result<(), DomainError> {
        if period.org_id != ctx.tenant_id {
            return Err(DomainError::NotFound("Academic period not found".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        YearEntity::find_by_id(period.year_id)
            .filter(academic_calendar::Column::OrgId.eq(ctx.tenant_id))
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Academic calendar not found".into()))?;
        if let Some(parent_id) = period.parent_id {
            if parent_id == period.id {
                return Err(DomainError::Validation(
                    "Academic period cannot parent itself".into(),
                ));
            }
            PeriodEntity::find_by_id(parent_id)
                .filter(academic_period::Column::OrgId.eq(ctx.tenant_id))
                .filter(academic_period::Column::CalendarId.eq(period.year_id))
                .one(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?
                .ok_or_else(|| DomainError::NotFound("Parent academic period not found".into()))?;
        }
        let type_code = period.period_type.to_string();
        let period_type_id = if let Some(existing) = TemplateEntity::find()
            .filter(period_type::Column::OrgId.eq(period.org_id))
            .filter(period_type::Column::Code.eq(&type_code))
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
        {
            existing.id
        } else {
            let new_id = Uuid::new_v4();
            let (name, name_ar, sort_order) = match period.period_type {
                PeriodType::Annual => ("Annual", Some("سنوي".to_string()), 0),
                PeriodType::Semester => ("Semester", Some("فصل دراسي".to_string()), 1),
                PeriodType::Trimester => ("Trimester", Some("فصل دراسي ثلثي".to_string()), 2),
                PeriodType::Quarter => ("Quarter", Some("ربع سنوي".to_string()), 3),
                PeriodType::Month => ("Month", Some("شهر".to_string()), 4),
                PeriodType::Module => ("Module", Some("وحدة دراسية".to_string()), 5),
                PeriodType::Block => ("Block", Some("كتلة دراسية".to_string()), 6),
                PeriodType::Custom => ("Custom", Some("مخصص".to_string()), 7),
            };
            let now = chrono::Utc::now();
            let new_type = period_type::ActiveModel {
                id: Set(new_id),
                org_id: Set(period.org_id),
                code: Set(type_code.clone()),
                name: Set(name.to_string()),
                name_ar: Set(name_ar),
                sort_order: Set(sort_order),
                created_at: Set(now),
                updated_at: Set(now),
            };
            new_type
                .insert(&txn)
                .await
                .map_err(|error| match error.sql_err() {
                    Some(SqlErr::UniqueConstraintViolation(_)) => DomainError::ConcurrencyConflict(
                        "Period type was created concurrently; retry the request".into(),
                    ),
                    _ => DomainError::Internal(error.to_string()),
                })?;
            new_id
        };

        let mut metadata = period
            .metadata
            .clone()
            .unwrap_or_else(|| serde_json::json!({}));
        if let serde_json::Value::Object(ref mut map) = metadata {
            map.insert(
                "period_type".to_string(),
                serde_json::Value::String(period.period_type.to_string()),
            );
        }

        let active = academic_period::ActiveModel {
            id: Set(period.id),
            org_id: Set(period.org_id),
            calendar_id: Set(period.year_id),
            parent_id: Set(period.parent_id),
            period_type_id: Set(period_type_id),
            name: Set(period.name.clone()),
            name_ar: Set(period.name_ar.clone()),
            code: Set(period.code.clone()),
            period_kind: Set(period.period_kind.to_string()),
            start_date: Set(Some(period.start_date)),
            end_date: Set(Some(period.end_date)),
            hijri_start: Set(period.hijri_start.clone()),
            hijri_end: Set(period.hijri_end.clone()),
            enrollment_starts_at: Set(period.enrollment_starts_at),
            enrollment_ends_at: Set(period.enrollment_ends_at),
            is_enrollment_open: Set(period.is_enrollment_open),
            grade_entry_starts_at: Set(period.grade_entry_starts_at),
            grade_entry_ends_at: Set(period.grade_entry_ends_at),
            is_grade_entry_open: Set(period.is_grade_entry_open),
            exam_starts_at: Set(period.exam_starts_at),
            exam_ends_at: Set(period.exam_ends_at),
            status: Set(period.state.to_string()),
            is_locked: Set(period.is_locked),
            locked_at: Set(period.locked_at),
            locked_by: Set(period.locked_by),
            sort_order: Set(period.sort_order),
            assessment_scheme_id: Set(period.assessment_scheme_id()),
            metadata: Set(Some(metadata)),
            created_at: Set(period.created_at),
            updated_at: Set(period.updated_at),
        };

        let existing = PeriodEntity::find_by_id(period.id)
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let event = if let Some(previous) = existing {
            if previous.org_id != ctx.tenant_id || previous.calendar_id != period.year_id {
                return Err(DomainError::NotFound("Academic period not found".into()));
            }
            active
                .update(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            if previous.status != period.state.to_string() {
                DomainEvent::AcademicPeriodStateChanged {
                    period_id: period.id,
                    org_id: period.org_id,
                    new_state: period.state.to_string(),
                    timestamp: period.updated_at,
                }
            } else {
                DomainEvent::AcademicPeriodUpdated {
                    period_id: period.id,
                    org_id: period.org_id,
                    timestamp: period.updated_at,
                }
            }
        } else {
            active
                .insert(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::AcademicPeriodCreated {
                period_id: period.id,
                year_id: period.year_id,
                org_id: period.org_id,
                timestamp: period.created_at,
            }
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            period.org_id,
            "academic_period",
            Some(period.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn delete(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let period = PeriodEntity::find_by_id(id)
            .filter(academic_period::Column::OrgId.eq(ctx.tenant_id))
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Academic period not found".into()))?;
        if PeriodEntity::find()
            .filter(academic_period::Column::ParentId.eq(id))
            .count(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            > 0
        {
            return Err(DomainError::Validation(
                "Cannot delete a period with child periods".into(),
            ));
        }
        let deleted = PeriodEntity::delete_many()
            .filter(academic_period::Column::Id.eq(id))
            .filter(academic_period::Column::OrgId.eq(ctx.tenant_id))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if deleted.rows_affected != 1 {
            return Err(DomainError::NotFound("Academic period not found".into()));
        }
        let event = DomainEvent::AcademicPeriodDeleted {
            period_id: id,
            org_id: period.org_id,
            timestamp: Utc::now(),
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            period.org_id,
            "academic_period",
            Some(id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }
}

#[async_trait]
impl PeriodTypeRepository for CalendarRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainTemplate>, DomainError> {
        let model = TemplateEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(|m| DomainTemplate {
            id: m.id,
            org_id: m.org_id,
            code: m.code,
            name: m.name,
            name_ar: m.name_ar,
            sort_order: m.sort_order,
        }))
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DomainTemplate>, DomainError> {
        let models = TemplateEntity::find()
            .filter(period_type::Column::OrgId.eq(org_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(|m| DomainTemplate {
                id: m.id,
                org_id: m.org_id,
                code: m.code,
                name: m.name,
                name_ar: m.name_ar,
                sort_order: m.sort_order,
            })
            .collect())
    }
}

#[cfg(test)]
mod calendar_audit_tests {
    use super::*;
    use chrono::{Duration, Utc};
    use orbis_domain::entities::academic_calendar::AcademicCalendarStatus;
    use sea_orm::{ConnectionTrait, Database, PaginatorTrait, Schema};

    #[tokio::test]
    async fn calendar_period_and_reference_type_roll_back_with_audit_failure() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        for table in [
            schema.create_table_from_entity(YearEntity).to_owned(),
            schema.create_table_from_entity(PeriodEntity).to_owned(),
            schema.create_table_from_entity(TemplateEntity).to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .to_owned(),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        db.execute(sea_orm::Statement::from_string(
            backend,
            "CREATE TABLE organizations (id TEXT PRIMARY KEY)",
        ))
        .await
        .unwrap();
        let repo = CalendarRepoImpl { db };
        let org_id = Uuid::new_v4();
        repo.db
            .execute(sea_orm::Statement::from_sql_and_values(
                backend,
                "INSERT INTO organizations (id) VALUES (?)",
                [org_id.into()],
            ))
            .await
            .unwrap();
        let ctx = RequestContext {
            tenant_id: org_id,
            actor: orbis_domain::iam::actor::Actor::System,
            request_id: "calendar-audit-test".into(),
            source: orbis_app::context::ActionSource::System,
            org_unit_path: None,
        };
        let now = Utc::now();
        let year = DomainYear {
            id: Uuid::new_v4(),
            org_id,
            code: None,
            name: "Year".into(),
            name_ar: None,
            start_date: now,
            end_date: now + Duration::days(365),
            starts_at: Some(now),
            ends_at: Some(now + Duration::days(365)),
            hijri_start: None,
            hijri_end: None,
            status: AcademicCalendarStatus::Active,
            is_locked: false,
            locked_at: None,
            locked_by: None,
            lock_reason: None,
            current_period_id: None,
            closing_entry_id: None,
            archived_at: None,
            archived_by: None,
            notes: None,
            created_at: now,
            updated_at: now,
        };
        AcademicCalendarRepository::save(&repo, &ctx, &year)
            .await
            .unwrap();
        let period = DomainPeriod {
            id: Uuid::new_v4(),
            org_id,
            year_id: year.id,
            parent_id: None,
            name: "Term".into(),
            name_ar: None,
            code: None,
            period_type: PeriodType::Semester,
            period_kind: PeriodKind::Teaching,
            state: AcademicPeriodState::Planning,
            start_date: now,
            end_date: now + Duration::days(90),
            hijri_start: None,
            hijri_end: None,
            enrollment_starts_at: None,
            enrollment_ends_at: None,
            is_enrollment_open: false,
            grade_entry_starts_at: None,
            grade_entry_ends_at: None,
            is_grade_entry_open: false,
            exam_starts_at: None,
            exam_ends_at: None,
            is_locked: false,
            locked_at: None,
            locked_by: None,
            sort_order: None,
            metadata: None,
            created_at: now,
            updated_at: now,
        };
        AcademicPeriodRepository::save(&repo, &ctx, &period)
            .await
            .unwrap();
        assert_eq!(TemplateEntity::find().count(&repo.db).await.unwrap(), 1);
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .count(&repo.db)
                .await
                .unwrap(),
            2
        );
        let mut transitioned = period.clone();
        transitioned.state = AcademicPeriodState::ActiveTeaching;
        transitioned.updated_at = now + Duration::seconds(1);
        AcademicPeriodRepository::save(&repo, &ctx, &transitioned)
            .await
            .unwrap();
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .filter(
                    crate::models::audit_event::Column::Action.eq("academic_period.state_changed")
                )
                .count(&repo.db)
                .await
                .unwrap(),
            1
        );
        let foreign_ctx = RequestContext {
            tenant_id: Uuid::new_v4(),
            ..ctx.clone()
        };
        assert!(
            AcademicCalendarRepository::save(&repo, &foreign_ctx, &year)
                .await
                .is_err()
        );
        assert!(
            AcademicPeriodRepository::save(&repo, &foreign_ctx, &period)
                .await
                .is_err()
        );
        let mut empty_year = year.clone();
        empty_year.id = Uuid::new_v4();
        AcademicCalendarRepository::save(&repo, &ctx, &empty_year)
            .await
            .unwrap();
        repo.db
            .execute(sea_orm::Statement::from_string(
                backend,
                "DROP TABLE audit_events",
            ))
            .await
            .unwrap();
        let mut updated_year = year.clone();
        updated_year.name = "Changed".into();
        assert!(
            AcademicCalendarRepository::save(&repo, &ctx, &updated_year)
                .await
                .is_err()
        );
        assert_eq!(
            AcademicCalendarRepository::find_by_id(&repo, year.id)
                .await
                .unwrap()
                .unwrap()
                .name,
            "Year"
        );
        assert!(
            AcademicCalendarRepository::delete(&repo, &ctx, empty_year.id)
                .await
                .is_err()
        );
        assert!(
            AcademicCalendarRepository::find_by_id(&repo, empty_year.id)
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            AcademicPeriodRepository::delete(&repo, &ctx, period.id)
                .await
                .is_err()
        );
        assert!(
            AcademicPeriodRepository::find_by_id(&repo, period.id)
                .await
                .unwrap()
                .is_some()
        );
        let mut new_period = period.clone();
        new_period.id = Uuid::new_v4();
        new_period.parent_id = Some(period.id);
        new_period.period_type = PeriodType::Month;
        assert!(
            AcademicPeriodRepository::save(&repo, &ctx, &new_period)
                .await
                .is_err()
        );
        assert!(
            AcademicPeriodRepository::find_by_id(&repo, new_period.id)
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(TemplateEntity::find().count(&repo.db).await.unwrap(), 1);
    }
}
