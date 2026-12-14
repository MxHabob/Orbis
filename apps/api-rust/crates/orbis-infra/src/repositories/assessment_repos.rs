use async_trait::async_trait;
use chrono::Utc;
use orbis_app::context::RequestContext;
use orbis_app::ports::repositories::{
    AssessmentSchemeRepository, AttendanceRepository, BehaviorRecordRepository, GradeRepository,
};
use orbis_domain::entities::assessment_scheme::AssessmentScheme as DomainAssessmentScheme;
use orbis_domain::entities::attendance::Attendance as DomainAttendance;
use orbis_domain::entities::behavior_record::BehaviorRecord as DomainBehaviorRecord;
use orbis_domain::entities::grade::Grade as DomainGrade;
use orbis_domain::errors::DomainError;
use orbis_domain::events::DomainEvent;
use sea_orm::sea_query::{Expr, OnConflict};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, JoinType,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, RelationTrait, Set, Statement,
    TransactionTrait,
};
use uuid::Uuid;

use crate::models::{
    assessment_scheme::{self, Entity as AssessmentSchemeEntity},
    attendance::{self, Entity as AttendanceEntity},
    behavior_record::{self, Entity as BehaviorRecordEntity},
    grade::{self, Entity as GradeEntity},
    section::{self, Entity as SectionEntity},
    section_subject,
    student::{self, Entity as StudentEntity},
    subject,
};

fn grade_model_flags(model: &grade::Model) -> serde_json::Value {
    serde_json::json!({
        "is_final": model.is_final.unwrap_or(false),
        "is_excused": model.is_excused,
        "is_exempt": model.is_exempt.unwrap_or(false),
        "is_absent": model.is_absent,
        "is_deprived": model.is_deprived,
        "max_score": model.max_score,
        "component_code": model.component_code.as_deref().map(str::trim).filter(|code| !code.is_empty()),
        "component_type": model.component_type,
        "component_id": model.component_id,
        "notes": model.notes,
        "change_reason": model.change_reason,
    })
}

fn grade_domain_flags(grade: &DomainGrade) -> serde_json::Value {
    serde_json::json!({
        "is_final": grade.is_final,
        "is_excused": grade.is_excused,
        "is_exempt": grade.is_exempt,
        "is_absent": grade.is_absent,
        "is_deprived": grade.is_deprived,
        "max_score": grade.max_score,
        "component_code": grade.component_code.as_deref().map(str::trim).filter(|code| !code.is_empty()),
        "component_type": grade.component_type,
        "component_id": grade.component_id,
        "notes": grade.notes,
        "change_reason": grade.change_reason,
    })
}

fn component_type_name(
    kind: Option<orbis_domain::entities::assessment_scheme::AssessmentComponentKind>,
) -> Option<String> {
    kind.and_then(|kind| serde_json::to_value(kind).ok())
        .and_then(|value| value.as_str().map(str::to_owned))
}

fn grade_changed(old: &grade::Model, new: &DomainGrade) -> bool {
    old.score != new.score
        || old.max_score.unwrap_or_default() != new.max_score
        || old.is_final.unwrap_or(false) != new.is_final
        || old.is_excused != new.is_excused
        || old.is_exempt.unwrap_or(false) != new.is_exempt
        || old.is_absent != new.is_absent
        || old.is_deprived != new.is_deprived
        || old.component_code != new.component_code
        || old.component_type != component_type_name(new.component_type)
        || old.component_id != new.component_id
        || old.enrollment_id != new.enrollment_id
        || old.notes != new.notes
        || old.change_reason != new.change_reason
}

fn grade_natural_key(grade: &DomainGrade) -> (Uuid, Uuid, Uuid, Uuid, String) {
    let component = grade
        .component_code
        .as_deref()
        .map(str::trim)
        .filter(|code| !code.is_empty())
        .map(|code| format!("code:{code}"))
        .or_else(|| grade.component_id.map(|id| format!("legacy:{id}")))
        .unwrap_or_else(|| "subject".into());
    (
        grade.org_id,
        grade.student_id,
        grade.period_id,
        grade.section_subject_id,
        component,
    )
}

fn grade_model_natural_key(model: &grade::Model) -> (Uuid, Uuid, Uuid, Uuid, String) {
    let component = model
        .component_code
        .as_deref()
        .map(str::trim)
        .filter(|code| !code.is_empty())
        .map(|code| format!("code:{code}"))
        .or_else(|| model.component_id.map(|id| format!("legacy:{id}")))
        .unwrap_or_else(|| "subject".into());
    (
        model.org_id,
        model.student_id,
        model.period_id.unwrap_or(Uuid::nil()),
        model.section_subject_id,
        component,
    )
}

fn grade_active_model(grade: &DomainGrade) -> grade::ActiveModel {
    grade::ActiveModel {
        id: Set(grade.id),
        org_id: Set(grade.org_id),
        period_id: Set(Some(grade.period_id)),
        student_id: Set(grade.student_id),
        enrollment_id: Set(grade.enrollment_id),
        section_subject_id: Set(grade.section_subject_id),
        component_code: Set(grade
            .component_code
            .as_deref()
            .map(str::trim)
            .filter(|code| !code.is_empty())
            .map(str::to_owned)),
        component_type: Set(component_type_name(grade.component_type)),
        component_id: Set(grade.component_id),
        score: Set(grade.score),
        max_score: Set(Some(grade.max_score)),
        weight: Set(grade.weight),
        letter_grade: Set(grade.letter_grade.clone()),
        is_final: Set(Some(grade.is_final)),
        is_excused: Set(grade.is_excused),
        is_exempt: Set(Some(grade.is_exempt)),
        is_absent: Set(grade.is_absent),
        is_deprived: Set(grade.is_deprived),
        change_reason: Set(grade.change_reason.clone()),
        recorded_by: Set(grade.recorded_by),
        updated_by: Set(grade.updated_by),
        notes: Set(grade.notes.clone()),
        exam_session_id: Set(grade.exam_session_id),
        exam_schedule_id: Set(grade.exam_schedule_id),
        secret_number_id: Set(grade.secret_number_id),
        created_at: Set(grade.created_at),
        updated_at: Set(grade.updated_at),
    }
}

fn grade_natural_key_conflict(grade: &DomainGrade) -> OnConflict {
    let (mut conflict, predicate) = if grade
        .component_code
        .as_deref()
        .is_some_and(|code| !code.trim().is_empty())
    {
        (
            OnConflict::columns([
                grade::Column::OrgId,
                grade::Column::StudentId,
                grade::Column::PeriodId,
                grade::Column::SectionSubjectId,
                grade::Column::ComponentCode,
            ]),
            Expr::col(grade::Column::ComponentCode).is_not_null(),
        )
    } else if grade.component_id.is_some() {
        (
            OnConflict::columns([
                grade::Column::OrgId,
                grade::Column::StudentId,
                grade::Column::PeriodId,
                grade::Column::SectionSubjectId,
                grade::Column::ComponentId,
            ]),
            Expr::col(grade::Column::ComponentId)
                .is_not_null()
                .and(Expr::col(grade::Column::ComponentCode).is_null()),
        )
    } else {
        (
            OnConflict::columns([
                grade::Column::OrgId,
                grade::Column::StudentId,
                grade::Column::PeriodId,
                grade::Column::SectionSubjectId,
            ]),
            Expr::col(grade::Column::ComponentId)
                .is_null()
                .and(Expr::col(grade::Column::ComponentCode).is_null()),
        )
    };
    conflict.target_and_where(predicate);
    conflict
        .update_columns([
            grade::Column::OrgId,
            grade::Column::PeriodId,
            grade::Column::StudentId,
            grade::Column::EnrollmentId,
            grade::Column::SectionSubjectId,
            grade::Column::ComponentCode,
            grade::Column::ComponentType,
            grade::Column::ComponentId,
            grade::Column::Score,
            grade::Column::MaxScore,
            grade::Column::Weight,
            grade::Column::LetterGrade,
            grade::Column::IsFinal,
            grade::Column::IsExcused,
            grade::Column::IsExempt,
            grade::Column::IsAbsent,
            grade::Column::IsDeprived,
            grade::Column::ChangeReason,
            grade::Column::UpdatedBy,
            grade::Column::Notes,
            grade::Column::UpdatedAt,
        ])
        .to_owned()
}

