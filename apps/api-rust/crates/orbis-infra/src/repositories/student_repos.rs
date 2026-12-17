use async_trait::async_trait;
use orbis_app::context::RequestContext;
use orbis_app::ports::repositories::{
    EnrollmentBillingStatus, EnrollmentRepository, EnrollmentSaveResult, StudentGuardianRepository,
    StudentRepository,
};
use orbis_domain::entities::enrollment::{
    Enrollment as DomainEnrollment, EnrollmentStatus, StudyMode,
};
use orbis_domain::entities::person::Person as DomainPerson;
use orbis_domain::entities::settings::{
    StudentSortCriterion, StudentSortDirection, StudentSortField,
};
use orbis_domain::entities::student::{
    AcademicStanding, Student as DomainStudent, StudentDetail, StudentStatus,
};
use orbis_domain::entities::student_guardian::StudentGuardian as DomainStudentGuardian;
use orbis_domain::errors::DomainError;
use orbis_domain::events::DomainEvent;
use orbis_domain::queries::filters::{EnrollmentFilter, PaginatedList, StudentFilter};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, EntityTrait,
    Order, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, QueryTrait, Set, TransactionTrait,
    sea_query::{Expr, Func, SimpleExpr},
};
use uuid::Uuid;

use crate::models::{
    academic_period::{self, Entity as AcademicPeriodEntity},
    enrollment::{self, Entity as EnrollmentEntity},
    person::{self, Entity as PersonEntity},
    section::{self, Entity as SectionEntity},
    student::{self, Entity as StudentEntity},
    student_guardian::{self, Entity as StudentGuardianEntity},
};

pub struct StudentRepoImpl {
    pub db: DatabaseConnection,
}

async fn save_student_with_event<C: ConnectionTrait>(
    connection: &C,
    student: &DomainStudent,
    ctx: &RequestContext,
    event: &DomainEvent,
) -> Result<(), DomainError> {
    let active = student_to_active_model(student);
    if StudentEntity::find_by_id(student.id)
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
    super::domain_event_persistence::insert_event(
        connection,
        ctx,
        event,
        student.org_id,
        "student",
        Some(student.id),
        student.org_unit_id,
    )
    .await
}

fn person_name_sort_expr(ar_col: person::Column, en_col: person::Column) -> SimpleExpr {
    Expr::cust_with_exprs(
        "LOWER(COALESCE(NULLIF(TRIM($1), ''), NULLIF(TRIM($2), ''), ''))",
        [
            Expr::col((person::Entity, ar_col)).into(),
            Expr::col((person::Entity, en_col)).into(),
        ],
    )
}

fn student_number_length_expr() -> SimpleExpr {
    Expr::cust_with_exprs(
        "LENGTH($1)",
        [Expr::col((student::Entity, student::Column::StudentNumber)).into()],
    )
}

fn student_section_sort_expr() -> SimpleExpr {
    Expr::cust_with_exprs(
        "COALESCE((SELECT COALESCE(NULLIF(TRIM(sec.name_ar), ''), NULLIF(TRIM(sec.name), ''), sec.code, '') FROM enrollments e JOIN sections sec ON sec.id = e.section_id WHERE e.student_id = $1 AND e.org_id = $2 AND e.status IN ('active', 'pending_approval') ORDER BY e.created_at DESC LIMIT 1), '')",
        [
            Expr::col((student::Entity, student::Column::Id)).into(),
            Expr::col((student::Entity, student::Column::OrgId)).into(),
        ],
    )
}

