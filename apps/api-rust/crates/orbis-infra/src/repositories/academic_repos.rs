use async_trait::async_trait;
use orbis_app::ports::repositories::{
    SectionRepository, SectionSubjectRepository, SectionSummaryItem, SectionsSummary,
    SubjectRepository,
};
use orbis_domain::entities::{section::Section, section_subject::SectionSubject, subject::Subject};
use orbis_domain::errors::DomainError;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, JoinType,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, RelationTrait, Set, Statement,
    sea_query::{Expr, SimpleExpr},
};
use std::collections::HashMap;
use uuid::Uuid;

use crate::models::{
    section::{self, Entity as SectionEntity},
    section_subject::{self, Entity as SectionSubjectEntity},
    subject::{self, Entity as SubjectEntity},
};

pub struct AcademicRepoImpl {
    pub db: DatabaseConnection,
}

impl AcademicRepoImpl {
    async fn resolve_active_period_id(&self, org_id: Uuid) -> Result<Option<Uuid>, DomainError> {
        let backend = self.db.get_database_backend();
        let calendar = self
            .db
            .query_one(Statement::from_sql_and_values(
                backend,
                "SELECT id, current_period_id FROM academic_calendars WHERE org_id = $1 ORDER BY CASE WHEN status = 'active' THEN 0 ELSE 1 END, created_at DESC LIMIT 1",
                [org_id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        if let Some(cal) = calendar {
            let current_period_id = cal
                .try_get::<Option<Uuid>>("", "current_period_id")
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            if current_period_id.is_some() {
                return Ok(current_period_id);
            }
            let calendar_id: Uuid = cal
                .try_get("", "id")
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            let period = self
                .db
                .query_one(Statement::from_sql_and_values(
                    backend,
                    "SELECT id FROM academic_periods WHERE org_id = $1 AND calendar_id = $2 ORDER BY CASE WHEN status = 'active' THEN 0 ELSE 1 END, sort_order ASC, created_at ASC LIMIT 1",
                    [org_id.into(), calendar_id.into()],
                ))
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            if let Some(row) = period {
                return row
                    .try_get("", "id")
                    .map(Some)
                    .map_err(|e| DomainError::Internal(e.to_string()));
            }
        }

        let fallback = self
            .db
            .query_one(Statement::from_sql_and_values(
                backend,
                "SELECT id FROM academic_periods WHERE org_id = $1 ORDER BY CASE WHEN status = 'active' THEN 0 ELSE 1 END, sort_order ASC, created_at ASC LIMIT 1",
                [org_id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        fallback
            .map(|row| row.try_get("", "id"))
            .transpose()
            .map_err(|e| DomainError::Internal(e.to_string()))
    }
}

fn subject_sort_order_expr() -> SimpleExpr {
    Expr::col((subject::Entity, subject::Column::SortOrder)).if_null(i32::MAX)
}

fn order_section_subjects_by_subject(
    query: sea_orm::Select<SectionSubjectEntity>,
) -> sea_orm::Select<SectionSubjectEntity> {
    query
        .join(JoinType::LeftJoin, section_subject::Relation::Subject.def())
        .order_by_asc(subject_sort_order_expr())
        .order_by_asc(Expr::col((subject::Entity, subject::Column::Name)))
        .order_by_asc(Expr::col((subject::Entity, subject::Column::Code)))
        .order_by_asc(section_subject::Column::CreatedAt)
}

#[async_trait]
impl SubjectRepository for AcademicRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Subject>, DomainError> {
        let model = SubjectEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_subject_model_to_domain))
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<Subject>, DomainError> {
        let models = SubjectEntity::find()
            .filter(subject::Column::OrgId.eq(org_id))
            .order_by_asc(subject_sort_order_expr())
            .order_by_asc(subject::Column::Name)
            .order_by_asc(subject::Column::Code)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_subject_model_to_domain)
            .collect())
    }

    async fn list(
        &self,
        org_id: Uuid,
        filter: orbis_domain::queries::filters::SubjectFilter,
    ) -> Result<orbis_domain::queries::filters::PaginatedList<Subject>, DomainError> {
        let mut query = SubjectEntity::find().filter(subject::Column::OrgId.eq(org_id));
        if let Some(is_active) = filter.is_active {
            query = query.filter(subject::Column::IsActive.eq(is_active));
        }
        if let Some(ref s) = filter.search {
            if !s.is_empty() {
                let pat = format!("%{}%", s);
                query = query.filter(
                    subject::Column::Name
                        .like(&pat)
                        .or(subject::Column::Code.like(&pat)),
                );
            }
        }
        query = query
            .order_by_asc(subject_sort_order_expr())
            .order_by_asc(subject::Column::Name)
            .order_by_asc(subject::Column::Code);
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
        let items = rows.into_iter().map(map_subject_model_to_domain).collect();
        Ok(orbis_domain::queries::filters::PaginatedList::new(
            items,
            total_count,
            page,
            page_size,
        ))
    }

    async fn save(&self, subject: &Subject) -> Result<(), DomainError> {
        let active = subject::ActiveModel {
            id: Set(subject.id),
            org_id: Set(subject.org_id),
            unit_id: Set(subject.unit_id),
            code: Set(subject.code.clone()),
            name: Set(subject.name.clone()),
            name_ar: Set(subject.name_ar.clone()),
            description: Set(subject.description.clone()),
            subject_type: Set(subject.subject_type.clone()),
            is_core: Set(subject.is_core),
            is_elective: Set(subject.is_elective),
            credit_units: Set(subject.credit_units),
            workload_units: Set(subject.workload_units),
            theory_hours: Set(subject.theory_hours),
            practical_hours: Set(subject.practical_hours),
            is_lab_required: Set(subject.is_lab_required),
            max_students_per_section: Set(subject.max_students_per_section.map(|v| v as i32)),
            color: Set(subject.color.clone()),
            icon: Set(subject.icon.clone()),
            sort_order: Set(subject.sort_order),
            default_scheme_id: Set(subject.default_scheme_id),
            is_active: Set(subject.is_active),
            created_at: Set(subject.created_at),
            updated_at: Set(subject.updated_at),
        };

        if SubjectEntity::find_by_id(subject.id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
            .is_some()
        {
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
}

#[async_trait]
impl SectionRepository for AcademicRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Section>, DomainError> {
        let model = SectionEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_section_model_to_domain))
    }

    async fn find_by_period(&self, period_id: Uuid) -> Result<Vec<Section>, DomainError> {
        let section_subjects = SectionSubjectEntity::find()
            .filter(section_subject::Column::PeriodId.eq(period_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let section_ids: Vec<Uuid> = section_subjects.into_iter().map(|s| s.section_id).collect();
        let models = SectionEntity::find()
            .filter(section::Column::Id.is_in(section_ids))
            .filter(section::Column::IsDeleted.eq(false))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_section_model_to_domain)
            .collect())
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<Section>, DomainError> {
        let models = SectionEntity::find()
            .filter(section::Column::OrgId.eq(org_id))
            .filter(section::Column::IsDeleted.eq(false))
            .order_by_asc(section::Column::Level)
            .order_by_asc(section::Column::Track)
            .order_by_asc(section::Column::Code)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_section_model_to_domain)
            .collect())
    }

    async fn find_deleted_by_org(&self, org_id: Uuid) -> Result<Vec<Section>, DomainError> {
        let models = SectionEntity::find()
            .filter(section::Column::OrgId.eq(org_id))
            .filter(section::Column::IsDeleted.eq(true))
            .order_by_desc(section::Column::UpdatedAt)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_section_model_to_domain)
            .collect())
    }

    async fn list(
        &self,
        org_id: Uuid,
        filter: orbis_domain::queries::filters::SectionFilter,
    ) -> Result<orbis_domain::queries::filters::PaginatedList<Section>, DomainError> {
        let mut query = SectionEntity::find()
            .filter(section::Column::OrgId.eq(org_id))
            .filter(section::Column::IsDeleted.eq(false));
        if let Some(period_id) = filter.period_id {
            let section_subjects = SectionSubjectEntity::find()
                .filter(section_subject::Column::PeriodId.eq(period_id))
                .all(&self.db)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            let section_ids: Vec<Uuid> =
                section_subjects.into_iter().map(|s| s.section_id).collect();
            query = query.filter(section::Column::Id.is_in(section_ids));
        }
        if let Some(ref lvl) = filter.level {
            query = query.filter(section::Column::Level.eq(lvl.clone()));
        }
        query = query
            .order_by_asc(section::Column::Level)
            .order_by_asc(section::Column::Track)
            .order_by_asc(section::Column::Code);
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
        let items = rows.into_iter().map(map_section_model_to_domain).collect();
        Ok(orbis_domain::queries::filters::PaginatedList::new(
            items,
            total_count,
            page,
            page_size,
        ))
    }

    async fn get_summary(
        &self,
        org_id: Uuid,
        period_id: Option<Uuid>,
    ) -> Result<SectionsSummary, DomainError> {
        let resolved_period_id = match period_id {
            Some(pid) => Some(pid),
            None => self.resolve_active_period_id(org_id).await?,
        };

        let models = SectionEntity::find()
            .filter(section::Column::OrgId.eq(org_id))
            .filter(section::Column::IsDeleted.eq(false))
            .order_by_asc(section::Column::Level)
            .order_by_asc(section::Column::Track)
            .order_by_asc(section::Column::Code)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let backend = self.db.get_database_backend();
        let org_agg_stmt = Statement::from_sql_and_values(
            backend,
            r#"
            SELECT
                (SELECT COUNT(*) FROM subjects WHERE org_id = $1) AS total_subjects,
                (SELECT COUNT(*) FROM rooms WHERE org_id = $1) AS total_rooms,
                (SELECT COALESCE(SUM(capacity), 0) FROM rooms WHERE org_id = $1) AS rooms_capacity,
                (SELECT COALESCE(SUM(COALESCE(capacity, 0)), 0) FROM org_units WHERE org_id = $1 AND is_active = TRUE) AS branch_capacity
            "#,
            [org_id.into()],
        );
        let org_agg_row = self
            .db
            .query_one(org_agg_stmt)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let read_count =
            |row: &Option<sea_orm::QueryResult>, col: &str| -> Result<u64, DomainError> {
                let Some(r) = row.as_ref() else {
                    return Ok(0);
                };
                let cnt: i64 = r
                    .try_get("", col)
                    .map_err(|e| DomainError::Internal(e.to_string()))?;
                Ok(u64::try_from(cnt).unwrap_or(0))
            };
        let total_subjects = read_count(&org_agg_row, "total_subjects")?;
        let total_rooms = read_count(&org_agg_row, "total_rooms")?;
        let rooms_capacity = read_count(&org_agg_row, "rooms_capacity")?;
        let branch_capacity = read_count(&org_agg_row, "branch_capacity")?;

        if models.is_empty() {
            return Ok(SectionsSummary {
                period_id: resolved_period_id,
                total_enrolled_students: 0,
                total_capacity: 0,
                branch_capacity,
                effective_capacity: branch_capacity,
                occupancy_rate: 0.0,
                total_subjects,
                total_rooms,
                rooms_capacity,
                items: Vec::new(),
            });
        }

        let mut student_counts: HashMap<Uuid, u64> = HashMap::new();
        let mut subject_counts: HashMap<Uuid, u64> = HashMap::new();
        let mut total_enrolled_students: u64 = 0;

        if let Some(pid) = resolved_period_id {
            let student_counts_stmt = Statement::from_sql_and_values(
                backend,
                r#"
                WITH RECURSIVE period_tree AS (
                    SELECT id FROM academic_periods
                    WHERE org_id = $1 AND id = $2
                    UNION ALL
                    SELECT p.id FROM academic_periods p
                    INNER JOIN period_tree pt ON p.parent_id = pt.id
                    WHERE p.org_id = $1
                )
                SELECT e.section_id, COUNT(DISTINCT e.student_id) AS cnt
                FROM enrollments e
                JOIN students s ON s.id = e.student_id
                WHERE e.org_id = $1
                  AND e.period_id IN (SELECT id FROM period_tree)
                  AND e.section_id IS NOT NULL
                  AND e.status IN ('active', 'pending_approval')
                  AND s.status = 'active'
                  AND s.is_deleted = FALSE
                GROUP BY e.section_id
                "#,
                [org_id.into(), pid.into()],
            );
            let subject_counts_stmt = Statement::from_sql_and_values(
                backend,
                r#"
                WITH RECURSIVE period_tree AS (
                    SELECT id FROM academic_periods
                    WHERE org_id = $1 AND id = $2
                    UNION ALL
                    SELECT p.id FROM academic_periods p
                    INNER JOIN period_tree pt ON p.parent_id = pt.id
                    WHERE p.org_id = $1
                )
                SELECT section_id, COUNT(*) AS cnt
                FROM section_subjects
                WHERE org_id = $1
                  AND period_id IN (SELECT id FROM period_tree)
                  AND is_active = TRUE
                GROUP BY section_id
                "#,
                [org_id.into(), pid.into()],
            );
            let total_students_stmt = Statement::from_sql_and_values(
                backend,
                r#"
                WITH RECURSIVE period_tree AS (
                    SELECT id FROM academic_periods
                    WHERE org_id = $1 AND id = $2
                    UNION ALL
                    SELECT p.id FROM academic_periods p
                    INNER JOIN period_tree pt ON p.parent_id = pt.id
                    WHERE p.org_id = $1
                )
                SELECT COUNT(DISTINCT e.student_id) AS cnt
                FROM enrollments e
                JOIN students s ON s.id = e.student_id
                WHERE e.org_id = $1
                  AND e.period_id IN (SELECT id FROM period_tree)
                  AND e.status IN ('active', 'pending_approval')
                  AND s.status = 'active'
                  AND s.is_deleted = FALSE
                "#,
                [org_id.into(), pid.into()],
            );

            let (student_rows, subject_rows, total_row) = tokio::try_join!(
                self.db.query_all(student_counts_stmt),
                self.db.query_all(subject_counts_stmt),
                self.db.query_one(total_students_stmt),
            )
            .map_err(|e| DomainError::Internal(e.to_string()))?;

            for row in student_rows {
                let section_id: Uuid = row
                    .try_get("", "section_id")
                    .map_err(|e| DomainError::Internal(e.to_string()))?;
                let cnt: i64 = row
                    .try_get("", "cnt")
                    .map_err(|e| DomainError::Internal(e.to_string()))?;
                student_counts.insert(section_id, u64::try_from(cnt).unwrap_or(0));
            }

            for row in subject_rows {
                let section_id: Uuid = row
                    .try_get("", "section_id")
                    .map_err(|e| DomainError::Internal(e.to_string()))?;
                let cnt: i64 = row
                    .try_get("", "cnt")
                    .map_err(|e| DomainError::Internal(e.to_string()))?;
                subject_counts.insert(section_id, u64::try_from(cnt).unwrap_or(0));
            }

            if let Some(row) = total_row {
                let cnt: i64 = row
                    .try_get("", "cnt")
                    .map_err(|e| DomainError::Internal(e.to_string()))?;
                total_enrolled_students = u64::try_from(cnt).unwrap_or(0);
            }
        }

        let total_capacity: u64 = models
            .iter()
            .filter(|m| m.is_active)
            .map(|m| u64::try_from(m.capacity.unwrap_or(0).max(0)).unwrap_or(0))
            .sum();
        let effective_capacity = if total_capacity > 0 {
            total_capacity
        } else {
            branch_capacity
        };
        let occupancy_rate = if effective_capacity > 0 {
            (total_enrolled_students as f64 / effective_capacity as f64 * 100.0).round()
        } else {
            0.0
        };

        let items = models
            .into_iter()
            .map(|model| {
                let section = map_section_model_to_domain(model);
                let active_students = student_counts.get(&section.id).copied().unwrap_or(0);
                let subject_count = subject_counts.get(&section.id).copied().unwrap_or(0);
                SectionSummaryItem {
                    section,
                    active_students,
                    subject_count,
                }
            })
            .collect();

        Ok(SectionsSummary {
            period_id: resolved_period_id,
            total_enrolled_students,
            total_capacity,
            branch_capacity,
            effective_capacity,
            occupancy_rate,
            total_subjects,
            total_rooms,
            rooms_capacity,
            items,
        })
    }

    async fn save(&self, section: &Section) -> Result<(), DomainError> {
        let active = section::ActiveModel {
            id: Set(section.id),
            org_id: Set(section.org_id),
            org_unit_id: Set(section.org_unit_id),
            section_type: Set(section.section_type.clone()),
            code: Set(section.code.clone()),
            name: Set(section.name.clone()),
            name_ar: Set(section.name_ar.clone()),
            level: Set(section.level.clone()),
            track: Set(section.track.clone()),
            capacity: Set(section.capacity),
            color: Set(section.color.clone()),
            assessment_scheme_id: Set(section.assessment_scheme_id),
            is_active: Set(section.is_active),
            is_deleted: Set(section.is_deleted),
            deleted_at: Set(section.deleted_at),
            created_at: Set(section.created_at),
            updated_at: Set(section.updated_at),
        };

        if SectionEntity::find_by_id(section.id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
            .is_some()
        {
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
}

#[async_trait]
impl SectionSubjectRepository for AcademicRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<SectionSubject>, DomainError> {
        let model = SectionSubjectEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_section_subject_model_to_domain))
    }

    async fn find_by_section_subject_period(
        &self,
        section_id: Uuid,
        subject_id: Uuid,
        period_id: Uuid,
    ) -> Result<Option<SectionSubject>, DomainError> {
        let model = SectionSubjectEntity::find()
            .filter(section_subject::Column::SectionId.eq(section_id))
            .filter(section_subject::Column::SubjectId.eq(subject_id))
            .filter(section_subject::Column::PeriodId.eq(period_id))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_section_subject_model_to_domain))
    }

    async fn find_by_section(&self, section_id: Uuid) -> Result<Vec<SectionSubject>, DomainError> {
        let models = order_section_subjects_by_subject(
            SectionSubjectEntity::find().filter(section_subject::Column::SectionId.eq(section_id)),
        )
        .all(&self.db)
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_section_subject_model_to_domain)
            .collect())
    }

    async fn find_by_section_and_period(
        &self,
        section_id: Uuid,
        period_id: Uuid,
    ) -> Result<Vec<SectionSubject>, DomainError> {
        let models = order_section_subjects_by_subject(
            SectionSubjectEntity::find()
                .filter(section_subject::Column::SectionId.eq(section_id))
                .filter(section_subject::Column::PeriodId.eq(period_id)),
        )
        .all(&self.db)
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_section_subject_model_to_domain)
            .collect())
    }

    async fn find_by_period(&self, period_id: Uuid) -> Result<Vec<SectionSubject>, DomainError> {
        let models = order_section_subjects_by_subject(
            SectionSubjectEntity::find().filter(section_subject::Column::PeriodId.eq(period_id)),
        )
        .all(&self.db)
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_section_subject_model_to_domain)
            .collect())
    }

    async fn find_by_teacher(
        &self,
        teacher_id: Uuid,
        period_id: Uuid,
    ) -> Result<Vec<SectionSubject>, DomainError> {
        let models = order_section_subjects_by_subject(
            SectionSubjectEntity::find()
                .filter(
                    section_subject::Column::InstructorId
                        .eq(teacher_id)
                        .or(section_subject::Column::AssistantInstructorId.eq(teacher_id))
                        .or(section_subject::Column::SubstituteInstructorId.eq(teacher_id)),
                )
                .filter(section_subject::Column::PeriodId.eq(period_id)),
        )
        .all(&self.db)
        .await
        .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_section_subject_model_to_domain)
            .collect())
    }

    async fn list(
        &self,
        org_id: Uuid,
        filter: orbis_domain::queries::filters::SectionSubjectFilter,
    ) -> Result<orbis_domain::queries::filters::PaginatedList<SectionSubject>, DomainError> {
        let mut query =
            SectionSubjectEntity::find().filter(section_subject::Column::OrgId.eq(org_id));
        if let Some(class_id) = filter.section_id {
            query = query.filter(section_subject::Column::SectionId.eq(class_id));
        }
        if let Some(subject_id) = filter.subject_id {
            query = query.filter(section_subject::Column::SubjectId.eq(subject_id));
        }
        if let Some(period_id) = filter.period_id {
            query = query.filter(section_subject::Column::PeriodId.eq(period_id));
        }
        if let Some(teacher_id) = filter.teacher_id {
            query = query.filter(
                section_subject::Column::InstructorId
                    .eq(teacher_id)
                    .or(section_subject::Column::AssistantInstructorId.eq(teacher_id))
                    .or(section_subject::Column::SubstituteInstructorId.eq(teacher_id)),
            );
        }
        query = order_section_subjects_by_subject(query);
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
            .map(map_section_subject_model_to_domain)
            .collect();
        Ok(orbis_domain::queries::filters::PaginatedList::new(
            items,
            total_count,
            page,
            page_size,
        ))
    }

    async fn has_dependencies(&self, id: Uuid) -> Result<bool, DomainError> {
        use crate::models::{attendance, exam_schedule, grade, scheduled_lesson};
        use sea_orm::QuerySelect;

        let (lessons, grades, attendances, exams) = tokio::try_join!(
            scheduled_lesson::Entity::find()
                .select_only()
                .column(scheduled_lesson::Column::Id)
                .filter(scheduled_lesson::Column::SectionSubjectId.eq(id))
                .count(&self.db),
            grade::Entity::find()
                .select_only()
                .column(grade::Column::Id)
                .filter(grade::Column::SectionSubjectId.eq(id))
                .count(&self.db),
            attendance::Entity::find()
                .select_only()
                .column(attendance::Column::Id)
                .filter(attendance::Column::SectionSubjectId.eq(Some(id)))
                .count(&self.db),
            exam_schedule::Entity::find()
                .select_only()
                .column(exam_schedule::Column::Id)
                .filter(exam_schedule::Column::SectionSubjectId.eq(id))
                .count(&self.db),
        )
        .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(lessons > 0 || grades > 0 || attendances > 0 || exams > 0)
    }

    async fn delete(&self, id: Uuid) -> Result<(), DomainError> {
        SectionSubjectEntity::delete_by_id(id)
            .exec(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(())
    }

    async fn save(&self, section_subject: &SectionSubject) -> Result<(), DomainError> {
        let now = chrono::Utc::now();
        let active = section_subject::ActiveModel {
            id: Set(section_subject.id),
            org_id: Set(section_subject.org_id),
            section_id: Set(section_subject.section_id),
            subject_id: Set(section_subject.subject_id),
            period_id: Set(section_subject.period_id),
            instructor_id: Set(section_subject.instructor_id),
            assistant_instructor_id: Set(section_subject.assistant_instructor_id),
            substitute_instructor_id: Set(section_subject.substitute_instructor_id),
            scheme_id: Set(section_subject.scheme_id),
            weekly_hours: Set(section_subject.weekly_hours),
            theory_hours: Set(section_subject.theory_hours),
            practical_hours: Set(section_subject.practical_hours),
            assessment_config: Set(section_subject.assessment_config.clone()),
            grade_groups: Set(section_subject.grade_groups.clone()),
            capacity: Set(section_subject.capacity),
            status: Set(section_subject.status.clone()),
            is_active: Set(section_subject.is_active),
            created_at: Set(section_subject.created_at.unwrap_or(now)),
            updated_at: Set(section_subject.updated_at.unwrap_or(now)),
        };

        if SectionSubjectEntity::find_by_id(section_subject.id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
            .is_some()
        {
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
}

fn map_subject_model_to_domain(m: subject::Model) -> Subject {
    Subject {
        id: m.id,
        org_id: m.org_id,
        unit_id: m.unit_id,
        code: m.code,
        name: m.name,
        name_ar: m.name_ar,
        description: m.description,
        subject_type: m.subject_type,
        is_core: m.is_core,
        is_elective: m.is_elective,
        credit_units: m.credit_units,
        workload_units: m.workload_units,
        theory_hours: m.theory_hours,
        practical_hours: m.practical_hours,
        is_lab_required: m.is_lab_required,
        max_students_per_section: m.max_students_per_section.map(|v| v as u32),
        color: m.color,
        icon: m.icon,
        sort_order: m.sort_order,
        default_scheme_id: m.default_scheme_id,
        is_active: m.is_active,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

fn map_section_model_to_domain(m: section::Model) -> Section {
    Section {
        id: m.id,
        org_id: m.org_id,
        org_unit_id: m.org_unit_id,
        section_type: m.section_type,
        code: m.code,
        name: m.name,
        name_ar: m.name_ar,
        level: m.level,
        track: m.track,
        capacity: m.capacity,
        color: m.color,
        assessment_scheme_id: m.assessment_scheme_id,
        is_active: m.is_active,
        is_deleted: m.is_deleted,
        deleted_at: m.deleted_at,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

fn map_section_subject_model_to_domain(m: section_subject::Model) -> SectionSubject {
    SectionSubject {
        id: m.id,
        org_id: m.org_id,
        section_id: m.section_id,
        subject_id: m.subject_id,
        period_id: m.period_id,
        instructor_id: m.instructor_id,
        assistant_instructor_id: m.assistant_instructor_id,
        substitute_instructor_id: m.substitute_instructor_id,
        scheme_id: m.scheme_id,
        weekly_hours: m.weekly_hours,
        theory_hours: m.theory_hours,
        practical_hours: m.practical_hours,
        assessment_config: m.assessment_config,
        grade_groups: m.grade_groups,
        capacity: m.capacity,
        status: m.status,
        is_active: m.is_active,
        created_at: Some(m.created_at),
        updated_at: Some(m.updated_at),
    }
}

#[async_trait]
impl orbis_app::ports::repositories::PrerequisiteRepository for AcademicRepoImpl {
    async fn find_by_subject(
        &self,
        subject_id: Uuid,
    ) -> Result<Vec<orbis_domain::entities::prerequisite::Prerequisite>, DomainError> {
        let models = crate::models::prerequisite::Entity::find()
            .filter(crate::models::prerequisite::Column::SubjectId.eq(subject_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(models
            .into_iter()
            .map(|m| orbis_domain::entities::prerequisite::Prerequisite {
                id: m.id,
                org_id: m.org_id,
                subject_id: m.subject_id,
                prerequisite_subject_id: m.prerequisite_subject_id,
                requirement_type: m.requirement_type,
                min_grade: m.min_grade,
                min_score: m.min_score,
            })
            .collect())
    }

    async fn find_by_org(
        &self,
        org_id: Uuid,
    ) -> Result<Vec<orbis_domain::entities::prerequisite::Prerequisite>, DomainError> {
        let models = crate::models::prerequisite::Entity::find()
            .filter(crate::models::prerequisite::Column::OrgId.eq(org_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(models
            .into_iter()
            .map(|m| orbis_domain::entities::prerequisite::Prerequisite {
                id: m.id,
                org_id: m.org_id,
                subject_id: m.subject_id,
                prerequisite_subject_id: m.prerequisite_subject_id,
                requirement_type: m.requirement_type,
                min_grade: m.min_grade,
                min_score: m.min_score,
            })
            .collect())
    }

    async fn save(
        &self,
        prereq: &orbis_domain::entities::prerequisite::Prerequisite,
    ) -> Result<(), DomainError> {
        let now = chrono::Utc::now();
        let active = crate::models::prerequisite::ActiveModel {
            id: Set(prereq.id),
            org_id: Set(prereq.org_id),
            subject_id: Set(prereq.subject_id),
            prerequisite_subject_id: Set(prereq.prerequisite_subject_id),
            requirement_type: Set(prereq.requirement_type.clone()),
            min_grade: Set(prereq.min_grade.clone()),
            min_score: Set(prereq.min_score),
            created_at: Set(now),
            updated_at: Set(now),
        };

        if crate::models::prerequisite::Entity::find_by_id(prereq.id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
            .is_some()
        {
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

    async fn delete(&self, id: Uuid) -> Result<(), DomainError> {
        crate::models::prerequisite::Entity::delete_by_id(id)
            .exec(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::{ConnectionTrait, Database};

    async fn setup_sqlite() -> DatabaseConnection {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        for sql in [
            "CREATE TABLE subjects (id BLOB PRIMARY KEY, org_id BLOB NOT NULL, unit_id BLOB, code TEXT NOT NULL, name TEXT NOT NULL, name_ar TEXT, description TEXT, subject_type TEXT NOT NULL, is_core INTEGER NOT NULL, is_elective INTEGER NOT NULL, credit_units REAL, workload_units REAL, theory_hours REAL, practical_hours REAL, is_lab_required INTEGER NOT NULL, max_students_per_section INTEGER, color TEXT, icon TEXT, sort_order INTEGER, default_scheme_id BLOB, is_active INTEGER NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL)",
            "CREATE TABLE section_subjects (id BLOB PRIMARY KEY, org_id BLOB NOT NULL, section_id BLOB NOT NULL, subject_id BLOB NOT NULL, period_id BLOB NOT NULL, instructor_id BLOB, assistant_instructor_id BLOB, substitute_instructor_id BLOB, scheme_id BLOB, weekly_hours INTEGER, theory_hours INTEGER, practical_hours INTEGER, assessment_config TEXT, grade_groups TEXT, capacity INTEGER, status TEXT NOT NULL, is_active INTEGER NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL)",
            "CREATE TABLE scheduled_lessons (id BLOB PRIMARY KEY, section_subject_id BLOB NOT NULL)",
            "CREATE TABLE grades (id BLOB PRIMARY KEY, section_subject_id BLOB NOT NULL)",
            "CREATE TABLE attendances (id BLOB PRIMARY KEY, section_subject_id BLOB)",
            "CREATE TABLE exam_schedules (id BLOB PRIMARY KEY, section_subject_id BLOB NOT NULL)",
        ] {
            db.execute(Statement::from_string(backend, sql))
                .await
                .unwrap();
        }
        db
    }

    fn make_subject(org_id: Uuid, code: &str, name: &str, sort_order: Option<i32>) -> Subject {
        let now = chrono::Utc::now();
        Subject {
            id: Uuid::new_v4(),
            org_id,
            unit_id: None,
            code: code.to_string(),
            name: name.to_string(),
            name_ar: None,
            description: None,
            subject_type: "subject".to_string(),
            is_core: true,
            is_elective: false,
            credit_units: None,
            workload_units: None,
            theory_hours: None,
            practical_hours: None,
            is_lab_required: false,
            max_students_per_section: None,
            color: None,
            icon: None,
            sort_order,
            default_scheme_id: None,
            is_active: true,
            created_at: now,
            updated_at: now,
        }
    }

    #[tokio::test]
    async fn subjects_and_section_subjects_order_by_sort_order_with_nulls_last() {
        let db = setup_sqlite().await;
        let repo = AcademicRepoImpl { db };
        let org_id = Uuid::new_v4();
        let section_id = Uuid::new_v4();
        let period_id = Uuid::new_v4();

        let s_unordered = make_subject(org_id, "ART", "Art", None);
        let s_second = make_subject(org_id, "ARB", "Arabic", Some(2));
        let s_first = make_subject(org_id, "QUR", "Quran", Some(1));

        for s in [&s_unordered, &s_second, &s_first] {
            SubjectRepository::save(&repo, s).await.unwrap();
        }

        let listed_subjects = SubjectRepository::find_by_org(&repo, org_id).await.unwrap();
        let subject_codes: Vec<&str> = listed_subjects.iter().map(|s| s.code.as_str()).collect();
        assert_eq!(subject_codes, vec!["QUR", "ARB", "ART"]);

        let now = chrono::Utc::now();
        for s in [&s_unordered, &s_second, &s_first] {
            let ss = SectionSubject {
                id: Uuid::new_v4(),
                org_id,
                section_id,
                subject_id: s.id,
                period_id,
                instructor_id: None,
                assistant_instructor_id: None,
                substitute_instructor_id: None,
                scheme_id: None,
                weekly_hours: Some(3),
                theory_hours: None,
                practical_hours: None,
                assessment_config: None,
                grade_groups: None,
                capacity: None,
                status: "active".to_string(),
                is_active: true,
                created_at: Some(now),
                updated_at: Some(now),
            };
            SectionSubjectRepository::save(&repo, &ss).await.unwrap();
        }

        let ordered_offerings =
            SectionSubjectRepository::find_by_section_and_period(&repo, section_id, period_id)
                .await
                .unwrap();
        let offering_subject_ids: Vec<Uuid> =
            ordered_offerings.iter().map(|o| o.subject_id).collect();
        assert_eq!(
            offering_subject_ids,
            vec![s_first.id, s_second.id, s_unordered.id]
        );

        assert!(
            !SectionSubjectRepository::has_dependencies(&repo, ordered_offerings[0].id)
                .await
                .unwrap()
        );
        SectionSubjectRepository::delete(&repo, ordered_offerings[0].id)
            .await
            .unwrap();
        assert_eq!(
            SectionSubjectRepository::find_by_section_and_period(&repo, section_id, period_id)
                .await
                .unwrap()
                .len(),
            2
        );
    }
}