async fn latest_grade_audit_state<C: ConnectionTrait>(
    connection: &C,
    org_id: Uuid,
    grade_id: Uuid,
) -> Result<Option<(Option<rust_decimal::Decimal>, Option<serde_json::Value>)>, DomainError> {
    let row = connection
        .query_one(Statement::from_sql_and_values(
            connection.get_database_backend(),
            "SELECT changes \
             FROM audit_events WHERE org_id = $1 AND entity_type = 'grade' AND entity_id = $2 AND source = 'assessment' \
             ORDER BY created_at DESC, id DESC LIMIT 1",
            vec![org_id.into(), grade_id.into()],
        ))
        .await
        .map_err(|error| DomainError::Internal(error.to_string()))?;
    row.map(|row| {
        let changes = row
            .try_get::<Option<serde_json::Value>>("", "changes")
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let score = changes
            .as_ref()
            .and_then(|value| value.get("score"))
            .and_then(|value| value.get("new"))
            .and_then(|value| match value {
                serde_json::Value::Number(num) => num.to_string().parse().ok(),
                serde_json::Value::String(text) if !text.trim().is_empty() => {
                    text.trim().parse().ok()
                }
                _ => None,
            });
        let flags = changes
            .as_ref()
            .and_then(|value| value.get("flags"))
            .and_then(|value| value.get("new"))
            .filter(|value| !value.is_null())
            .cloned();
        Ok((score, flags))
    })
    .transpose()
}

async fn insert_grade_audit<C: ConnectionTrait>(
    connection: &C,
    org_id: Uuid,
    grade_id: Uuid,
    student_id: Uuid,
    period_id: Uuid,
    section_subject_id: Uuid,
    action: &str,
    old_score: Option<rust_decimal::Decimal>,
    new_score: Option<rust_decimal::Decimal>,
    old_flags: Option<serde_json::Value>,
    new_flags: Option<serde_json::Value>,
    reason: Option<String>,
    actor_id: Option<Uuid>,
) -> Result<(), DomainError> {
    let action = match action {
        "created" => "grade.created",
        "updated" => "grade.updated",
        "deleted" => "grade.deleted",
        _ => "grade.changed",
    };
    insert_grade_audit_batch(
        connection,
        &[GradeAuditEntry {
            org_id,
            grade_id,
            student_id,
            period_id,
            section_subject_id,
            action,
            old_score,
            new_score,
            old_flags,
            new_flags,
            reason,
            actor_id,
        }],
    )
    .await
}

struct GradeAuditEntry {
    org_id: Uuid,
    grade_id: Uuid,
    student_id: Uuid,
    period_id: Uuid,
    section_subject_id: Uuid,
    action: &'static str,
    old_score: Option<rust_decimal::Decimal>,
    new_score: Option<rust_decimal::Decimal>,
    old_flags: Option<serde_json::Value>,
    new_flags: Option<serde_json::Value>,
    reason: Option<String>,
    actor_id: Option<Uuid>,
}

async fn insert_grade_audit_batch<C: ConnectionTrait>(
    connection: &C,
    entries: &[GradeAuditEntry],
) -> Result<(), DomainError> {
    for chunk in entries.chunks(40) {
        let mut sql = String::from(
            "INSERT INTO audit_events (id, org_id, actor_id, actor_type, action, entity_type, entity_id, source, changes, metadata, created_at) VALUES ",
        );
        let mut values = Vec::with_capacity(chunk.len() * 9);
        for (row_index, entry) in chunk.iter().enumerate() {
            if row_index > 0 {
                sql.push(',');
            }
            let first_parameter = row_index * 9 + 1;
            sql.push_str(&format!(
                "(${},${},${},${},${},'grade',${},'assessment',${},${},${})",
                first_parameter,
                first_parameter + 1,
                first_parameter + 2,
                first_parameter + 3,
                first_parameter + 4,
                first_parameter + 5,
                first_parameter + 6,
                first_parameter + 7,
                first_parameter + 8,
            ));
            let action = match entry.action {
                "created" => "grade.created",
                "updated" => "grade.updated",
                "deleted" => "grade.deleted",
                other => other,
            };
            let actor_type = if entry.actor_id.is_some() {
                "user"
            } else {
                "system"
            };
            let changes = serde_json::json!({
                "score": {
                    "old": entry.old_score,
                    "new": entry.new_score,
                },
                "flags": {
                    "old": entry.old_flags,
                    "new": entry.new_flags,
                },
            });
            let metadata = serde_json::json!({
                "reason": entry.reason,
                "student_id": entry.student_id.to_string(),
                "period_id": entry.period_id.to_string(),
                "section_subject_id": entry.section_subject_id.to_string(),
            });
            values.extend([
                Uuid::new_v4().into(),
                entry.org_id.into(),
                entry.actor_id.into(),
                actor_type.into(),
                action.to_owned().into(),
                entry.grade_id.into(),
                changes.into(),
                metadata.into(),
                Utc::now().into(),
            ]);
        }
        connection
            .execute(Statement::from_sql_and_values(
                connection.get_database_backend(),
                sql,
                values,
            ))
            .await
            .map_err(|error| {
                DomainError::Internal(format!("Failed to write audit event batch: {error}"))
            })?;
    }
    Ok(())
}

fn order_grades_by_subject(query: sea_orm::Select<GradeEntity>) -> sea_orm::Select<GradeEntity> {
    query
        .join(JoinType::LeftJoin, grade::Relation::SectionSubject.def())
        .join(JoinType::LeftJoin, section_subject::Relation::Subject.def())
        .order_by_asc(Expr::col((subject::Entity, subject::Column::SortOrder)).if_null(i32::MAX))
        .order_by_asc(Expr::col((subject::Entity, subject::Column::Name)))
        .order_by_asc(Expr::col((subject::Entity, subject::Column::Code)))
        .order_by_asc(grade::Column::CreatedAt)
}

use orbis_domain::entities::assessment_scheme::{
    AssessmentComponent, AssessmentLevel, InstitutionScope,
};

pub struct AssessmentRepoImpl {
    pub db: DatabaseConnection,
}