#[async_trait]
impl StudentRepository for StudentRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainStudent>, DomainError> {
        let model = StudentEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_student_model_to_domain))
    }

    async fn find_by_ids(&self, ids: &[Uuid]) -> Result<Vec<DomainStudent>, DomainError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let models = StudentEntity::find()
            .filter(student::Column::Id.is_in(ids.iter().copied()))
            .all(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_student_model_to_domain)
            .collect())
    }

    async fn find_by_user_id(
        &self,
        org_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<DomainStudent>, DomainError> {
        let model = StudentEntity::find()
            .filter(student::Column::OrgId.eq(org_id))
            .filter(student::Column::UserId.eq(user_id))
            .filter(student::Column::IsDeleted.eq(false))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_student_model_to_domain))
    }

    async fn find_detail_by_id(&self, id: Uuid) -> Result<Option<StudentDetail>, DomainError> {
        let pair = StudentEntity::find_by_id(id)
            .find_also_related(PersonEntity)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        if let Some((sm, Some(pm))) = pair {
            Ok(Some(StudentDetail {
                student: map_student_model_to_domain(sm),
                person: map_person_model_to_domain(pm),
            }))
        } else {
            Ok(None)
        }
    }

    async fn find_details_by_ids(&self, ids: &[Uuid]) -> Result<Vec<StudentDetail>, DomainError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let pairs = StudentEntity::find()
            .filter(student::Column::Id.is_in(ids.iter().copied()))
            .find_also_related(PersonEntity)
            .all(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(pairs
            .into_iter()
            .filter_map(|(student, person)| {
                person.map(|person| StudentDetail {
                    student: map_student_model_to_domain(student),
                    person: map_person_model_to_domain(person),
                })
            })
            .collect())
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DomainStudent>, DomainError> {
        let models = StudentEntity::find()
            .filter(student::Column::OrgId.eq(org_id))
            .filter(student::Column::IsDeleted.eq(false))
            .order_by_asc(student_number_length_expr())
            .order_by_asc(student::Column::StudentNumber)
            .order_by_asc(student::Column::Id)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_student_model_to_domain)
            .collect())
    }

    async fn find_deleted_by_org(&self, org_id: Uuid) -> Result<Vec<StudentDetail>, DomainError> {
        let pairs = StudentEntity::find()
            .filter(student::Column::OrgId.eq(org_id))
            .filter(student::Column::IsDeleted.eq(true))
            .order_by_desc(student::Column::UpdatedAt)
            .find_also_related(PersonEntity)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(pairs
            .into_iter()
            .filter_map(|(sm, pm)| {
                pm.map(|person| StudentDetail {
                    student: map_student_model_to_domain(sm),
                    person: map_person_model_to_domain(person),
                })
            })
            .collect())
    }

    async fn list(
        &self,
        org_id: Uuid,
        filter: StudentFilter,
    ) -> Result<PaginatedList<StudentDetail>, DomainError> {
        let mut query = StudentEntity::find()
            .find_also_related(PersonEntity)
            .filter(student::Column::OrgId.eq(org_id))
            .filter(student::Column::IsDeleted.eq(false));

        if filter.period_id.is_some()
            || filter.section_id.is_some()
            || filter.enrollment_status.is_some()
            || filter.study_mode.is_some()
        {
            let mut enrollment_query =
                EnrollmentEntity::find().filter(enrollment::Column::OrgId.eq(org_id));
            if let Some(enrollment_status) = filter.enrollment_status {
                enrollment_query = enrollment_query
                    .filter(enrollment::Column::Status.eq(enrollment_status.to_string()));
            } else {
                enrollment_query = enrollment_query.filter(
                    enrollment::Column::Status
                        .is_in(["active".to_string(), "pending_approval".to_string()]),
                );
            }
            if let Some(study_mode) = filter.study_mode {
                enrollment_query = enrollment_query
                    .filter(enrollment::Column::StudyMode.eq(study_mode.to_string()));
            }
            if let Some(period_id) = filter.period_id {
                enrollment_query =
                    enrollment_query.filter(enrollment::Column::PeriodId.eq(period_id));
            }
            if let Some(section_id) = filter.section_id {
                enrollment_query =
                    enrollment_query.filter(enrollment::Column::SectionId.eq(section_id));
            }
            query = query.filter(
                student::Column::Id.in_subquery(
                    enrollment_query
                        .select_only()
                        .column(enrollment::Column::StudentId)
                        .into_query(),
                ),
            );
        }

        if let Some(status) = filter.status {
            query = query.filter(student::Column::Status.eq(status.to_string()));
        }

        if let Some(standing) = filter.standing {
            query = query.filter(student::Column::Standing.eq(standing.to_string()));
        }

        if let Some(ref s) = filter.search {
            let terms: Vec<_> = s
                .split_whitespace()
                .filter(|term| !term.is_empty())
                .collect();
            if !terms.is_empty() {
                fn lower_col_like<E: EntityTrait, C: ColumnTrait>(
                    entity: E,
                    col: C,
                    lower_pat: &str,
                ) -> SimpleExpr {
                    Expr::expr(Func::lower(Expr::col((entity, col)))).like(lower_pat)
                }
                let mut all_terms = Condition::all();
                for term in terms {
                    let lower_pat = format!("%{}%", term.to_lowercase());
                    let norm_term = orbis_domain::arabic::normalize_arabic(term);
                    let norm_pat = format!("%{}%", norm_term);
                    let mut term_cond = Condition::any()
                        .add(lower_col_like(
                            student::Entity,
                            student::Column::StudentNumber,
                            &lower_pat,
                        ))
                        .add(lower_col_like(
                            person::Entity,
                            person::Column::NationalId,
                            &lower_pat,
                        ))
                        .add(lower_col_like(
                            person::Entity,
                            person::Column::PassportNumber,
                            &lower_pat,
                        ))
                        .add(lower_col_like(
                            person::Entity,
                            person::Column::Email,
                            &lower_pat,
                        ))
                        .add(lower_col_like(
                            person::Entity,
                            person::Column::Phone,
                            &lower_pat,
                        ));
                    if !norm_term.is_empty() {
                        term_cond = term_cond.add(
                            Expr::col((person::Entity, person::Column::NormalizedName))
                                .like(&norm_pat),
                        );
                    }
                    all_terms = all_terms.add(term_cond);
                }
                query = query.filter(all_terms);
            }
        }

        let pagination = filter.pagination.unwrap_or_default();
        let page = pagination.page();
        let page_size = pagination.page_size();
        let sort_criteria = filter
            .sort_criteria
            .filter(|criteria| !criteria.is_empty())
            .unwrap_or_else(|| {
                vec![StudentSortCriterion {
                    field: pagination
                        .sort_by
                        .as_deref()
                        .and_then(StudentSortField::from_key)
                        .unwrap_or_default(),
                    direction: pagination
                        .sort_dir
                        .as_deref()
                        .and_then(StudentSortDirection::from_key)
                        .unwrap_or_default(),
                }]
            });

        for criterion in sort_criteria.iter().take(3) {
            let order = match criterion.direction {
                StudentSortDirection::Asc => Order::Asc,
                StudentSortDirection::Desc => Order::Desc,
            };
            query = match criterion.field {
                StudentSortField::StudentNumber => query
                    .order_by(student_number_length_expr(), order.clone())
                    .order_by(student::Column::StudentNumber, order),
                StudentSortField::Name => query.order_by(
                    Expr::expr(Func::coalesce([
                        Expr::col((person::Entity, person::Column::NormalizedName)).into(),
                        person_name_sort_expr(
                            person::Column::FirstNameAr,
                            person::Column::FirstName,
                        ),
                    ])),
                    order,
                ),
                StudentSortField::CreatedAt => query.order_by(student::Column::CreatedAt, order),
                StudentSortField::AdmittedAt => query.order_by(student::Column::AdmittedAt, order),
                StudentSortField::Status => query.order_by(student::Column::Status, order),
                StudentSortField::BirthDate => query.order_by(person::Column::BirthDate, order),
                StudentSortField::Gender => query.order_by(person::Column::Gender, order),
                StudentSortField::Section => query.order_by(student_section_sort_expr(), order),
            };
        }
        if !sort_criteria
            .iter()
            .any(|criterion| criterion.field == StudentSortField::StudentNumber)
        {
            query = query
                .order_by_asc(student_number_length_expr())
                .order_by_asc(student::Column::StudentNumber);
        }
        query = query.order_by_asc(student::Column::Id);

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
            .filter_map(|(sm, pm_opt)| {
                let pm = pm_opt.unwrap_or_else(|| person::Model {
                    id: sm.person_id,
                    org_id: Some(sm.org_id),
                    first_name: String::new(),
                    middle_name: None,
                    last_name: String::new(),
                    first_name_ar: None,
                    middle_name_ar: None,
                    last_name_ar: None,
                    display_name: None,
                    normalized_name: None,
                    national_id: None,
                    passport_number: None,
                    gender: None,
                    birth_date: None,
                    place_of_birth: None,
                    nationality: None,
                    blood_type: None,
                    marital_status: None,
                    medical_notes: None,
                    special_needs_notes: None,
                    phone: None,
                    email: None,
                    address: None,
                    avatar_url: None,
                    created_at: sm.created_at,
                    updated_at: sm.updated_at,
                });
                Some(StudentDetail {
                    student: map_student_model_to_domain(sm),
                    person: map_person_model_to_domain(pm),
                })
            })
            .collect();

        Ok(PaginatedList::new(items, total_count, page, page_size))
    }

    async fn find_by_student_number(
        &self,
        org_id: Uuid,
        number: &str,
    ) -> Result<Option<DomainStudent>, DomainError> {
        let model = StudentEntity::find()
            .filter(student::Column::OrgId.eq(org_id))
            .filter(student::Column::StudentNumber.eq(number))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_student_model_to_domain))
    }

    async fn find_by_student_numbers(
        &self,
        org_id: Uuid,
        numbers: &[String],
    ) -> Result<Vec<DomainStudent>, DomainError> {
        if numbers.is_empty() {
            return Ok(Vec::new());
        }
        let normalized: Vec<String> = numbers
            .iter()
            .map(|number| number.trim().to_owned())
            .collect();
        let mut students = Vec::new();
        for numbers_chunk in normalized.chunks(500) {
            let models = StudentEntity::find()
                .filter(student::Column::OrgId.eq(org_id))
                .filter(student::Column::StudentNumber.is_in(numbers_chunk.to_vec()))
                .all(&self.db)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            students.extend(models.into_iter().map(map_student_model_to_domain));
        }
        Ok(students)
    }

    async fn find_by_national_id(
        &self,
        org_id: Uuid,
        national_id: &str,
    ) -> Result<Option<DomainStudent>, DomainError> {
        let person = crate::models::person::Entity::find()
            .filter(crate::models::person::Column::OrgId.eq(Some(org_id)))
            .filter(crate::models::person::Column::NationalId.eq(Some(national_id.to_string())))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if let Some(p) = person {
            self.find_by_person_id(p.id).await
        } else {
            Ok(None)
        }
    }

    async fn find_by_person_id(
        &self,
        person_id: Uuid,
    ) -> Result<Option<DomainStudent>, DomainError> {
        let model = StudentEntity::find()
            .filter(student::Column::PersonId.eq(person_id))
            .filter(student::Column::IsDeleted.eq(false))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_student_model_to_domain))
    }

    async fn find_active_details_by_org(
        &self,
        org_id: Uuid,
    ) -> Result<Vec<StudentDetail>, DomainError> {
        let pairs = StudentEntity::find()
            .find_also_related(PersonEntity)
            .filter(student::Column::OrgId.eq(org_id))
            .filter(student::Column::IsDeleted.eq(false))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(pairs
            .into_iter()
            .filter_map(|(sm, pm)| {
                pm.map(|p| StudentDetail {
                    student: map_student_model_to_domain(sm),
                    person: map_person_model_to_domain(p),
                })
            })
            .collect())
    }

    async fn save(&self, s: &DomainStudent) -> Result<(), DomainError> {
        let active = student_to_active_model(s);

        if StudentEntity::find_by_id(s.id)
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

    async fn save_with_event(
        &self,
        s: &DomainStudent,
        ctx: &RequestContext,
        event: &DomainEvent,
    ) -> Result<(), DomainError> {
        let transaction = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        save_student_with_event(&transaction, s, ctx, event).await?;
        transaction
            .commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn save_withdrawal_status_change(
        &self,
        s: &DomainStudent,
        ctx: &RequestContext,
        event: &DomainEvent,
    ) -> Result<(), DomainError> {
        let (event_student_id, new_status, reason, timestamp) = match event {
            DomainEvent::StudentStatusChanged {
                student_id,
                new_status,
                reason,
                timestamp,
                ..
            } => (student_id, new_status, reason, timestamp),
            _ => {
                return Err(DomainError::Validation(
                    "A student status change event is required for withdrawal".into(),
                ));
            }
        };
        if *event_student_id != s.id
            || new_status != "withdrawn"
            || s.status != StudentStatus::Withdrawn
            || ctx.tenant_id != s.org_id
        {
            return Err(DomainError::Validation(
                "Withdrawal status change does not match the student".into(),
            ));
        }

        let transaction = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        save_student_with_event(&transaction, s, ctx, event).await?;

        let enrollments = EnrollmentEntity::find()
            .filter(enrollment::Column::OrgId.eq(s.org_id))
            .filter(enrollment::Column::StudentId.eq(s.id))
            .filter(enrollment::Column::Status.is_in([
                EnrollmentStatus::Active.to_string(),
                EnrollmentStatus::PendingApproval.to_string(),
                EnrollmentStatus::OnHold.to_string(),
                EnrollmentStatus::Suspended.to_string(),
            ]))
            .all(&transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        for model in enrollments {
            let mut enrollment = map_enrollment_model_to_domain(model);
            enrollment.status = EnrollmentStatus::Withdrawn;
            enrollment.withdrawn_at = Some(timestamp.clone());
            enrollment.withdrawal_reason = reason.clone();
            enrollment.updated_at = timestamp.clone();
            enrollment_to_active_model(&enrollment)
                .update(&transaction)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;

            let enrollment_event = DomainEvent::StudentWithdrawn {
                enrollment_id: enrollment.id,
                student_id: enrollment.student_id,
                org_id: enrollment.org_id,
                timestamp: timestamp.clone(),
            };
            super::domain_event_persistence::insert_event(
                &transaction,
                ctx,
                &enrollment_event,
                enrollment.org_id,
                "enrollment",
                Some(enrollment.id),
                s.org_unit_id,
            )
            .await?;
        }

        transaction
            .commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn create_with_license_limit(
        &self,
        s: &DomainStudent,
        max_students: Option<u64>,
    ) -> Result<(), DomainError> {
        let Some(max_students) = max_students else {
            return StudentRepository::save(self, s).await;
        };

        let transaction = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        crate::repositories::license_quota::acquire_organization_quota_lock(&transaction, s.org_id)
            .await?;

        let current = StudentEntity::find()
            .filter(student::Column::OrgId.eq(s.org_id))
            .filter(student::Column::IsDeleted.eq(false))
            .count(&transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if current.saturating_add(1) > max_students {
            return Err(DomainError::LicenseRequired(format!(
                "The student quota of {max_students} has been reached"
            )));
        }

        student_to_active_model(s)
            .insert(&transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        transaction
            .commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn update_status(&self, id: Uuid, status: &str) -> Result<(), DomainError> {
        if let Some(s) = StudentEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
        {
            let mut active: student::ActiveModel = s.into();
            active.status = Set(status.to_string());
            active.updated_at = Set(chrono::Utc::now());
            active
                .update(&self.db)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
        }
        Ok(())
    }

    async fn update_status_batch(&self, ids: &[Uuid], status: &str) -> Result<usize, DomainError> {
        let mut count = 0;
        for id in ids {
            self.update_status(*id, status).await?;
            count += 1;
        }
        Ok(count)
    }

    async fn delete(&self, id: Uuid) -> Result<(), DomainError> {
        StudentEntity::delete_by_id(id)
            .exec(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(())
    }
}

fn student_to_active_model(s: &DomainStudent) -> student::ActiveModel {
    student::ActiveModel {
        id: Set(s.id),
        org_id: Set(s.org_id),
        person_id: Set(s.person_id),
        user_id: Set(s.user_id),
        student_number: Set(s.student_number.clone()),
        status: Set(s.status.to_string()),
        standing: Set(s.standing.to_string()),
        admitted_at: Set(s.admitted_at),
        graduated_at: Set(s.graduated_at),
        is_deleted: Set(s.is_deleted),
        deleted_at: Set(s.deleted_at),
        meta: Set(Some(s.meta.clone())),
        org_unit_id: Set(s.org_unit_id),
        created_by: Set(s.created_by),
        updated_by: Set(s.updated_by),
        created_at: Set(s.created_at),
        updated_at: Set(s.updated_at),
    }
}

fn map_student_model_to_domain(m: student::Model) -> DomainStudent {
    DomainStudent {
        id: m.id,
        org_id: m.org_id,
        person_id: m.person_id,
        user_id: m.user_id,
        student_number: m.student_number,
        status: match m.status.as_str() {
            "inactive" => StudentStatus::Inactive,
            "on_leave" => StudentStatus::OnLeave,
            "suspended" => StudentStatus::Suspended,
            "withdrawn" => StudentStatus::Withdrawn,
            "transferred_out" => StudentStatus::TransferredOut,
            "graduated" => StudentStatus::Graduated,
            "expelled" => StudentStatus::Expelled,
            _ => StudentStatus::Active,
        },
        standing: match m.standing.as_str() {
            "honor_list" => AcademicStanding::HonorList,
            "warning_1" => AcademicStanding::AcademicWarning1,
            "warning_2" => AcademicStanding::AcademicWarning2,
            "warning_3" => AcademicStanding::AcademicWarning3,
            "probation" => AcademicStanding::Probation,
            "dismissed" => AcademicStanding::Dismissed,
            _ => AcademicStanding::GoodStanding,
        },
        admitted_at: m.admitted_at,
        graduated_at: m.graduated_at,
        is_deleted: m.is_deleted,
        deleted_at: m.deleted_at,
        meta: m.meta.unwrap_or_default(),
        org_unit_id: m.org_unit_id,
        created_by: m.created_by,
        updated_by: m.updated_by,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

fn map_person_model_to_domain(m: person::Model) -> DomainPerson {
    DomainPerson {
        id: m.id,
        org_id: m.org_id,
        first_name: m.first_name,
        middle_name: m.middle_name,
        last_name: m.last_name,
        first_name_ar: m.first_name_ar,
        middle_name_ar: m.middle_name_ar,
        last_name_ar: m.last_name_ar,
        display_name: m.display_name,
        national_id: m.national_id,
        passport_number: m.passport_number,
        gender: m.gender,
        birth_date: m.birth_date,
        place_of_birth: m.place_of_birth,
        nationality: m.nationality,
        blood_type: m.blood_type,
        marital_status: m.marital_status,
        medical_notes: m.medical_notes,
        special_needs_notes: m.special_needs_notes,
        phone: m.phone,
        email: m.email,
        address: m.address,
        avatar_url: m.avatar_url,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

async fn insert_registered_student(
    transaction: &sea_orm::DatabaseTransaction,
    student: &DomainStudent,
    person: Option<&DomainPerson>,
    max_students: Option<u64>,
) -> Result<(), DomainError> {
    if let Some(max_students) = max_students {
        super::license_quota::acquire_organization_quota_lock(transaction, student.org_id).await?;
        let current = StudentEntity::find()
            .filter(student::Column::OrgId.eq(student.org_id))
            .filter(student::Column::IsDeleted.eq(false))
            .count(transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if current >= max_students {
            return Err(DomainError::LicenseRequired(format!(
                "The student quota of {max_students} has been reached"
            )));
        }
    }
    if let Some(person) = person {
        if person.id != student.person_id || person.org_id != Some(student.org_id) {
            return Err(DomainError::Validation(
                "Registration person mismatch".into(),
            ));
        }
        super::person_repo::person_to_active_model(person)
            .insert(transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
    }
    student_to_active_model(student)
        .insert(transaction)
        .await
        .map_err(|error| DomainError::Internal(error.to_string()))?;
    Ok(())
}

#[async_trait]
impl EnrollmentRepository for StudentRepoImpl {
    async fn billing_job_status(
        &self,
        org_id: Uuid,
        enrollment_id: Uuid,
    ) -> Result<Option<EnrollmentBillingStatus>, DomainError> {
        use crate::models::jobs;
        jobs::Entity::find_by_id(enrollment_id)
            .filter(jobs::Column::OrgId.eq(org_id))
            .filter(jobs::Column::JobType.eq(jobs::ENROLLMENT_BILLING_JOB_TYPE))
            .one(&self.db)
            .await
            .map(|job| {
                job.map(|job| EnrollmentBillingStatus {
                    status: job.status,
                    error: job.error_message,
                })
            })
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn retry_billing_job(
        &self,
        org_id: Uuid,
        enrollment_id: Uuid,
    ) -> Result<(), DomainError> {
        use crate::models::jobs;
        jobs::Entity::update_many()
            .col_expr(jobs::Column::Status, Expr::value("pending"))
            .col_expr(
                jobs::Column::MaxAttempts,
                Expr::col(jobs::Column::Attempts).add(5),
            )
            .col_expr(
                jobs::Column::ScheduledAt,
                Expr::value(None::<chrono::DateTime<chrono::Utc>>),
            )
            .col_expr(jobs::Column::UpdatedAt, Expr::value(chrono::Utc::now()))
            .filter(jobs::Column::Id.eq(enrollment_id))
            .filter(jobs::Column::OrgId.eq(org_id))
            .filter(jobs::Column::JobType.eq(jobs::ENROLLMENT_BILLING_JOB_TYPE))
            .filter(jobs::Column::Status.eq("failed"))
            .exec(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(())
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainEnrollment>, DomainError> {
        let model = EnrollmentEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_enrollment_model_to_domain))
    }

    async fn find_by_ids(&self, ids: &[Uuid]) -> Result<Vec<DomainEnrollment>, DomainError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let models = EnrollmentEntity::find()
            .filter(enrollment::Column::Id.is_in(ids.iter().copied()))
            .all(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_enrollment_model_to_domain)
            .collect())
    }

    async fn find_by_org_students_and_periods(
        &self,
        org_id: Uuid,
        student_ids: &[Uuid],
        period_ids: &[Uuid],
    ) -> Result<Vec<DomainEnrollment>, DomainError> {
        if student_ids.is_empty() || period_ids.is_empty() {
            return Ok(Vec::new());
        }
        let models = EnrollmentEntity::find()
            .filter(enrollment::Column::OrgId.eq(org_id))
            .filter(enrollment::Column::StudentId.is_in(student_ids.iter().copied()))
            .filter(enrollment::Column::PeriodId.is_in(period_ids.iter().copied()))
            .all(&self.db)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_enrollment_model_to_domain)
            .collect())
    }

    async fn list(
        &self,
        org_id: Uuid,
        filter: EnrollmentFilter,
    ) -> Result<PaginatedList<DomainEnrollment>, DomainError> {
        let mut query = EnrollmentEntity::find().filter(enrollment::Column::OrgId.eq(org_id));

        if let Some(period_id) = filter.period_id {
            query = query.filter(enrollment::Column::PeriodId.eq(period_id));
        }

        if let Some(section_id) = filter.section_id {
            query = query.filter(enrollment::Column::SectionId.eq(section_id));
        }

        if let Some(student_id) = filter.student_id {
            query = query.filter(enrollment::Column::StudentId.eq(student_id));
        }

        if let Some(status) = filter.status {
            query = query.filter(enrollment::Column::Status.eq(status.to_string()));
        }

        if let Some(study_mode) = filter.study_mode {
            query = query.filter(enrollment::Column::StudyMode.eq(study_mode.to_string()));
        }

        query = query
            .order_by_desc(enrollment::Column::EnrolledAt)
            .order_by_desc(enrollment::Column::Id);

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
            .map(map_enrollment_model_to_domain)
            .collect();
        Ok(PaginatedList::new(items, total_count, page, page_size))
    }

    async fn find_by_student(
        &self,
        student_id: Uuid,
    ) -> Result<Vec<DomainEnrollment>, DomainError> {
        let models = EnrollmentEntity::find()
            .filter(enrollment::Column::StudentId.eq(student_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_enrollment_model_to_domain)
            .collect())
    }

    async fn find_by_section(
        &self,
        section_id: Uuid,
    ) -> Result<Vec<DomainEnrollment>, DomainError> {
        let models = EnrollmentEntity::find()
            .filter(enrollment::Column::SectionId.eq(section_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_enrollment_model_to_domain)
            .collect())
    }

    async fn find_by_period(&self, period_id: Uuid) -> Result<Vec<DomainEnrollment>, DomainError> {
        let models = EnrollmentEntity::find()
            .filter(enrollment::Column::PeriodId.eq(period_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_enrollment_model_to_domain)
            .collect())
    }

    async fn save(&self, e: &DomainEnrollment) -> Result<(), DomainError> {
        let active = enrollment_to_active_model(e);

        if EnrollmentEntity::find_by_id(e.id)
            .one(&self.db)
            .await
            .map_err(|err| DomainError::Internal(err.to_string()))?
            .is_some()
        {
            active
                .update(&self.db)
                .await
                .map_err(|err| DomainError::Internal(err.to_string()))?;
        } else {
            active
                .insert(&self.db)
                .await
                .map_err(|err| DomainError::Internal(err.to_string()))?;
        }
        Ok(())
    }

    async fn save_with_event(
        &self,
        e: &DomainEnrollment,
        ctx: &RequestContext,
        event: &DomainEvent,
        org_unit_id: Option<Uuid>,
    ) -> Result<(), DomainError> {
        let transaction = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let active = enrollment_to_active_model(e);
        if EnrollmentEntity::find_by_id(e.id)
            .one(&transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .is_some()
        {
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
        super::domain_event_persistence::insert_event(
            &transaction,
            ctx,
            event,
            e.org_id,
            "enrollment",
            Some(e.id),
            org_unit_id,
        )
        .await?;
        transaction
            .commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn save_with_capacity(
        &self,
        enrollment_record: &mut DomainEnrollment,
        default_capacity: i32,
        allow_waitlist: bool,
        capacity_override: Option<
            orbis_domain::entities::override_request::AcademicOverrideRequest,
        >,
        admission_override: Option<
            orbis_domain::entities::override_request::AcademicOverrideRequest,
        >,
    ) -> Result<EnrollmentSaveResult, DomainError> {
        self.save_with_capacity_impl(
            enrollment_record,
            default_capacity,
            allow_waitlist,
            capacity_override,
            admission_override,
            None,
            None,
            None,
            None,
        )
        .await
    }

    async fn save_with_capacity_with_event(
        &self,
        enrollment_record: &mut DomainEnrollment,
        default_capacity: i32,
        allow_waitlist: bool,
        capacity_override: Option<
            orbis_domain::entities::override_request::AcademicOverrideRequest,
        >,
        admission_override: Option<
            orbis_domain::entities::override_request::AcademicOverrideRequest,
        >,
        ctx: &RequestContext,
        event: &DomainEvent,
        org_unit_id: Option<Uuid>,
    ) -> Result<EnrollmentSaveResult, DomainError> {
        self.save_with_capacity_impl(
            enrollment_record,
            default_capacity,
            allow_waitlist,
            capacity_override,
            admission_override,
            Some(ctx),
            Some(event),
            org_unit_id,
            None,
        )
        .await
    }

    async fn create_student_registration(
        &self,
        student: &DomainStudent,
        new_person: Option<&DomainPerson>,
        max_students: Option<u64>,
        initial_enrollment: Option<(
            &mut DomainEnrollment,
            i32,
            bool,
            Option<orbis_domain::entities::override_request::AcademicOverrideRequest>,
            Option<orbis_domain::entities::override_request::AcademicOverrideRequest>,
            &DomainEvent,
        )>,
        ctx: &RequestContext,
    ) -> Result<Option<EnrollmentSaveResult>, DomainError> {
        if student.org_id != ctx.tenant_id {
            return Err(DomainError::Forbidden(
                "Registration organization mismatch".into(),
            ));
        }
        if let Some((
            enrollment,
            capacity,
            waitlist,
            capacity_override,
            admission_override,
            event,
        )) = initial_enrollment
        {
            if enrollment.org_id != student.org_id || enrollment.student_id != student.id {
                return Err(DomainError::Validation(
                    "Registration enrollment mismatch".into(),
                ));
            }
            return self
                .save_with_capacity_impl(
                    enrollment,
                    capacity,
                    waitlist,
                    capacity_override,
                    admission_override,
                    Some(ctx),
                    Some(event),
                    student.org_unit_id,
                    Some((student, new_person, max_students)),
                )
                .await
                .map(Some);
        }
        let transaction = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        insert_registered_student(&transaction, student, new_person, max_students).await?;
        transaction
            .commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        Ok(None)
    }

    async fn save_with_capacity_impl(
        &self,
        enrollment_record: &mut DomainEnrollment,
        default_capacity: i32,
        allow_waitlist: bool,
        capacity_override: Option<
            orbis_domain::entities::override_request::AcademicOverrideRequest,
        >,
        admission_override: Option<
            orbis_domain::entities::override_request::AcademicOverrideRequest,
        >,
        ctx: Option<&RequestContext>,
        event: Option<&DomainEvent>,
        org_unit_id: Option<Uuid>,
        registration: Option<(&DomainStudent, Option<&DomainPerson>, Option<u64>)>,
    ) -> Result<EnrollmentSaveResult, DomainError> {
        let transaction = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if let Some((student, person, max_students)) = registration {
            insert_registered_student(&transaction, student, person, max_students).await?;
        }
        if let Some(section_id) = enrollment_record.section_id {
            crate::repositories::enrollment_capacity::acquire_capacity_lock(
                &transaction,
                enrollment_record.org_id,
                section_id,
                crate::repositories::enrollment_capacity::CapacityLockTarget::ClassSection,
            )
            .await?;
        }

        let existing = EnrollmentEntity::find_by_id(enrollment_record.id)
            .one(&transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if existing
            .as_ref()
            .is_some_and(|record| record.org_id != enrollment_record.org_id)
        {
            return Err(DomainError::Forbidden(
                "Cannot update an enrollment owned by another organization".into(),
            ));
        }

        let period_exists = AcademicPeriodEntity::find_by_id(enrollment_record.period_id)
            .filter(academic_period::Column::OrgId.eq(enrollment_record.org_id))
            .one(&transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .is_some();
        if !period_exists {
            return Err(DomainError::NotFound("Academic period not found".into()));
        }

        let student_exists = StudentEntity::find_by_id(enrollment_record.student_id)
            .filter(student::Column::OrgId.eq(enrollment_record.org_id))
            .filter(student::Column::IsDeleted.eq(false))
            .one(&transaction)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .is_some();
        if !student_exists {
            return Err(DomainError::NotFound("Student not found".into()));
        }

        let capacity_breach = if let Some(section_id) = enrollment_record.section_id {
            let section = SectionEntity::find_by_id(section_id)
                .filter(section::Column::OrgId.eq(enrollment_record.org_id))
                .filter(section::Column::IsActive.eq(true))
                .filter(section::Column::IsDeleted.eq(false))
                .one(&transaction)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?
                .ok_or_else(|| DomainError::NotFound("Class section not found".into()))?;
            let capacity = section.capacity.unwrap_or(default_capacity).max(0);

            let active_count = EnrollmentEntity::find()
                .filter(enrollment::Column::OrgId.eq(enrollment_record.org_id))
                .filter(enrollment::Column::SectionId.eq(Some(section_id)))
                .filter(enrollment::Column::Status.eq(EnrollmentStatus::Active.to_string()))
                .filter(enrollment::Column::Id.ne(enrollment_record.id))
                .count(&transaction)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            let active_count_i32 = i32::try_from(active_count)
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            let capacity_reached = active_count_i32 >= capacity;
            if capacity_reached && !allow_waitlist {
                return Err(DomainError::Validation(format!(
                    "Class capacity exceeded ({active_count_i32}/{capacity})"
                )));
            }

            let duplicate = EnrollmentEntity::find()
                .filter(enrollment::Column::OrgId.eq(enrollment_record.org_id))
                .filter(enrollment::Column::StudentId.eq(enrollment_record.student_id))
                .filter(enrollment::Column::PeriodId.eq(enrollment_record.period_id))
                .filter(enrollment::Column::SectionId.eq(Some(section_id)))
                .filter(enrollment::Column::AttemptNumber.eq(enrollment_record.attempt_number))
                .filter(enrollment::Column::Id.ne(enrollment_record.id))
                .one(&transaction)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
            if duplicate.is_some() {
                return Err(DomainError::Conflict(
                    "Student already has an enrollment record for this class and period".into(),
                ));
            }

            if capacity_reached {
                enrollment_record.status = EnrollmentStatus::PendingApproval;
            }
            capacity_reached.then_some((active_count_i32, capacity))
        } else {
            None
        };

        let capacity_request = if let Some((active_count, capacity)) = capacity_breach {
            let mut request = capacity_override.ok_or_else(|| {
                DomainError::Internal(
                    "A capacity override request is required for a waitlisted enrollment".into(),
                )
            })?;
            if request.org_id != enrollment_record.org_id
                || request.entity_id != enrollment_record.student_id
            {
                return Err(DomainError::Validation(
                    "Capacity override request does not match the enrollment".into(),
                ));
            }
            let section_id = enrollment_record.section_id.ok_or_else(|| {
                DomainError::Internal(
                    "A capacity breach was reported without an assigned section".into(),
                )
            })?;
            request.reason =
                format!("Section capacity reached ({active_count}/{capacity}); review required.");
            request.metadata = serde_json::json!({
                "period_id": enrollment_record.period_id,
                "section_id": section_id,
                "active_count": active_count,
                "max_capacity": capacity
            });
            Some(request)
        } else {
            None
        };
        // Admission and capacity are independent policy checks. A full section
        // must not silently discard the admission approval request.
        let override_requests = [capacity_request.as_ref(), admission_override.as_ref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();

        let active = enrollment_to_active_model(enrollment_record);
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
        for request in &override_requests {
            if request.org_id != enrollment_record.org_id
                || request.entity_id != enrollment_record.student_id
            {
                return Err(DomainError::Validation(
                    "Approval request does not match the enrollment".into(),
                ));
            }
            crate::repositories::override_repos::override_to_active_model(request)?
                .insert(&transaction)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?;
        }
        if enrollment_record.status == EnrollmentStatus::Active {
            super::job_persistence::enqueue_enrollment_billing(
                &transaction,
                enrollment_record.org_id,
                enrollment_record.id,
                Some(&enrollment_record.meta),
            )
            .await?;
        }
        if let Some(event) = event {
            let event_ctx =
                ctx.ok_or_else(|| DomainError::Internal("Domain event context is missing".into()))?;
            super::domain_event_persistence::insert_event(
                &transaction,
                event_ctx,
                event,
                enrollment_record.org_id,
                "enrollment",
                Some(enrollment_record.id),
                org_unit_id,
            )
            .await?;
        }
        transaction
            .commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;

        Ok(EnrollmentSaveResult {
            capacity_breach,
            override_request: capacity_request
                .clone()
                .or_else(|| admission_override.clone()),
            override_requests: override_requests.into_iter().cloned().collect(),
        })
    }

    async fn save_batch(&self, enrollments: &[DomainEnrollment]) -> Result<(), DomainError> {
        for e in enrollments {
            EnrollmentRepository::save(self, e).await?;
        }
        Ok(())
    }

    async fn update_status_batch(
        &self,
        enrollment_ids: &[Uuid],
        status: EnrollmentStatus,
    ) -> Result<(), DomainError> {
        for id in enrollment_ids {
            if let Some(mut e) = EnrollmentRepository::find_by_id(self, *id).await? {
                e.status = status;
                e.updated_at = chrono::Utc::now();
                EnrollmentRepository::save(self, &e).await?;
            }
        }
        Ok(())
    }
}

pub(super) fn enrollment_to_active_model(e: &DomainEnrollment) -> enrollment::ActiveModel {
    enrollment::ActiveModel {
        id: Set(e.id),
        org_id: Set(e.org_id),
        period_id: Set(e.period_id),
        student_id: Set(e.student_id),
        section_id: Set(e.section_id),
        student_number: Set(e.student_number.clone()),
        status: Set(e.status.to_string()),
        study_mode: Set(Some(e.study_mode.to_string())),
        attempt_number: Set(e.attempt_number),
        is_attendance_exempt: Set(Some(e.is_attendance_exempt)),
        is_grade_exempt: Set(Some(e.is_grade_exempt)),
        enrolled_at: Set(e.enrolled_at.into()),
        enrollment_type: Set(e.enrollment_type.clone()),
        withdrawn_at: Set(e.withdrawn_at.map(Into::into)),
        withdrawal_reason: Set(e.withdrawal_reason.clone()),
        created_by: Set(e.created_by),
        updated_by: Set(e.updated_by),
        meta: Set(Some(e.meta.clone())),
        created_at: Set(e.created_at.into()),
        updated_at: Set(e.updated_at.into()),
    }
}

fn map_enrollment_model_to_domain(m: enrollment::Model) -> DomainEnrollment {
    DomainEnrollment {
        id: m.id,
        org_id: m.org_id,
        period_id: m.period_id,
        student_id: m.student_id,
        section_id: m.section_id,
        attempt_number: m.attempt_number,
        enrollment_type: m.enrollment_type,
        student_number: m.student_number,
        study_mode: match m.study_mode.as_deref().unwrap_or("regular") {
            "homeschooled" => StudyMode::Homeschooled,
            "auditor" => StudyMode::Auditor,
            "visiting" => StudyMode::Visiting,
            "distance_learning" => StudyMode::DistanceLearning,
            "part_time" => StudyMode::PartTime,
            "exchange" => StudyMode::Exchange,
            "special_needs" => StudyMode::SpecialNeeds,
            _ => StudyMode::Regular,
        },
        status: match m.status.as_str() {
            "pending_approval" => EnrollmentStatus::PendingApproval,
            "on_hold" => EnrollmentStatus::OnHold,
            "withdrawn" => EnrollmentStatus::Withdrawn,
            "transferred" => EnrollmentStatus::Transferred,
            "completed" => EnrollmentStatus::Completed,
            "failed" => EnrollmentStatus::Failed,
            "graduated" => EnrollmentStatus::Graduated,
            "suspended" => EnrollmentStatus::Suspended,
            _ => EnrollmentStatus::Active,
        },
        is_attendance_exempt: m.is_attendance_exempt.unwrap_or(false),
        is_grade_exempt: m.is_grade_exempt.unwrap_or(false),
        enrolled_at: m.enrolled_at.into(),
        withdrawn_at: m.withdrawn_at.map(Into::into),
        withdrawal_reason: m.withdrawal_reason,
        meta: m.meta.unwrap_or_default(),
        created_by: m.created_by,
        updated_by: m.updated_by,
        created_at: m.created_at.into(),
        updated_at: m.updated_at.into(),
    }
}

fn map_guardian_model_to_domain(m: student_guardian::Model) -> DomainStudentGuardian {
    DomainStudentGuardian {
        id: m.id,
        student_id: m.student_id,
        guardian_id: m.guardian_id,
        relationship: m.relationship,
        relationship_ar: m.relationship_ar,
        is_primary: m.is_primary,
        is_emergency_contact: m.is_emergency_contact,
        is_authorized_pickup: m.is_authorized_pickup,
        is_payer: m.is_payer,
        payment_share_percent: m.payment_share_percent,
        occupation: m.occupation,
        employer: m.employer,
        work_phone: m.work_phone,
        notes: m.notes,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

#[async_trait]
impl StudentGuardianRepository for StudentRepoImpl {
    async fn find_by_student(
        &self,
        student_id: Uuid,
    ) -> Result<Vec<DomainStudentGuardian>, DomainError> {
        let models = StudentGuardianEntity::find()
            .filter(student_guardian::Column::StudentId.eq(student_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_guardian_model_to_domain)
            .collect())
    }

    async fn find_by_guardian(
        &self,
        guardian_id: Uuid,
    ) -> Result<Vec<DomainStudentGuardian>, DomainError> {
        let models = StudentGuardianEntity::find()
            .filter(student_guardian::Column::GuardianId.eq(guardian_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_guardian_model_to_domain)
            .collect())
    }

    async fn save(&self, g: &DomainStudentGuardian) -> Result<(), DomainError> {
        let active = student_guardian::ActiveModel {
            id: Set(g.id),
            org_id: Set(None),
            student_id: Set(g.student_id),
            guardian_id: Set(g.guardian_id),
            relationship: Set(g.relationship.clone()),
            relationship_ar: Set(g.relationship_ar.clone()),
            is_primary: Set(g.is_primary),
            is_emergency_contact: Set(g.is_emergency_contact),
            is_authorized_pickup: Set(g.is_authorized_pickup),
            is_payer: Set(g.is_payer),
            payment_share_percent: Set(g.payment_share_percent),
            occupation: Set(g.occupation.clone()),
            employer: Set(g.employer.clone()),
            work_phone: Set(g.work_phone.clone()),
            notes: Set(g.notes.clone()),
            created_at: Set(g.created_at),
            updated_at: Set(g.updated_at),
        };

        if StudentGuardianEntity::find_by_id(g.id)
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

    async fn delete(&self, student_id: Uuid, guardian_id: Uuid) -> Result<(), DomainError> {
        student_guardian::Entity::delete_many()
            .filter(student_guardian::Column::StudentId.eq(student_id))
            .filter(student_guardian::Column::GuardianId.eq(guardian_id))
            .exec(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::{ConnectionTrait, Database, Schema};

    #[tokio::test]
    async fn withdrawing_student_closes_open_enrollments_atomically() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared("PRAGMA foreign_keys = OFF;")
            .await
            .unwrap();
        let schema = Schema::new(db.get_database_backend());
        for statement in [
            schema
                .create_table_from_entity(StudentEntity)
                .if_not_exists()
                .to_owned(),
            schema
                .create_table_from_entity(EnrollmentEntity)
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

        let org_id = Uuid::new_v4();
        let student_id = Uuid::new_v4();
        let period_id = Uuid::new_v4();
        let now = chrono::Utc::now();
        student::ActiveModel {
            id: Set(student_id),
            org_id: Set(org_id),
            person_id: Set(Uuid::new_v4()),
            student_number: Set("S-001".into()),
            status: Set("active".into()),
            standing: Set("good_standing".into()),
            admitted_at: Set(now),
            is_deleted: Set(false),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();

        let repository = StudentRepoImpl { db };
        let active = DomainEnrollment::new(
            org_id,
            period_id,
            student_id,
            None,
            "S-001".into(),
            StudyMode::Regular,
        );
        let active_id = active.id;
        EnrollmentRepository::save(&repository, &active)
            .await
            .unwrap();
        let mut pending = DomainEnrollment::new(
            org_id,
            period_id,
            student_id,
            None,
            "S-001".into(),
            StudyMode::Regular,
        );
        pending.status = EnrollmentStatus::PendingApproval;
        let pending_id = pending.id;
        EnrollmentRepository::save(&repository, &pending)
            .await
            .unwrap();
        let mut completed = DomainEnrollment::new(
            org_id,
            period_id,
            student_id,
            None,
            "S-001".into(),
            StudyMode::Regular,
        );
        completed.status = EnrollmentStatus::Completed;
        let completed_id = completed.id;
        EnrollmentRepository::save(&repository, &completed)
            .await
            .unwrap();

        let ctx = RequestContext {
            tenant_id: org_id,
            actor: orbis_domain::iam::actor::Actor::System,
            request_id: "student-withdrawal".into(),
            source: orbis_app::context::ActionSource::System,
            org_unit_path: None,
        };
        let event = DomainEvent::StudentStatusChanged {
            student_id,
            old_status: "active".into(),
            new_status: "withdrawn".into(),
            reason: Some("left school".into()),
            timestamp: now,
        };
        let mut student = StudentRepository::find_by_id(&repository, student_id)
            .await
            .unwrap()
            .unwrap();
        student.status = StudentStatus::Withdrawn;
        StudentRepository::save_withdrawal_status_change(&repository, &student, &ctx, &event)
            .await
            .unwrap();

        for id in [active_id, pending_id] {
            let enrollment = EnrollmentRepository::find_by_id(&repository, id)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(enrollment.status, EnrollmentStatus::Withdrawn);
            assert_eq!(enrollment.withdrawn_at, Some(now));
            assert_eq!(enrollment.withdrawal_reason.as_deref(), Some("left school"));
        }
        assert_eq!(
            StudentRepository::find_by_id(&repository, student_id)
                .await
                .unwrap()
                .unwrap()
                .status,
            StudentStatus::Withdrawn
        );
        assert_eq!(
            EnrollmentRepository::find_by_id(&repository, completed_id)
                .await
                .unwrap()
                .unwrap()
                .status,
            EnrollmentStatus::Completed
        );
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .count(&repository.db)
                .await
                .unwrap(),
            3
        );
    }

    #[tokio::test]
    async fn capacity_is_checked_atomically_and_waitlisted_enrollments_are_not_active() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared("PRAGMA foreign_keys = OFF;")
            .await
            .unwrap();
        let schema = Schema::new(db.get_database_backend());
        for statement in [
            schema
                .create_table_from_entity(AcademicPeriodEntity)
                .if_not_exists()
                .to_owned(),
            schema
                .create_table_from_entity(StudentEntity)
                .if_not_exists()
                .to_owned(),
            schema
                .create_table_from_entity(SectionEntity)
                .if_not_exists()
                .to_owned(),
            schema
                .create_table_from_entity(EnrollmentEntity)
                .if_not_exists()
                .to_owned(),
            schema
                .create_table_from_entity(crate::models::override_request::Entity)
                .if_not_exists()
                .to_owned(),
        ] {
            db.execute(db.get_database_backend().build(&statement))
                .await
                .unwrap();
        }
        let org_id = Uuid::new_v4();
        let period_id = Uuid::new_v4();
        let section_id = Uuid::new_v4();
        let first_student_id = Uuid::new_v4();
        let second_student_id = Uuid::new_v4();
        let now = chrono::Utc::now();

        academic_period::ActiveModel {
            id: Set(period_id),
            org_id: Set(org_id),
            calendar_id: Set(Uuid::new_v4()),
            period_type_id: Set(Uuid::new_v4()),
            name: Set("Term".into()),
            period_kind: Set("teaching".into()),
            is_enrollment_open: Set(true),
            is_grade_entry_open: Set(false),
            status: Set("active".into()),
            is_locked: Set(false),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();

        for student_id in [first_student_id, second_student_id] {
            student::ActiveModel {
                id: Set(student_id),
                org_id: Set(org_id),
                person_id: Set(Uuid::new_v4()),
                student_number: Set(student_id.to_string()),
                status: Set("active".into()),
                standing: Set("good".into()),
                admitted_at: Set(now),
                is_deleted: Set(false),
                created_at: Set(now),
                updated_at: Set(now),
                ..Default::default()
            }
            .insert(&db)
            .await
            .unwrap();
        }

        section::ActiveModel {
            id: Set(section_id),
            org_id: Set(org_id),
            section_type: Set("class".into()),
            code: Set("A".into()),
            name: Set("Grade 1 / A".into()),
            capacity: Set(Some(1)),
            is_active: Set(true),
            is_deleted: Set(false),
            created_at: Set(now),
            updated_at: Set(now),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();

        let repository = StudentRepoImpl { db };
        let mut first = DomainEnrollment::new(
            org_id,
            period_id,
            first_student_id,
            Some(section_id),
            "S-001".into(),
            StudyMode::Regular,
        );
        assert!(
            repository
                .save_with_capacity(&mut first, 30, false, None, None)
                .await
                .unwrap()
                .capacity_breach
                .is_none()
        );

        // Without the jobs table, a billable registration must roll back both records.
        let mut pending_student = StudentRepository::find_by_id(&repository, first_student_id)
            .await
            .unwrap()
            .unwrap();
        pending_student.id = Uuid::new_v4();
        pending_student.person_id = Uuid::new_v4();
        pending_student.student_number = "ROLLBACK".into();
        let mut pending_enrollment = DomainEnrollment::new(
            org_id,
            period_id,
            pending_student.id,
            None,
            pending_student.student_number.clone(),
            StudyMode::Regular,
        );
        pending_enrollment.meta = serde_json::json!({"registration_billing": true});
        let pending_id = pending_enrollment.id;
        let ctx = RequestContext {
            tenant_id: org_id,
            actor: orbis_domain::iam::actor::Actor::System,
            request_id: "billing-rollback".into(),
            source: orbis_app::context::ActionSource::System,
            org_unit_path: None,
        };
        let event = DomainEvent::StudentEnrolled {
            enrollment_id: pending_id,
            student_id: pending_student.id,
            section_id: None,
            org_id,
            study_mode: "regular".into(),
            timestamp: now,
        };
        assert!(
            repository
                .create_student_registration(
                    &pending_student,
                    None,
                    None,
                    Some((&mut pending_enrollment, 30, false, None, None, &event)),
                    &ctx,
                )
                .await
                .is_err()
        );
        assert!(
            StudentRepository::find_by_id(&repository, pending_student.id)
                .await
                .unwrap()
                .is_none()
        );
        assert!(
            EnrollmentRepository::find_by_id(&repository, pending_id)
                .await
                .unwrap()
                .is_none()
        );

        let mut second = DomainEnrollment::new(
            org_id,
            period_id,
            second_student_id,
            Some(section_id),
            "S-002".into(),
            StudyMode::Regular,
        );
        assert!(matches!(
            repository
                .save_with_capacity(&mut second, 30, false, None, None)
                .await,
            Err(DomainError::Validation(_))
        ));
        let capacity_override = orbis_domain::entities::override_request::AcademicOverrideRequest {
            id: Uuid::new_v4(),
            org_id,
            override_type: orbis_domain::entities::override_request::OverrideType::CapacityOverride,
            risk_level: orbis_domain::entities::override_request::RiskLevel::Medium,
            entity_type: "enrollment".into(),
            entity_id: second_student_id,
            field_name: Some("section_id".into()),
            old_value: None,
            new_value: Some(section_id.to_string()),
            reason: "Section capacity reached; review required.".into(),
            requested_by: Uuid::new_v4(),
            requested_by_name: None,
            status: orbis_domain::entities::override_request::OverrideStatus::Pending,
            current_approver_role: Some("admin".into()),
            approval_chain: vec![],
            approval_policy_version: None,
            resolved_by: None,
            resolved_by_name: None,
            resolved_at: None,
            resolution_notes: None,
            expires_at: None,
            metadata: serde_json::json!({ "section_id": section_id }),
            created_at: now,
            updated_at: now,
        };
        let save_result = repository
            .save_with_capacity(&mut second, 30, true, Some(capacity_override), None)
            .await
            .unwrap();

        assert_eq!(save_result.capacity_breach, Some((1, 1)));
        assert_eq!(second.status, EnrollmentStatus::PendingApproval);
        assert!(save_result.override_request.is_some());
        assert_eq!(
            EnrollmentEntity::find_by_id(second.id)
                .one(&repository.db)
                .await
                .unwrap()
                .unwrap()
                .status,
            EnrollmentStatus::PendingApproval.to_string()
        );
        assert_eq!(
            crate::models::override_request::Entity::find()
                .count(&repository.db)
                .await
                .unwrap(),
            1
        );
    }

    #[tokio::test]
    async fn list_respects_gender_and_name_sort_criteria() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared("PRAGMA foreign_keys = OFF;")
            .await
            .unwrap();
        let schema = Schema::new(db.get_database_backend());
        for statement in [
            schema
                .create_table_from_entity(PersonEntity)
                .if_not_exists()
                .to_owned(),
            schema
                .create_table_from_entity(StudentEntity)
                .if_not_exists()
                .to_owned(),
        ] {
            db.execute(db.get_database_backend().build(&statement))
                .await
                .unwrap();
        }
        let org_id = Uuid::new_v4();
        let now = chrono::Utc::now();

        for (num, gender, first_ar, first_en) in [
            ("STD-2026-0551", "male", "معاذ", "Moath"),
            ("STD-2026-0561", "male", "يوسف", "Youssef"),
            ("STD-2026-0795", "male", "حمزه", "Hamza"),
            ("STD-2026-0800", "female", "أمل", "Amal"),
        ] {
            let person_id = Uuid::new_v4();
            person::ActiveModel {
                id: Set(person_id),
                org_id: Set(Some(org_id)),
                first_name: Set(first_en.into()),
                last_name: Set("Test".into()),
                first_name_ar: Set(Some(first_ar.into())),
                last_name_ar: Set(Some("اختبار".into())),
                normalized_name: Set(Some(orbis_domain::arabic::build_person_normalized_name(
                    first_en,
                    None,
                    "Test",
                    Some(first_ar),
                    None,
                    Some("اختبار"),
                    None,
                ))),
                gender: Set(Some(gender.into())),
                created_at: Set(now),
                updated_at: Set(now),
                ..Default::default()
            }
            .insert(&db)
            .await
            .unwrap();

            student::ActiveModel {
                id: Set(Uuid::new_v4()),
                org_id: Set(org_id),
                person_id: Set(person_id),
                student_number: Set(num.into()),
                status: Set("active".into()),
                standing: Set("good".into()),
                admitted_at: Set(now),
                is_deleted: Set(false),
                created_at: Set(now),
                updated_at: Set(now),
                ..Default::default()
            }
            .insert(&db)
            .await
            .unwrap();
        }

        let repository = StudentRepoImpl { db };
        let res = StudentRepository::list(
            &repository,
            org_id,
            StudentFilter {
                sort_criteria: Some(vec![
                    StudentSortCriterion {
                        field: StudentSortField::Gender,
                        direction: StudentSortDirection::Desc,
                    },
                    StudentSortCriterion {
                        field: StudentSortField::Name,
                        direction: StudentSortDirection::Desc,
                    },
                ]),
                ..Default::default()
            },
        )
        .await
        .unwrap();

        let numbers: Vec<&str> = res
            .items
            .iter()
            .map(|d| d.student.student_number.as_str())
            .collect();
        assert_eq!(
            numbers,
            vec![
                "STD-2026-0561", // male, يوسف
                "STD-2026-0551", // male, معاذ
                "STD-2026-0795", // male, حمزه
                "STD-2026-0800", // female, أمل
            ]
        );
    }
}