fn map_scheme_model_to_domain(m: assessment_scheme::Model) -> DomainAssessmentScheme {
    let components: Vec<AssessmentComponent> =
        serde_json::from_str(&m.components_json).unwrap_or_default();
    DomainAssessmentScheme {
        id: m.id,
        org_id: m.org_id,
        name: m.name,
        name_ar: m.name_ar,
        description: m.description,
        max_score: rust_decimal::Decimal::from_f64_retain(m.max_score).unwrap_or_default(),
        formula: m.formula,
        level: AssessmentLevel::from_str(&m.level),
        institution_scope: InstitutionScope::from_str(&m.institution_scope),
        components,
        is_default: m.is_default,
        is_system: m.is_system,
        source_document: m.source_document,
        source_authority: m.source_authority,
        verification_status: m.verification_status,
        effective_date: m.effective_date,
        policy_version: m.policy_version as u32,
        min_attendance_ratio: m
            .min_attendance_ratio
            .map(|v| rust_decimal::Decimal::from_f64_retain(v).unwrap_or_default()),
        pass_threshold: m
            .pass_threshold
            .map(|v| rust_decimal::Decimal::from_f64_retain(v).unwrap_or_default()),
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

#[async_trait]
impl AssessmentSchemeRepository for AssessmentRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainAssessmentScheme>, DomainError> {
        let model = AssessmentSchemeEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_scheme_model_to_domain))
    }

    async fn find_by_ids(
        &self,
        org_id: Uuid,
        ids: &[Uuid],
    ) -> Result<Vec<DomainAssessmentScheme>, DomainError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let models = AssessmentSchemeEntity::find()
            .filter(assessment_scheme::Column::OrgId.eq(org_id))
            .filter(assessment_scheme::Column::Id.is_in(ids.iter().copied()))
            .all(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(models.into_iter().map(map_scheme_model_to_domain).collect())
    }

    async fn find_by_org_and_id(
        &self,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<Option<DomainAssessmentScheme>, DomainError> {
        let model = AssessmentSchemeEntity::find_by_id(id)
            .filter(assessment_scheme::Column::OrgId.eq(org_id))
            .one(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(model.map(map_scheme_model_to_domain))
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DomainAssessmentScheme>, DomainError> {
        let models = AssessmentSchemeEntity::find()
            .filter(assessment_scheme::Column::OrgId.eq(org_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(map_scheme_model_to_domain).collect())
    }

    async fn save(
        &self,
        ctx: &RequestContext,
        scheme: &DomainAssessmentScheme,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != scheme.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        use rust_decimal::prelude::ToPrimitive;
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let active = assessment_scheme::ActiveModel {
            id: Set(scheme.id),
            org_id: Set(scheme.org_id),
            name: Set(scheme.name.clone()),
            name_ar: Set(scheme.name_ar.clone()),
            description: Set(scheme.description.clone()),
            max_score: Set(scheme.max_score.to_f64().unwrap_or(100.0)),
            formula: Set(scheme.formula.clone()),
            level: Set(scheme.level.to_string()),
            institution_scope: Set(scheme.institution_scope.to_string()),
            components_json: Set(
                serde_json::to_string(&scheme.components).unwrap_or_else(|_| "[]".into())
            ),
            is_default: Set(scheme.is_default),
            is_system: Set(scheme.is_system),
            source_document: Set(scheme.source_document.clone()),
            source_authority: Set(scheme.source_authority.clone()),
            verification_status: Set(scheme.verification_status.clone()),
            effective_date: Set(scheme.effective_date),
            policy_version: Set(scheme.policy_version as i32),
            min_attendance_ratio: Set(scheme.min_attendance_ratio.and_then(|v| v.to_f64())),
            pass_threshold: Set(scheme.pass_threshold.and_then(|v| v.to_f64())),
            created_at: Set(scheme.created_at),
            updated_at: Set(scheme.updated_at),
        };

        let existing = AssessmentSchemeEntity::find_by_id(scheme.id)
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if existing
            .as_ref()
            .is_some_and(|stored| stored.org_id != scheme.org_id)
        {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        if scheme.is_default {
            AssessmentSchemeEntity::update_many()
                .col_expr(
                    assessment_scheme::Column::IsDefault,
                    sea_orm::sea_query::Expr::value(false),
                )
                .filter(assessment_scheme::Column::OrgId.eq(scheme.org_id))
                .filter(assessment_scheme::Column::Level.eq(scheme.level.to_string()))
                .filter(assessment_scheme::Column::Id.ne(scheme.id))
                .filter(assessment_scheme::Column::IsDefault.eq(true))
                .exec(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
        }
        let event = if existing.is_some() {
            active
                .update(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::AssessmentSchemeUpdated {
                scheme_id: scheme.id,
                org_id: scheme.org_id,
                timestamp: scheme.updated_at,
            }
        } else {
            active
                .insert(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::AssessmentSchemeCreated {
                scheme_id: scheme.id,
                org_id: scheme.org_id,
                name: scheme.name.clone(),
                timestamp: scheme.created_at,
            }
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            scheme.org_id,
            "assessment_scheme",
            Some(scheme.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn delete(
        &self,
        ctx: &RequestContext,
        scheme: &DomainAssessmentScheme,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != scheme.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let deleted = AssessmentSchemeEntity::delete_many()
            .filter(assessment_scheme::Column::Id.eq(scheme.id))
            .filter(assessment_scheme::Column::OrgId.eq(scheme.org_id))
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if deleted.rows_affected != 1 {
            return Err(DomainError::NotFound(format!(
                "Assessment scheme {} not found",
                scheme.id
            )));
        }
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::AssessmentSchemeDeleted {
                scheme_id: scheme.id,
                org_id: scheme.org_id,
                timestamp: Utc::now(),
            },
            scheme.org_id,
            "assessment_scheme",
            Some(scheme.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }
}

#[async_trait]
impl GradeRepository for AssessmentRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainGrade>, DomainError> {
        let model = GradeEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_grade_model_to_domain))
    }

    async fn find_by_org_and_student(
        &self,
        org_id: Uuid,
        student_id: Uuid,
    ) -> Result<Vec<DomainGrade>, DomainError> {
        let models = order_grades_by_subject(
            GradeEntity::find()
                .filter(grade::Column::OrgId.eq(org_id))
                .filter(grade::Column::StudentId.eq(student_id)),
        )
        .all(&self.db)
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(map_grade_model_to_domain).collect())
    }

    async fn find_by_student(&self, student_id: Uuid) -> Result<Vec<DomainGrade>, DomainError> {
        let models = order_grades_by_subject(
            GradeEntity::find().filter(grade::Column::StudentId.eq(student_id)),
        )
        .all(&self.db)
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(map_grade_model_to_domain).collect())
    }

    async fn find_by_org_student_and_subject(
        &self,
        org_id: Uuid,
        student_id: Uuid,
        cs_id: Uuid,
    ) -> Result<Vec<DomainGrade>, DomainError> {
        let models = GradeEntity::find()
            .filter(grade::Column::OrgId.eq(org_id))
            .filter(grade::Column::StudentId.eq(student_id))
            .filter(grade::Column::SectionSubjectId.eq(cs_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(map_grade_model_to_domain).collect())
    }

    async fn find_by_student_and_subject(
        &self,
        student_id: Uuid,
        cs_id: Uuid,
    ) -> Result<Vec<DomainGrade>, DomainError> {
        let models = GradeEntity::find()
            .filter(grade::Column::StudentId.eq(student_id))
            .filter(grade::Column::SectionSubjectId.eq(cs_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(models.into_iter().map(map_grade_model_to_domain).collect())
    }

    async fn find_by_org_student_and_period(
        &self,
        org_id: Uuid,
        student_id: Uuid,
        period_id: Uuid,
    ) -> Result<Vec<DomainGrade>, DomainError> {
        let models = order_grades_by_subject(
            GradeEntity::find()
                .filter(grade::Column::OrgId.eq(org_id))
                .filter(grade::Column::StudentId.eq(student_id))
                .filter(grade::Column::PeriodId.eq(period_id)),
        )
        .all(&self.db)
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(map_grade_model_to_domain).collect())
    }

    async fn find_by_org_student_and_periods(
        &self,
        org_id: Uuid,
        student_id: Uuid,
        period_ids: &[Uuid],
    ) -> Result<Vec<DomainGrade>, DomainError> {
        if period_ids.is_empty() {
            return Ok(Vec::new());
        }
        let models = order_grades_by_subject(
            GradeEntity::find()
                .filter(grade::Column::OrgId.eq(org_id))
                .filter(grade::Column::StudentId.eq(student_id))
                .filter(grade::Column::PeriodId.is_in(period_ids.iter().copied())),
        )
        .all(&self.db)
        .await
        .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(models.into_iter().map(map_grade_model_to_domain).collect())
    }

    async fn find_by_student_and_period(
        &self,
        student_id: Uuid,
        period_id: Uuid,
    ) -> Result<Vec<DomainGrade>, DomainError> {
        let models = order_grades_by_subject(
            GradeEntity::find()
                .filter(grade::Column::StudentId.eq(student_id))
                .filter(grade::Column::PeriodId.eq(period_id)),
        )
        .all(&self.db)
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(map_grade_model_to_domain).collect())
    }

    async fn find_by_enrollment(
        &self,
        enrollment_id: Uuid,
    ) -> Result<Vec<DomainGrade>, DomainError> {
        let models = GradeEntity::find()
            .filter(grade::Column::EnrollmentId.eq(enrollment_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(map_grade_model_to_domain).collect())
    }

    async fn find_by_org_and_section_subject(
        &self,
        org_id: Uuid,
        section_subject_id: Uuid,
    ) -> Result<Vec<DomainGrade>, DomainError> {
        let models = GradeEntity::find()
            .filter(grade::Column::OrgId.eq(org_id))
            .filter(grade::Column::SectionSubjectId.eq(section_subject_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(map_grade_model_to_domain).collect())
    }

    async fn find_by_org_section_subject_and_students(
        &self,
        org_id: Uuid,
        section_subject_id: Uuid,
        student_ids: &[Uuid],
        period_ids: &[Uuid],
    ) -> Result<Vec<DomainGrade>, DomainError> {
        if student_ids.is_empty() || period_ids.is_empty() {
            return Ok(Vec::new());
        }
        let models = GradeEntity::find()
            .filter(grade::Column::OrgId.eq(org_id))
            .filter(grade::Column::SectionSubjectId.eq(section_subject_id))
            .filter(grade::Column::StudentId.is_in(student_ids.iter().copied()))
            .filter(grade::Column::PeriodId.is_in(period_ids.iter().copied()))
            .all(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(models.into_iter().map(map_grade_model_to_domain).collect())
    }

    async fn has_grades_for_section_subject(
        &self,
        org_id: Uuid,
        section_subject_id: Uuid,
    ) -> Result<bool, DomainError> {
        let count = GradeEntity::find()
            .filter(grade::Column::OrgId.eq(org_id))
            .filter(grade::Column::SectionSubjectId.eq(section_subject_id))
            .count(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(count > 0)
    }

    async fn has_grades_for_period(
        &self,
        org_id: Uuid,
        period_id: Uuid,
    ) -> Result<bool, DomainError> {
        let count = GradeEntity::find()
            .filter(grade::Column::OrgId.eq(org_id))
            .filter(grade::Column::PeriodId.eq(period_id))
            .count(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(count > 0)
    }

    async fn find_by_natural_key(
        &self,
        org_id: Uuid,
        student_id: Uuid,
        period_id: Uuid,
        section_subject_id: Uuid,
        component_code: Option<&str>,
        component_id: Option<Uuid>,
    ) -> Result<Option<DomainGrade>, DomainError> {
        let scope = || {
            GradeEntity::find()
                .filter(grade::Column::OrgId.eq(org_id))
                .filter(grade::Column::StudentId.eq(student_id))
                .filter(grade::Column::PeriodId.eq(period_id))
                .filter(grade::Column::SectionSubjectId.eq(section_subject_id))
        };
        if let Some(code) = component_code
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            let exact = scope()
                .filter(grade::Column::ComponentCode.eq(code))
                .one(&self.db)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            if let Some(model) = exact {
                return Ok(Some(map_grade_model_to_domain(model)));
            }
        }
        if let Some(component_id) = component_id {
            let legacy = scope()
                .filter(grade::Column::ComponentCode.is_null())
                .filter(grade::Column::ComponentId.eq(component_id))
                .one(&self.db)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            return Ok(legacy.map(map_grade_model_to_domain));
        }
        Ok(None)
    }

    async fn find_by_section_subject(
        &self,
        section_subject_id: Uuid,
    ) -> Result<Vec<DomainGrade>, DomainError> {
        let models = GradeEntity::find()
            .filter(grade::Column::SectionSubjectId.eq(section_subject_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(map_grade_model_to_domain).collect())
    }

    async fn list(
        &self,
        org_id: Uuid,
        filter: orbis_domain::queries::filters::GradeFilter,
    ) -> Result<orbis_domain::queries::filters::PaginatedList<DomainGrade>, DomainError> {
        let mut query = GradeEntity::find().filter(grade::Column::OrgId.eq(org_id));
        if let Some(student_id) = filter.student_id {
            query = query.filter(grade::Column::StudentId.eq(student_id));
        }
        if let Some(period_id) = filter.period_id {
            query = query.filter(grade::Column::PeriodId.eq(period_id));
        }
        if let Some(section_subject_id) = filter.section_subject_id {
            query = query.filter(grade::Column::SectionSubjectId.eq(section_subject_id));
        }
        query = order_grades_by_subject(query);
        let pagination = filter.pagination.unwrap_or_default();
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
        let items = rows.into_iter().map(map_grade_model_to_domain).collect();
        Ok(orbis_domain::queries::filters::PaginatedList::new(
            items,
            total_count,
            page,
            page_size,
        ))
    }

    async fn save(
        &self,
        grade: &DomainGrade,
        ctx: &RequestContext,
    ) -> Result<DomainGrade, DomainError> {
        if grade.org_id != ctx.tenant_id {
            return Err(DomainError::Validation(
                "Grade organization does not match the request".into(),
            ));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let existing = GradeEntity::find_by_id(grade.id)
            .lock_exclusive()
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let (saved_model, audit_action, old_score, old_flags, should_audit) =
            if let Some(old) = &existing {
                let saved = grade_active_model(grade)
                    .update(&txn)
                    .await
                    .map_err(|e| DomainError::Internal(e.to_string()))?;
                (
                    saved,
                    "updated",
                    Some(old.score),
                    Some(grade_model_flags(old)),
                    grade_changed(old, grade),
                )
            } else {
                let insert_result = GradeEntity::insert(grade_active_model(grade))
                    .on_conflict(grade_natural_key_conflict(grade))
                    .exec_with_returning(&txn)
                    .await
                    .map_err(|error| DomainError::Internal(error.to_string()))?;
                let saved = insert_result;
                if saved.id == grade.id {
                    (saved, "created", None, None, true)
                } else {
                    let prior = latest_grade_audit_state(&txn, grade.org_id, saved.id).await?;
                    let old_score = prior.as_ref().and_then(|(score, _)| *score);
                    let old_flags = prior.as_ref().and_then(|(_, flags)| flags.clone());
                    let new_flags = grade_domain_flags(grade);
                    (
                        saved,
                        "updated",
                        old_score,
                        old_flags.clone(),
                        prior.is_none_or(|_| {
                            old_score != Some(grade.score) || old_flags.as_ref() != Some(&new_flags)
                        }),
                    )
                }
            };
        if should_audit {
            insert_grade_audit(
                &txn,
                grade.org_id,
                saved_model.id,
                grade.student_id,
                grade.period_id,
                grade.section_subject_id,
                audit_action,
                old_score,
                Some(grade.score),
                old_flags,
                Some(grade_domain_flags(grade)),
                grade.change_reason.clone(),
                ctx.actor.id(),
            )
            .await?;
            super::domain_event_persistence::enqueue_dispatch(
                &txn,
                ctx,
                grade.org_id,
                &[DomainEvent::GradeRecorded {
                    grade_id: saved_model.id,
                    student_id: grade.student_id,
                    section_subject_id: grade.section_subject_id,
                    score: grade.score,
                    timestamp: Utc::now(),
                }],
                Uuid::new_v4(),
            )
            .await?;
        }
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(map_grade_model_to_domain(saved_model))
    }

    async fn save_batch(
        &self,
        grades: &[DomainGrade],
        ctx: &RequestContext,
    ) -> Result<Vec<DomainGrade>, DomainError> {
        if grades.is_empty() {
            return Ok(Vec::new());
        }
        if grades.iter().any(|grade| grade.org_id != ctx.tenant_id) {
            return Err(DomainError::Validation(
                "Grade organization does not match the request".into(),
            ));
        }

        let mut submitted_keys = std::collections::HashSet::with_capacity(grades.len());
        if grades
            .iter()
            .any(|grade| !submitted_keys.insert(grade_natural_key(grade)))
        {
            return Err(DomainError::Validation(
                "A grade batch cannot contain duplicate natural keys".into(),
            ));
        }

        let txn = self
            .db
            .begin()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let mut saved_grades = vec![None; grades.len()];
        for (chunk_index, chunk) in grades.chunks(40).enumerate() {
            let offset = chunk_index * 40;
            let ids = chunk.iter().map(|grade| grade.id).collect::<Vec<_>>();
            let existing_rows = GradeEntity::find()
                .filter(grade::Column::Id.is_in(ids))
                .lock_exclusive()
                .all(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            let existing_by_id = existing_rows
                .into_iter()
                .map(|model| (model.id, model))
                .collect::<std::collections::HashMap<_, _>>();
            let mut code_rows = Vec::new();
            let mut component_id_rows = Vec::new();
            let mut subject_rows = Vec::new();
            let mut audit_entries = Vec::new();

            for (index, input) in chunk.iter().enumerate() {
                if let Some(old) = existing_by_id.get(&input.id) {
                    let saved = grade_active_model(input)
                        .update(&txn)
                        .await
                        .map_err(|error| DomainError::Internal(error.to_string()))?;
                    if grade_changed(old, input) {
                        audit_entries.push(GradeAuditEntry {
                            org_id: input.org_id,
                            grade_id: saved.id,
                            student_id: input.student_id,
                            period_id: input.period_id,
                            section_subject_id: input.section_subject_id,
                            action: "updated",
                            old_score: Some(old.score),
                            new_score: Some(input.score),
                            old_flags: Some(grade_model_flags(old)),
                            new_flags: Some(grade_domain_flags(input)),
                            reason: input.change_reason.clone(),
                            actor_id: ctx.actor.id(),
                        });
                    }
                    saved_grades[offset + index] = Some(map_grade_model_to_domain(saved));
                } else if input
                    .component_code
                    .as_deref()
                    .is_some_and(|code| !code.trim().is_empty())
                {
                    code_rows.push((index, input));
                } else if input.component_id.is_some() {
                    component_id_rows.push((index, input));
                } else {
                    subject_rows.push((index, input));
                }
            }

            for rows in [&code_rows, &component_id_rows, &subject_rows] {
                if rows.is_empty() {
                    continue;
                }
                let inputs = rows.iter().map(|(_, input)| *input).collect::<Vec<_>>();
                GradeEntity::insert_many(inputs.iter().map(|input| grade_active_model(input)))
                    .on_conflict(grade_natural_key_conflict(inputs[0]))
                    .exec(&txn)
                    .await
                    .map_err(|error| DomainError::Internal(error.to_string()))?;
                let student_ids: Vec<Uuid> = inputs
                    .iter()
                    .map(|input| input.student_id)
                    .collect::<std::collections::HashSet<_>>()
                    .into_iter()
                    .collect();
                let period_ids: Vec<Uuid> = inputs
                    .iter()
                    .map(|input| input.period_id)
                    .collect::<std::collections::HashSet<_>>()
                    .into_iter()
                    .collect();
                let section_subject_ids: Vec<Uuid> = inputs
                    .iter()
                    .map(|input| input.section_subject_id)
                    .collect::<std::collections::HashSet<_>>()
                    .into_iter()
                    .collect();
                let returning = GradeEntity::find()
                    .filter(grade::Column::OrgId.eq(ctx.tenant_id))
                    .filter(grade::Column::StudentId.is_in(student_ids))
                    .filter(grade::Column::PeriodId.is_in(period_ids))
                    .filter(grade::Column::SectionSubjectId.is_in(section_subject_ids))
                    .all(&txn)
                    .await
                    .map_err(|error| DomainError::Internal(error.to_string()))?;
                let mut by_key = returning
                    .into_iter()
                    .map(|model| (grade_model_natural_key(&model), model))
                    .collect::<std::collections::HashMap<_, _>>();

                for (index, input) in rows {
                    let saved = by_key.remove(&grade_natural_key(input)).ok_or_else(|| {
                        DomainError::Internal(
                            "Grade batch upsert omitted a persisted natural key".into(),
                        )
                    })?;
                    let (action, old_score, old_flags, should_audit) = if saved.id == input.id {
                        ("created", None, None, true)
                    } else {
                        let previous =
                            latest_grade_audit_state(&txn, input.org_id, saved.id).await?;
                        let old_score = previous.as_ref().and_then(|(score, _)| *score);
                        let old_flags = previous.as_ref().and_then(|(_, flags)| flags.clone());
                        let new_flags = grade_domain_flags(input);
                        (
                            "updated",
                            old_score,
                            old_flags.clone(),
                            previous.is_none_or(|_| {
                                old_score != Some(input.score)
                                    || old_flags.as_ref() != Some(&new_flags)
                            }),
                        )
                    };
                    if should_audit {
                        audit_entries.push(GradeAuditEntry {
                            org_id: input.org_id,
                            grade_id: saved.id,
                            student_id: input.student_id,
                            period_id: input.period_id,
                            section_subject_id: input.section_subject_id,
                            action,
                            old_score,
                            new_score: Some(input.score),
                            old_flags,
                            new_flags: Some(grade_domain_flags(input)),
                            reason: input.change_reason.clone(),
                            actor_id: ctx.actor.id(),
                        });
                    }
                    saved_grades[offset + *index] = Some(map_grade_model_to_domain(saved));
                }
            }
            insert_grade_audit_batch(&txn, &audit_entries).await?;
            let recorded_at = Utc::now();
            let events = audit_entries
                .iter()
                .filter_map(|entry| {
                    entry.new_score.map(|score| DomainEvent::GradeRecorded {
                        grade_id: entry.grade_id,
                        student_id: entry.student_id,
                        section_subject_id: entry.section_subject_id,
                        score,
                        timestamp: recorded_at,
                    })
                })
                .collect::<Vec<_>>();
            if !events.is_empty() {
                super::domain_event_persistence::enqueue_dispatch(
                    &txn,
                    ctx,
                    ctx.tenant_id,
                    &events,
                    Uuid::new_v4(),
                )
                .await?;
            }
        }

        txn.commit()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        saved_grades
            .into_iter()
            .map(|grade| {
                grade.ok_or_else(|| {
                    DomainError::Internal("Grade batch result was incomplete".into())
                })
            })
            .collect()
    }

    async fn delete(&self, id: Uuid, actor_id: Option<Uuid>) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if let Some(old) = GradeEntity::find_by_id(id)
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
        {
            insert_grade_audit(
                &txn,
                old.org_id,
                old.id,
                old.student_id,
                old.period_id.unwrap_or(Uuid::nil()),
                old.section_subject_id,
                "deleted",
                Some(old.score),
                None,
                Some(grade_model_flags(&old)),
                None,
                old.change_reason.clone(),
                actor_id,
            )
            .await?;
            GradeEntity::delete_by_id(id)
                .exec(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
        }
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(())
    }
}

fn map_attendance_model_to_domain(m: attendance::Model) -> DomainAttendance {
    DomainAttendance {
        id: m.id,
        student_id: m.student_id,
        section_id: m.section_id,
        section_subject_id: m.section_subject_id,
        scheduled_lesson_id: m.scheduled_lesson_id,
        exam_session_id: m.exam_session_id,
        exam_schedule_id: m.exam_schedule_id,
        committee_id: m.committee_id,
        attendance_date: m.attendance_date,
        status: m.status,
        notes: m.notes,
        marked_by: m.marked_by,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

fn attendance_active_model(value: &DomainAttendance, org_id: Uuid) -> attendance::ActiveModel {
    attendance::ActiveModel {
        id: Set(value.id),
        org_id: Set(Some(org_id)),
        student_id: Set(value.student_id),
        section_id: Set(value.section_id),
        section_subject_id: Set(value.section_subject_id),
        scheduled_lesson_id: Set(value.scheduled_lesson_id),
        exam_session_id: Set(value.exam_session_id),
        exam_schedule_id: Set(value.exam_schedule_id),
        committee_id: Set(value.committee_id),
        attendance_date: Set(value.attendance_date),
        status: Set(value.status.clone()),
        notes: Set(value.notes.clone()),
        marked_by: Set(value.marked_by),
        created_at: Set(value.created_at),
        updated_at: Set(value.updated_at),
    }
}

#[async_trait]
impl AttendanceRepository for AssessmentRepoImpl {
    async fn find_by_id(
        &self,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<Option<DomainAttendance>, DomainError> {
        let model = AttendanceEntity::find_by_id(id)
            .filter(attendance::Column::OrgId.eq(org_id))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_attendance_model_to_domain))
    }

    async fn find_by_section_and_date(
        &self,
        org_id: Uuid,
        section_id: Uuid,
        date: chrono::NaiveDate,
    ) -> Result<Vec<DomainAttendance>, DomainError> {
        let models = AttendanceEntity::find()
            .filter(attendance::Column::OrgId.eq(org_id))
            .filter(attendance::Column::SectionId.eq(section_id))
            .filter(attendance::Column::AttendanceDate.eq(date))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_attendance_model_to_domain)
            .collect())
    }

    async fn find_by_student(
        &self,
        student_id: Uuid,
    ) -> Result<Vec<DomainAttendance>, DomainError> {
        let models = AttendanceEntity::find()
            .filter(attendance::Column::StudentId.eq(student_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_attendance_model_to_domain)
            .collect())
    }

    async fn list(
        &self,
        org_id: Uuid,
        filter: orbis_domain::queries::filters::AttendanceFilter,
    ) -> Result<orbis_domain::queries::filters::PaginatedList<DomainAttendance>, DomainError> {
        let mut query = AttendanceEntity::find().filter(attendance::Column::OrgId.eq(org_id));
        if let Some(student_id) = filter.student_id {
            query = query.filter(attendance::Column::StudentId.eq(student_id));
        }
        if let Some(section_id) = filter.section_id {
            query = query.filter(attendance::Column::SectionId.eq(section_id));
        }
        if let Some(date) = filter.date {
            query = query.filter(attendance::Column::AttendanceDate.eq(date));
        }
        let pagination = filter.pagination.unwrap_or_default();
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
            .map(map_attendance_model_to_domain)
            .collect();
        Ok(orbis_domain::queries::filters::PaginatedList::new(
            items,
            total_count,
            page,
            page_size,
        ))
    }

    async fn save(
        &self,
        attendance: &DomainAttendance,
        ctx: &RequestContext,
    ) -> Result<(), DomainError> {
        AttendanceRepository::save_batch(self, std::slice::from_ref(attendance), ctx).await
    }

    async fn save_batch(
        &self,
        attendances: &[DomainAttendance],
        ctx: &RequestContext,
    ) -> Result<(), DomainError> {
        if attendances.is_empty() {
            return Ok(());
        }
        let ids = attendances.iter().map(|value| value.id).collect::<Vec<_>>();
        let student_ids = attendances
            .iter()
            .map(|value| value.student_id)
            .collect::<std::collections::HashSet<_>>();
        if ids
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>()
            .len()
            != ids.len()
        {
            return Err(DomainError::Validation(
                "Attendance batch contains duplicate record IDs".into(),
            ));
        }
        let transaction = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let valid_students = StudentEntity::find()
            .filter(student::Column::OrgId.eq(ctx.tenant_id))
            .filter(student::Column::IsDeleted.eq(false))
            .filter(student::Column::Id.is_in(student_ids.iter().copied()))
            .all(&transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if valid_students.len() != student_ids.len() {
            return Err(DomainError::Validation(
                "Attendance contains a student outside the organization".into(),
            ));
        }
        let section_ids = attendances
            .iter()
            .filter_map(|value| value.section_id)
            .collect::<std::collections::HashSet<_>>();
        if !section_ids.is_empty() {
            let valid_sections = SectionEntity::find()
                .filter(section::Column::OrgId.eq(ctx.tenant_id))
                .filter(section::Column::Id.is_in(section_ids.iter().copied()))
                .all(&transaction)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            if valid_sections.len() != section_ids.len() {
                return Err(DomainError::Validation(
                    "Attendance contains a section outside the organization".into(),
                ));
            }
        }
        let offering_ids = attendances
            .iter()
            .filter_map(|value| value.section_subject_id)
            .collect::<std::collections::HashSet<_>>();
        if !offering_ids.is_empty() {
            let valid_offerings = section_subject::Entity::find()
                .filter(section_subject::Column::OrgId.eq(ctx.tenant_id))
                .filter(section_subject::Column::Id.is_in(offering_ids.iter().copied()))
                .all(&transaction)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            if valid_offerings.len() != offering_ids.len() {
                return Err(DomainError::Validation(
                    "Attendance contains a subject outside the organization".into(),
                ));
            }
            let offering_sections = valid_offerings
                .into_iter()
                .map(|offering| (offering.id, offering.section_id))
                .collect::<std::collections::HashMap<_, _>>();
            if attendances.iter().any(|value| {
                value.section_subject_id.is_some_and(|offering_id| {
                    value.section_id.is_some_and(|section_id| {
                        offering_sections.get(&offering_id) != Some(&section_id)
                    })
                })
            }) {
                return Err(DomainError::Validation(
                    "Attendance subject does not belong to the selected section".into(),
                ));
            }
        }
        let existing = AttendanceEntity::find()
            .filter(attendance::Column::Id.is_in(ids))
            .lock_exclusive()
            .all(&transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .into_iter()
            .map(|value| (value.id, value))
            .collect::<std::collections::HashMap<_, _>>();
        for chunk in attendances.chunks(40) {
            let mut events = Vec::new();
            for value in chunk {
                let old = existing.get(&value.id);
                if old.is_some_and(|old| old.org_id != Some(ctx.tenant_id)) {
                    return Err(DomainError::Forbidden(
                        "Cannot update attendance owned by another organization".into(),
                    ));
                }
                let changed = old.is_none_or(|old| {
                    old.status != value.status
                        || old.notes != value.notes
                        || old.student_id != value.student_id
                        || old.section_id != value.section_id
                        || old.section_subject_id != value.section_subject_id
                        || old.scheduled_lesson_id != value.scheduled_lesson_id
                        || old.attendance_date != value.attendance_date
                });
                let active = attendance_active_model(value, ctx.tenant_id);
                if old.is_some() {
                    active
                        .update(&transaction)
                        .await
                        .map_err(|error| DomainError::Internal(error.to_string()))?;
                } else {
                    active
                        .insert(&transaction)
                        .await
                        .map_err(|error| DomainError::Internal(error.to_string()))?;
                }
                if changed {
                    let event = DomainEvent::AttendanceMarked {
                        attendance_id: value.id,
                        student_id: value.student_id,
                        section_id: value.section_id,
                        section_subject_id: value.section_subject_id,
                        scheduled_lesson_id: value.scheduled_lesson_id,
                        status: value.status.clone(),
                        timestamp: value.updated_at,
                    };
                    super::domain_event_persistence::insert_event(
                        &transaction,
                        ctx,
                        &event,
                        ctx.tenant_id,
                        "attendance",
                        Some(value.id),
                        None,
                    )
                    .await?;
                    events.push(event);
                }
            }
            super::domain_event_persistence::enqueue_dispatch(
                &transaction,
                ctx,
                ctx.tenant_id,
                &events,
                Uuid::new_v4(),
            )
            .await?;
        }
        transaction
            .commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn delete(&self, id: Uuid, ctx: &RequestContext) -> Result<(), DomainError> {
        let transaction = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let existing = AttendanceEntity::find_by_id(id)
            .filter(attendance::Column::OrgId.eq(ctx.tenant_id))
            .lock_exclusive()
            .one(&transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Attendance record not found".into()))?;
        let event = DomainEvent::AttendanceDeleted {
            attendance_id: id,
            timestamp: Utc::now(),
        };
        super::domain_event_persistence::insert_event(
            &transaction,
            ctx,
            &event,
            ctx.tenant_id,
            "attendance",
            Some(id),
            None,
        )
        .await?;
        AttendanceEntity::delete_by_id(existing.id)
            .exec(&transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        transaction
            .commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn find_by_exam_schedule(
        &self,
        org_id: Uuid,
        schedule_id: Uuid,
    ) -> Result<Vec<DomainAttendance>, DomainError> {
        let models = AttendanceEntity::find()
            .filter(attendance::Column::OrgId.eq(org_id))
            .filter(attendance::Column::ExamScheduleId.eq(schedule_id))
            .all(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_attendance_model_to_domain)
            .collect())
    }

    async fn find_by_exam_session(
        &self,
        org_id: Uuid,
        session_id: Uuid,
    ) -> Result<Vec<DomainAttendance>, DomainError> {
        let models = AttendanceEntity::find()
            .filter(attendance::Column::OrgId.eq(org_id))
            .filter(attendance::Column::ExamSessionId.eq(session_id))
            .all(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_attendance_model_to_domain)
            .collect())
    }
}

fn map_grade_model_to_domain(m: grade::Model) -> DomainGrade {
    DomainGrade {
        id: m.id,
        org_id: m.org_id,
        period_id: m.period_id.unwrap_or_default(),
        student_id: m.student_id,
        enrollment_id: m.enrollment_id,
        section_subject_id: m.section_subject_id,
        component_code: m.component_code,
        component_type: m
            .component_type
            .and_then(|kind| serde_json::from_value(serde_json::Value::String(kind)).ok()),
        component_id: m.component_id,
        score: m.score,
        max_score: m
            .max_score
            .unwrap_or_else(|| rust_decimal::Decimal::from(100)),
        weight: m.weight,
        letter_grade: m.letter_grade,
        is_final: m.is_final.unwrap_or(false),
        is_excused: m.is_excused,
        is_exempt: m.is_exempt.unwrap_or(false),
        is_absent: m.is_absent,
        is_deprived: m.is_deprived,
        change_reason: m.change_reason,
        recorded_by: m.recorded_by,
        updated_by: m.updated_by,
        notes: m.notes,
        exam_session_id: m.exam_session_id,
        exam_schedule_id: m.exam_schedule_id,
        secret_number_id: m.secret_number_id,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

#[async_trait]
impl BehaviorRecordRepository for AssessmentRepoImpl {
    async fn find_by_id(
        &self,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<Option<DomainBehaviorRecord>, DomainError> {
        let model = BehaviorRecordEntity::find_by_id(id)
            .filter(behavior_record::Column::OrgId.eq(org_id))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(|m| DomainBehaviorRecord {
            id: m.id,
            student_id: m.student_id,
            org_id: m.org_id,
            reporter_id: m.reporter_id,
            record_type: m.record_type,
            description: m.description,
            points: m.points,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }))
    }

    async fn find_by_student(
        &self,
        org_id: Uuid,
        student_id: Uuid,
    ) -> Result<Vec<DomainBehaviorRecord>, DomainError> {
        let models = BehaviorRecordEntity::find()
            .filter(behavior_record::Column::OrgId.eq(org_id))
            .filter(behavior_record::Column::StudentId.eq(student_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(|m| DomainBehaviorRecord {
                id: m.id,
                student_id: m.student_id,
                org_id: m.org_id,
                reporter_id: m.reporter_id,
                record_type: m.record_type,
                description: m.description,
                points: m.points,
                created_at: m.created_at,
                updated_at: m.updated_at,
            })
            .collect())
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DomainBehaviorRecord>, DomainError> {
        let models = BehaviorRecordEntity::find()
            .filter(behavior_record::Column::OrgId.eq(org_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(|m| DomainBehaviorRecord {
                id: m.id,
                student_id: m.student_id,
                org_id: m.org_id,
                reporter_id: m.reporter_id,
                record_type: m.record_type,
                description: m.description,
                points: m.points,
                created_at: m.created_at,
                updated_at: m.updated_at,
            })
            .collect())
    }

    async fn save(
        &self,
        record: &DomainBehaviorRecord,
        ctx: &RequestContext,
    ) -> Result<(), DomainError> {
        if record.org_id != ctx.tenant_id {
            return Err(DomainError::Validation(
                "Behavior organization does not match the request".into(),
            ));
        }
        let transaction = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let student_exists = StudentEntity::find_by_id(record.student_id)
            .filter(student::Column::OrgId.eq(record.org_id))
            .filter(student::Column::IsDeleted.eq(false))
            .one(&transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .is_some();
        if !student_exists {
            return Err(DomainError::NotFound("Student not found".into()));
        }
        let existing = BehaviorRecordEntity::find_by_id(record.id)
            .lock_exclusive()
            .one(&transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if existing
            .as_ref()
            .is_some_and(|old| old.org_id != record.org_id)
        {
            return Err(DomainError::Forbidden(
                "Cannot update behavior owned by another organization".into(),
            ));
        }
        let changed = existing.as_ref().is_none_or(|old| {
            old.student_id != record.student_id
                || old.record_type != record.record_type
                || old.description != record.description
                || old.points != record.points
        });
        let active = behavior_record::ActiveModel {
            id: Set(record.id),
            student_id: Set(record.student_id),
            org_id: Set(record.org_id),
            reporter_id: Set(record.reporter_id),
            record_type: Set(record.record_type.clone()),
            description: Set(record.description.clone()),
            points: Set(record.points),
            created_at: Set(record.created_at),
            updated_at: Set(record.updated_at),
        };

        if existing.is_some() {
            active
                .update(&transaction)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
        } else {
            active
                .insert(&transaction)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
        }
        if changed {
            let event = DomainEvent::BehaviorLogged {
                record_id: record.id,
                student_id: record.student_id,
                record_type: record.record_type.clone(),
                points: record.points,
                timestamp: record.updated_at,
            };
            super::domain_event_persistence::insert_event(
                &transaction,
                ctx,
                &event,
                record.org_id,
                "behavior_record",
                Some(record.id),
                None,
            )
            .await?;
            super::domain_event_persistence::enqueue_dispatch(
                &transaction,
                ctx,
                record.org_id,
                &[event],
                Uuid::new_v4(),
            )
            .await?;
        }
        transaction
            .commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn delete(&self, id: Uuid, ctx: &RequestContext) -> Result<(), DomainError> {
        let transaction = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        BehaviorRecordEntity::find_by_id(id)
            .filter(behavior_record::Column::OrgId.eq(ctx.tenant_id))
            .lock_exclusive()
            .one(&transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Behavior record not found".into()))?;
        let event = DomainEvent::BehaviorDeleted {
            record_id: id,
            timestamp: Utc::now(),
        };
        super::domain_event_persistence::insert_event(
            &transaction,
            ctx,
            &event,
            ctx.tenant_id,
            "behavior_record",
            Some(id),
            None,
        )
        .await?;
        BehaviorRecordEntity::delete_by_id(id)
            .exec(&transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        transaction
            .commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn find_by_exam_schedule(
        &self,
        org_id: Uuid,
        schedule_id: Uuid,
    ) -> Result<Vec<DomainAttendance>, DomainError> {
        let models = AttendanceEntity::find()
            .filter(attendance::Column::OrgId.eq(org_id))
            .filter(attendance::Column::ExamScheduleId.eq(schedule_id))
            .all(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_attendance_model_to_domain)
            .collect())
    }

    async fn find_by_exam_session(
        &self,
        org_id: Uuid,
        session_id: Uuid,
    ) -> Result<Vec<DomainAttendance>, DomainError> {
        let models = AttendanceEntity::find()
            .filter(attendance::Column::OrgId.eq(org_id))
            .filter(attendance::Column::ExamSessionId.eq(session_id))
            .all(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_attendance_model_to_domain)
            .collect())
    }
}

#[async_trait]
impl orbis_app::ports::repositories::GpaRecordRepository for AssessmentRepoImpl {
    async fn find_by_student_in_org(
        &self,
        org_id: Uuid,
        student_id: Uuid,
    ) -> Result<Vec<orbis_domain::entities::gpa_record::CumulativeGpaRecord>, DomainError> {
        let models = crate::models::gpa_record::Entity::find()
            .filter(crate::models::gpa_record::Column::OrgId.eq(org_id))
            .filter(crate::models::gpa_record::Column::StudentId.eq(student_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(models
            .into_iter()
            .map(
                |m| orbis_domain::entities::gpa_record::CumulativeGpaRecord {
                    id: m.id,
                    org_id: m.org_id,
                    student_id: m.student_id,
                    period_id: m.period_id,
                    term_attempted_credits: m.term_attempted_credits,
                    term_earned_credits: m.term_earned_credits,
                    term_points: m.term_points,
                    term_gpa: m.term_gpa,
                    cumulative_attempted_credits: m.cumulative_attempted_credits,
                    cumulative_earned_credits: m.cumulative_earned_credits,
                    cumulative_points: m.cumulative_points,
                    cumulative_gpa: m.cumulative_gpa,
                    standing: serde_json::from_str(&format!("\"{}\"", m.standing))
                        .unwrap_or(orbis_domain::entities::student::AcademicStanding::GoodStanding),
                    calculated_at: m.calculated_at,
                },
            )
            .collect())
    }

    async fn find_by_student(
        &self,
        student_id: Uuid,
    ) -> Result<Vec<orbis_domain::entities::gpa_record::CumulativeGpaRecord>, DomainError> {
        let models = crate::models::gpa_record::Entity::find()
            .filter(crate::models::gpa_record::Column::StudentId.eq(student_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(models
            .into_iter()
            .map(
                |m| orbis_domain::entities::gpa_record::CumulativeGpaRecord {
                    id: m.id,
                    org_id: m.org_id,
                    student_id: m.student_id,
                    period_id: m.period_id,
                    term_attempted_credits: m.term_attempted_credits,
                    term_earned_credits: m.term_earned_credits,
                    term_points: m.term_points,
                    term_gpa: m.term_gpa,
                    cumulative_attempted_credits: m.cumulative_attempted_credits,
                    cumulative_earned_credits: m.cumulative_earned_credits,
                    cumulative_points: m.cumulative_points,
                    cumulative_gpa: m.cumulative_gpa,
                    standing: serde_json::from_str(&format!("\"{}\"", m.standing))
                        .unwrap_or(orbis_domain::entities::student::AcademicStanding::GoodStanding),
                    calculated_at: m.calculated_at,
                },
            )
            .collect())
    }

    async fn find_by_student_and_period(
        &self,
        student_id: Uuid,
        period_id: Uuid,
    ) -> Result<Option<orbis_domain::entities::gpa_record::CumulativeGpaRecord>, DomainError> {
        let model = crate::models::gpa_record::Entity::find()
            .filter(crate::models::gpa_record::Column::StudentId.eq(student_id))
            .filter(crate::models::gpa_record::Column::PeriodId.eq(period_id))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(model.map(
            |m| orbis_domain::entities::gpa_record::CumulativeGpaRecord {
                id: m.id,
                org_id: m.org_id,
                student_id: m.student_id,
                period_id: m.period_id,
                term_attempted_credits: m.term_attempted_credits,
                term_earned_credits: m.term_earned_credits,
                term_points: m.term_points,
                term_gpa: m.term_gpa,
                cumulative_attempted_credits: m.cumulative_attempted_credits,
                cumulative_earned_credits: m.cumulative_earned_credits,
                cumulative_points: m.cumulative_points,
                cumulative_gpa: m.cumulative_gpa,
                standing: serde_json::from_str(&format!("\"{}\"", m.standing))
                    .unwrap_or(orbis_domain::entities::student::AcademicStanding::GoodStanding),
                calculated_at: m.calculated_at,
            },
        ))
    }

    async fn save(
        &self,
        record: &orbis_domain::entities::gpa_record::CumulativeGpaRecord,
    ) -> Result<(), DomainError> {
        let active = crate::models::gpa_record::ActiveModel {
            id: Set(record.id),
            org_id: Set(record.org_id),
            student_id: Set(record.student_id),
            period_id: Set(record.period_id),
            term_attempted_credits: Set(record.term_attempted_credits),
            term_earned_credits: Set(record.term_earned_credits),
            term_points: Set(record.term_points),
            term_gpa: Set(record.term_gpa),
            cumulative_attempted_credits: Set(record.cumulative_attempted_credits),
            cumulative_earned_credits: Set(record.cumulative_earned_credits),
            cumulative_points: Set(record.cumulative_points),
            cumulative_gpa: Set(record.cumulative_gpa),
            standing: Set(format!("{:?}", record.standing)),
            calculated_at: Set(record.calculated_at),
        };

        crate::models::gpa_record::Entity::insert(active)
            .on_conflict(
                OnConflict::columns([
                    crate::models::gpa_record::Column::OrgId,
                    crate::models::gpa_record::Column::StudentId,
                    crate::models::gpa_record::Column::PeriodId,
                ])
                .update_columns([
                    crate::models::gpa_record::Column::TermAttemptedCredits,
                    crate::models::gpa_record::Column::TermEarnedCredits,
                    crate::models::gpa_record::Column::TermPoints,
                    crate::models::gpa_record::Column::TermGpa,
                    crate::models::gpa_record::Column::CumulativeAttemptedCredits,
                    crate::models::gpa_record::Column::CumulativeEarnedCredits,
                    crate::models::gpa_record::Column::CumulativePoints,
                    crate::models::gpa_record::Column::CumulativeGpa,
                    crate::models::gpa_record::Column::Standing,
                    crate::models::gpa_record::Column::CalculatedAt,
                ])
                .to_owned(),
            )
            .exec(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod scheme_audit_tests {
    use super::*;
    use sea_orm::{Database, Schema};

    #[tokio::test]
    async fn scheme_write_and_audit_commit_together() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let schema = Schema::new(db.get_database_backend());
        for table in [
            schema
                .create_table_from_entity(AssessmentSchemeEntity)
                .to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .to_owned(),
        ] {
            db.execute(db.get_database_backend().build(&table))
                .await
                .unwrap();
        }
        let org_id = Uuid::new_v4();
        let ctx = RequestContext {
            tenant_id: org_id,
            actor: orbis_domain::iam::actor::Actor::System,
            request_id: "scheme-audit-test".into(),
            source: orbis_app::context::ActionSource::System,
            org_unit_path: None,
        };
        let repo = AssessmentRepoImpl { db };
        let mut scheme = DomainAssessmentScheme::default_school_monthly(org_id);
        AssessmentSchemeRepository::save(&repo, &ctx, &scheme)
            .await
            .unwrap();
        scheme.name = "Updated".into();
        AssessmentSchemeRepository::save(&repo, &ctx, &scheme)
            .await
            .unwrap();
        let events = crate::models::audit_event::Entity::find()
            .filter(crate::models::audit_event::Column::EntityId.eq(scheme.id))
            .all(&repo.db)
            .await
            .unwrap();
        assert_eq!(events.len(), 2);
        assert!(
            events
                .iter()
                .any(|event| event.action == "assessment_scheme.created")
        );
        assert!(
            events
                .iter()
                .any(|event| event.action == "assessment_scheme.updated")
        );

        repo.db
            .execute(Statement::from_string(
                sea_orm::DatabaseBackend::Sqlite,
                "DROP TABLE audit_events".to_string(),
            ))
            .await
            .unwrap();
        assert!(
            AssessmentSchemeRepository::delete(&repo, &ctx, &scheme)
                .await
                .is_err()
        );
        assert!(
            AssessmentSchemeRepository::find_by_id(&repo, scheme.id)
                .await
                .unwrap()
                .is_some()
        );
        let another = DomainAssessmentScheme::default_school_monthly(org_id);
        assert!(
            AssessmentSchemeRepository::save(&repo, &ctx, &another)
                .await
                .is_err()
        );
        assert!(
            AssessmentSchemeRepository::find_by_id(&repo, another.id)
                .await
                .unwrap()
                .is_none()
        );
    }
}
