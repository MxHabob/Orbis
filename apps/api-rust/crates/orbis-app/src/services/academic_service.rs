use crate::context::RequestContext;
use crate::ports::event_bus::EventBus;
use crate::ports::iam::PermissionCheckerPort;
use crate::ports::repositories::{
    GradeRepository, PrerequisiteRepository, SectionRepository, SectionSubjectRepository,
    SubjectRepository,
};
use chrono::Utc;
use orbis_domain::entities::prerequisite::PrerequisiteType;
use orbis_domain::entities::section::Section;
use orbis_domain::entities::section_subject::SectionSubject;
use orbis_domain::entities::subject::Subject;
use orbis_domain::errors::DomainError;
use orbis_domain::events::DomainEvent;
use orbis_domain::iam::permission::Permission;
use orbis_domain::queries::filters::{
    PaginatedList, PaginationParams, SectionFilter, SectionSubjectFilter, SubjectFilter,
};
use rust_decimal::Decimal;
use std::sync::Arc;
use uuid::Uuid;

const ACADEMIC_COLOR_PALETTE: [&str; 12] = [
    "#4f46e5", "#2563eb", "#0891b2", "#059669", "#65a30d", "#d97706", "#ea580c", "#e11d48",
    "#db2777", "#9333ea", "#7c3aed", "#0d9488",
];

pub(crate) fn default_academic_color(seed: &str) -> String {
    let hash = seed.bytes().fold(0usize, |acc, b| {
        acc.wrapping_mul(31).wrapping_add(b as usize)
    });
    ACADEMIC_COLOR_PALETTE[hash % ACADEMIC_COLOR_PALETTE.len()].to_string()
}

pub struct AcademicService {
    pub subject_repo: Arc<dyn SubjectRepository>,
    pub section_repo: Arc<dyn SectionRepository>,
    pub section_subject_repo: Arc<dyn SectionSubjectRepository>,
    pub prereq_repo: Arc<dyn PrerequisiteRepository>,
    pub grade_repo: Arc<dyn GradeRepository>,
    pub event_bus: Arc<dyn EventBus>,
    pub permission_checker: Arc<dyn PermissionCheckerPort>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CreateSubjectInput {
    pub unit_id: Option<Uuid>,
    pub code: String,
    pub name: String,
    pub name_ar: Option<String>,
    pub description: Option<String>,
    pub subject_type: Option<String>,
    pub credit_hours: Option<Decimal>,
    pub workload_units: Option<Decimal>,
    pub theory_hours: Option<Decimal>,
    pub practical_hours: Option<Decimal>,
    pub is_core: Option<bool>,
    pub is_elective: Option<bool>,
    pub is_lab_required: Option<bool>,
    pub max_students_per_section: Option<u32>,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub sort_order: Option<i32>,
    pub default_scheme_id: Option<Uuid>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UpdateSubjectInput {
    pub unit_id: Option<Uuid>,
    pub code: Option<String>,
    pub name: Option<String>,
    pub name_ar: Option<String>,
    pub description: Option<String>,
    pub subject_type: Option<String>,
    pub credit_hours: Option<Decimal>,
    pub workload_units: Option<Decimal>,
    pub theory_hours: Option<Decimal>,
    pub practical_hours: Option<Decimal>,
    pub is_core: Option<bool>,
    pub is_elective: Option<bool>,
    pub is_lab_required: Option<bool>,
    pub max_students_per_section: Option<u32>,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub sort_order: Option<i32>,
    pub default_scheme_id: Option<Option<Uuid>>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CreateSectionInput {
    pub unit_id: Option<Uuid>,
    pub section_type: Option<String>,
    pub code: Option<String>,
    pub name: String,
    pub name_ar: Option<String>,
    pub level: Option<String>,
    pub track: Option<String>,
    pub capacity: Option<i32>,
    pub color: Option<String>,
    pub assessment_scheme_id: Option<Uuid>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UpdateSectionInput {
    pub unit_id: Option<Uuid>,
    pub section_type: Option<String>,
    pub code: Option<String>,
    pub name: Option<String>,
    pub name_ar: Option<String>,
    pub level: Option<String>,
    pub track: Option<String>,
    pub capacity: Option<i32>,
    pub color: Option<String>,
    pub assessment_scheme_id: Option<Option<Uuid>>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AssignSectionSubjectInput {
    pub section_id: Uuid,
    pub subject_id: Uuid,
    pub period_id: Uuid,
    pub instructor_id: Option<Uuid>,
    pub assistant_instructor_id: Option<Uuid>,
    pub substitute_instructor_id: Option<Uuid>,
    pub scheme_id: Option<Uuid>,
    pub weekly_hours: Option<i32>,
    pub theory_hours: Option<i32>,
    pub practical_hours: Option<i32>,
    pub assessment_config: Option<serde_json::Value>,
    pub grade_groups: Option<serde_json::Value>,
    pub capacity: Option<i32>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct UpdateSectionSubjectInput {
    pub instructor_id: Option<Option<Uuid>>,
    pub assistant_instructor_id: Option<Option<Uuid>>,
    pub substitute_instructor_id: Option<Option<Uuid>>,
    pub scheme_id: Option<Option<Uuid>>,
    pub weekly_hours: Option<i32>,
    pub theory_hours: Option<i32>,
    pub practical_hours: Option<i32>,
    pub assessment_config: Option<serde_json::Value>,
    pub grade_groups: Option<serde_json::Value>,
    pub capacity: Option<i32>,
    pub status: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct BatchUpdateSectionSubjectsInput {
    pub ids: Vec<Uuid>,
    pub instructor_id: Option<Option<Uuid>>,
    pub assistant_instructor_id: Option<Option<Uuid>>,
    pub substitute_instructor_id: Option<Option<Uuid>>,
    pub scheme_id: Option<Option<Uuid>>,
    pub weekly_hours: Option<i32>,
    pub is_active: Option<bool>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CopyPeriodSectionSubjectsInput {
    pub source_period_id: Uuid,
    pub target_period_id: Uuid,
    pub section_ids: Option<Vec<Uuid>>,
    pub include_teachers: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CopyPeriodSectionSubjectsResult {
    pub copied_count: usize,
    pub skipped_count: usize,
    pub items: Vec<SectionSubject>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PrerequisiteCheckResult {
    pub subject_id: Uuid,
    pub prerequisite_subject_id: Uuid,
    pub requirement_type: PrerequisiteType,
    pub is_satisfied: bool,
    pub min_score_required: Option<Decimal>,
    pub current_score: Option<Decimal>,
    pub failure_reason: Option<String>,
}

impl AcademicService {
    pub fn new(
        subject_repo: Arc<dyn SubjectRepository>,
        section_repo: Arc<dyn SectionRepository>,
        section_subject_repo: Arc<dyn SectionSubjectRepository>,
        prereq_repo: Arc<dyn PrerequisiteRepository>,
        grade_repo: Arc<dyn GradeRepository>,
        event_bus: Arc<dyn EventBus>,
        permission_checker: Arc<dyn PermissionCheckerPort>,
    ) -> Self {
        Self {
            subject_repo,
            section_repo,
            section_subject_repo,
            prereq_repo,
            grade_repo,
            event_bus,
            permission_checker,
        }
    }

    /// Create subject
    pub async fn create_subject(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        input: CreateSubjectInput,
    ) -> Result<Subject, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SubjectWrite)
            .await?;

        let normalized_code = input.code.trim();
        if normalized_code.is_empty() {
            return Err(DomainError::Validation("Subject code is required".into()));
        }
        if self
            .subject_repo
            .find_by_org(org_id)
            .await?
            .iter()
            .any(|subject| subject.code.eq_ignore_ascii_case(normalized_code))
        {
            return Err(DomainError::Conflict(format!(
                "A subject with code '{}' already exists",
                normalized_code
            )));
        }

        let is_core = input.is_core.unwrap_or(true);
        let is_elective = input.is_elective.unwrap_or(!is_core);
        let now = Utc::now();
        let subject_id = Uuid::new_v4();

        let subject = Subject {
            id: subject_id,
            org_id,
            unit_id: input.unit_id,
            code: normalized_code.to_string(),
            name: input.name,
            name_ar: input.name_ar,
            description: input.description,
            is_core,
            is_elective,
            credit_units: input.credit_hours,
            workload_units: input.workload_units,
            theory_hours: input.theory_hours,
            practical_hours: input.practical_hours,
            is_lab_required: input.is_lab_required.unwrap_or(false),
            max_students_per_section: input.max_students_per_section,
            color: input
                .color
                .filter(|c| !c.trim().is_empty())
                .or_else(|| Some(default_academic_color(normalized_code))),
            icon: input.icon,
            sort_order: input.sort_order,
            default_scheme_id: input.default_scheme_id,
            subject_type: input.subject_type.unwrap_or_else(|| "subject".to_string()),
            is_active: true,
            created_at: now,
            updated_at: now,
        };

        self.subject_repo.save(&subject).await?;

        let _ = self
            .event_bus
            .publish(
                ctx,
                &DomainEvent::SubjectCreated {
                    subject_id,
                    org_id,
                    timestamp: now,
                },
            )
            .await;

        Ok(subject)
    }

    /// Update subject
    pub async fn update_subject(
        &self,
        ctx: &RequestContext,
        id: Uuid,
        input: UpdateSubjectInput,
    ) -> Result<Subject, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SubjectWrite)
            .await?;

        let mut subject = self
            .subject_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("Subject {} not found", id)))?;

        if let Some(code) = input.code {
            let normalized_code = code.trim();
            if normalized_code.is_empty() {
                return Err(DomainError::Validation(
                    "Subject code cannot be empty".into(),
                ));
            }
            if !subject.code.eq_ignore_ascii_case(normalized_code) {
                if self
                    .subject_repo
                    .find_by_org(subject.org_id)
                    .await?
                    .iter()
                    .any(|s| s.id != id && s.code.eq_ignore_ascii_case(normalized_code))
                {
                    return Err(DomainError::Conflict(format!(
                        "A subject with code '{}' already exists",
                        normalized_code
                    )));
                }
                subject.code = normalized_code.to_string();
            }
        }

        if let Some(unit_id) = input.unit_id {
            subject.unit_id = Some(unit_id);
        }
        if let Some(name) = input.name {
            subject.name = name;
        }
        if let Some(name_ar) = input.name_ar {
            subject.name_ar = Some(name_ar);
        }
        if let Some(desc) = input.description {
            subject.description = Some(desc);
        }
        if let Some(st) = input.subject_type {
            subject.subject_type = st;
        }
        if let Some(ch) = input.credit_hours {
            subject.credit_units = Some(ch);
        }
        if let Some(wu) = input.workload_units {
            subject.workload_units = Some(wu);
        }
        if let Some(th) = input.theory_hours {
            subject.theory_hours = Some(th);
        }
        if let Some(ph) = input.practical_hours {
            subject.practical_hours = Some(ph);
        }
        if let Some(core) = input.is_core {
            subject.is_core = core;
        }
        if let Some(elec) = input.is_elective {
            subject.is_elective = elec;
        }
        if let Some(lab) = input.is_lab_required {
            subject.is_lab_required = lab;
        }
        if let Some(max_s) = input.max_students_per_section {
            subject.max_students_per_section = Some(max_s);
        }
        if let Some(color) = input.color {
            subject.color = Some(color);
        }
        if let Some(icon) = input.icon {
            subject.icon = Some(icon);
        }
        if let Some(sort_order) = input.sort_order {
            subject.sort_order = Some(sort_order);
        }
        if let Some(scheme_opt) = input.default_scheme_id {
            subject.default_scheme_id = scheme_opt;
        }
        if let Some(active) = input.is_active {
            subject.is_active = active;
        }

        subject.updated_at = Utc::now();
        self.subject_repo.save(&subject).await?;

        Ok(subject)
    }

    /// List subjects
    pub async fn list_subjects(
        &self,
        org_id: Uuid,
        filter: SubjectFilter,
    ) -> Result<PaginatedList<Subject>, DomainError> {
        self.subject_repo.list(org_id, filter).await
    }

    /// List all subjects for an organization in configured system order
    pub async fn list_all_subjects(&self, org_id: Uuid) -> Result<Vec<Subject>, DomainError> {
        self.subject_repo.find_by_org(org_id).await
    }

    /// Get subject by ID
    pub async fn get_subject(&self, id: Uuid) -> Result<Option<Subject>, DomainError> {
        self.subject_repo.find_by_id(id).await
    }

    /// Create Section (Class)
    pub async fn create_section(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        input: CreateSectionInput,
    ) -> Result<Section, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SectionWrite)
            .await?;

        let normalized_name = input.name.trim().to_lowercase();
        let normalized_name_ar = input
            .name_ar
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        if normalized_name.is_empty() {
            return Err(DomainError::Validation("Section name is required".into()));
        }
        if input.capacity.is_some_and(|value| value <= 0) {
            return Err(DomainError::Validation(
                "Section capacity must be greater than zero".into(),
            ));
        }
        if self
            .section_repo
            .find_by_org(org_id)
            .await?
            .iter()
            .any(|s| {
                s.org_unit_id == input.unit_id
                    && s.level.as_deref().map(|l| l.trim().to_lowercase())
                        == input.level.as_deref().map(|l| l.trim().to_lowercase())
                    && (s.name.trim().to_lowercase() == normalized_name
                        || (!normalized_name_ar.is_empty()
                            && s.name_ar
                                .as_deref()
                                .unwrap_or_default()
                                .trim()
                                .to_lowercase()
                                == normalized_name_ar))
            })
        {
            return Err(DomainError::Conflict(format!(
                "A Section named '{}' already exists for this level",
                input.name.trim()
            )));
        }

        let now = Utc::now();
        let section_id = Uuid::new_v4();
        let code = input.code.unwrap_or_else(|| input.name.trim().to_string());

        let section = Section {
            id: section_id,
            org_id,
            org_unit_id: input.unit_id,
            section_type: input.section_type.unwrap_or_else(|| "class".to_string()),
            code: code.trim().to_string(),
            name: input.name.trim().to_string(),
            name_ar: input.name_ar,
            level: input.level.map(|l| l.trim().to_string()),
            track: input.track,
            capacity: Some(input.capacity.unwrap_or(30)),
            color: input
                .color
                .filter(|c| !c.trim().is_empty())
                .or_else(|| Some(default_academic_color(code.trim()))),
            assessment_scheme_id: input.assessment_scheme_id,
            is_active: true,
            is_deleted: false,
            deleted_at: None,
            created_at: now,
            updated_at: now,
        };

        self.section_repo.save(&section).await?;

        let _ = self
            .event_bus
            .publish(
                ctx,
                &DomainEvent::SectionCreated {
                    section_id,
                    org_id,
                    timestamp: now,
                },
            )
            .await;

        Ok(section)
    }

    /// Update Section (Class)
    pub async fn update_section(
        &self,
        ctx: &RequestContext,
        id: Uuid,
        input: UpdateSectionInput,
    ) -> Result<Section, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SectionWrite)
            .await?;

        let mut section = self
            .section_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| DomainError::NotFound(format!("Section {} not found", id)))?;

        if let Some(unit_id) = input.unit_id {
            section.org_unit_id = Some(unit_id);
        }
        if let Some(st) = input.section_type {
            section.section_type = st;
        }
        if let Some(code) = input.code {
            section.code = code;
        }
        if let Some(name) = input.name {
            section.name = name;
        }
        if let Some(name_ar) = input.name_ar {
            section.name_ar = Some(name_ar);
        }
        if let Some(level) = input.level {
            section.level = Some(level);
        }
        if let Some(track) = input.track {
            section.track = Some(track);
        }
        if let Some(capacity) = input.capacity {
            if capacity <= 0 {
                return Err(DomainError::Validation(
                    "Section capacity must be greater than zero".into(),
                ));
            }
            section.capacity = Some(capacity);
        }
        if let Some(color) = input.color {
            section.color = Some(color);
        }
        if let Some(scheme_opt) = input.assessment_scheme_id {
            if scheme_opt != section.assessment_scheme_id {
                let offerings = self
                    .section_subject_repo
                    .find_by_section(section.id)
                    .await?;
                for offering in offerings {
                    if self
                        .grade_repo
                        .has_grades_for_section_subject(section.org_id, offering.id)
                        .await?
                    {
                        return Err(DomainError::BusinessRule(
                            "Cannot change the assessment scheme of a section that already has recorded grades"
                                .into(),
                        ));
                    }
                }
            }
            section.assessment_scheme_id = scheme_opt;
        }
        if let Some(active) = input.is_active {
            section.is_active = active;
        }

        section.updated_at = Utc::now();
        self.section_repo.save(&section).await?;
        Ok(section)
    }

    /// List classes
    pub async fn list_sections(
        &self,
        org_id: Uuid,
        filter: SectionFilter,
    ) -> Result<PaginatedList<Section>, DomainError> {
        self.section_repo.list(org_id, filter).await
    }

    /// Get sections directory with aggregated student and subject counts for a period
    pub async fn get_sections_summary(
        &self,
        org_id: Uuid,
        period_id: Option<Uuid>,
    ) -> Result<crate::ports::repositories::SectionsSummary, DomainError> {
        self.section_repo.get_summary(org_id, period_id).await
    }

    /// Get Section by ID
    pub async fn get_section(&self, id: Uuid) -> Result<Option<Section>, DomainError> {
        self.section_repo.find_by_id(id).await
    }

    /// Soft-delete Section (Class)
    pub async fn delete_section(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::SectionDelete)
            .await?;

        let mut section = self
            .section_repo
            .find_by_id(id)
            .await?
            .filter(|s| s.org_id == ctx.tenant_id && !s.is_deleted)
            .ok_or_else(|| DomainError::NotFound(format!("Section {} not found", id)))?;

        if !(ctx.actor.is_system()
            && matches!(
                &ctx.source,
                crate::context::ActionSource::System | crate::context::ActionSource::Autopilot
            ))
        {
            if let Some(actor_id) = ctx.actor.id() {
                if let crate::ports::iam::PermissionScope::Units(roots) = self
                    .permission_checker
                    .permission_scope(actor_id, ctx.tenant_id, Permission::SectionDelete.as_str())
                    .await?
                {
                    if !section.org_unit_id.is_some_and(|uid| roots.contains(&uid)) {
                        return Err(DomainError::Unauthorized(
                            "Section is outside your authorized unit scope".into(),
                        ));
                    }
                }
            }
        }

        for offering in self.section_subject_repo.find_by_section(id).await? {
            if self
                .section_subject_repo
                .has_dependencies(offering.id)
                .await?
            {
                return Err(DomainError::Conflict(
                    "Cannot delete a section with existing lessons, grades, attendance records, or exam schedules. Deactivate it instead."
                        .into(),
                ));
            }
        }

        let now = Utc::now();
        section.is_deleted = true;
        section.is_active = false;
        section.deleted_at = Some(now);
        section.updated_at = now;

        self.section_repo.save(&section).await?;

        let _ = self
            .event_bus
            .publish(
                ctx,
                &DomainEvent::SectionDeleted {
                    section_id: id,
                    org_id: section.org_id,
                    timestamp: now,
                },
            )
            .await;

        Ok(())
    }

    /// Restore a soft-deleted Section (Class)
    pub async fn restore_section(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<Section, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SectionDelete)
            .await?;

        let mut section = self
            .section_repo
            .find_by_id(id)
            .await?
            .filter(|s| s.org_id == ctx.tenant_id)
            .ok_or_else(|| DomainError::NotFound(format!("Section {} not found", id)))?;

        if !section.is_deleted {
            return Ok(section);
        }

        section.is_deleted = false;
        section.is_active = true;
        section.deleted_at = None;
        section.updated_at = Utc::now();

        self.section_repo.save(&section).await?;
        Ok(section)
    }

    pub async fn list_deleted_sections(
        &self,
        ctx: &RequestContext,
    ) -> Result<Vec<Section>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SectionRead)
            .await?;
        self.section_repo.find_deleted_by_org(ctx.tenant_id).await
    }

    /// Assign teaching of a subject to a Section (SectionSubject)
    pub async fn assign_section_subject(
        &self,
        ctx: &RequestContext,
        input: AssignSectionSubjectInput,
    ) -> Result<SectionSubject, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SectionWrite)
            .await?;

        let now = Utc::now();
        if let Some(mut existing) = self
            .section_subject_repo
            .find_by_section_subject_period(input.section_id, input.subject_id, input.period_id)
            .await?
        {
            if existing.org_id != ctx.tenant_id {
                return Err(DomainError::Unauthorized("Organization mismatch".into()));
            }
            if existing.is_active {
                return Err(DomainError::Conflict(
                    "This subject is already assigned to this section for the selected period"
                        .into(),
                ));
            }
            existing.instructor_id = input.instructor_id;
            existing.assistant_instructor_id = input.assistant_instructor_id;
            existing.substitute_instructor_id = input.substitute_instructor_id;
            existing.scheme_id = input.scheme_id;
            existing.weekly_hours = input.weekly_hours;
            existing.theory_hours = input.theory_hours;
            existing.practical_hours = input.practical_hours;
            existing.assessment_config = input.assessment_config;
            existing.grade_groups = input.grade_groups;
            existing.capacity = input.capacity;
            existing.status = input.status.unwrap_or_else(|| "active".to_string());
            existing.is_active = true;
            existing.updated_at = Some(now);
            self.section_subject_repo.save(&existing).await?;
            return Ok(existing);
        }

        let cs_id = Uuid::new_v4();

        let cs = SectionSubject {
            id: cs_id,
            org_id: ctx.tenant_id,
            section_id: input.section_id,
            subject_id: input.subject_id,
            period_id: input.period_id,
            instructor_id: input.instructor_id,
            assistant_instructor_id: input.assistant_instructor_id,
            substitute_instructor_id: input.substitute_instructor_id,
            scheme_id: input.scheme_id,
            weekly_hours: input.weekly_hours,
            theory_hours: input.theory_hours,
            practical_hours: input.practical_hours,
            assessment_config: input.assessment_config,
            grade_groups: input.grade_groups,
            capacity: input.capacity,
            status: input.status.unwrap_or_else(|| "active".to_string()),
            is_active: true,
            created_at: Some(now),
            updated_at: Some(now),
        };

        self.section_subject_repo.save(&cs).await?;

        let _ = self
            .event_bus
            .publish(
                ctx,
                &DomainEvent::SectionSubjectAssigned {
                    section_subject_id: cs_id,
                    section_id: input.section_id,
                    subject_id: input.subject_id,
                    timestamp: now,
                },
            )
            .await;

        Ok(cs)
    }

    /// Get SectionSubject by ID
    pub async fn get_section_subject(
        &self,
        id: Uuid,
    ) -> Result<Option<SectionSubject>, DomainError> {
        self.section_subject_repo.find_by_id(id).await
    }

    /// Update SectionSubject (supports clearing nullable fields such as instructor_id)
    pub async fn update_section_subject(
        &self,
        ctx: &RequestContext,
        id: Uuid,
        input: UpdateSectionSubjectInput,
    ) -> Result<SectionSubject, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SectionWrite)
            .await?;

        let mut cs = self
            .section_subject_repo
            .find_by_id(id)
            .await?
            .filter(|item| item.org_id == ctx.tenant_id)
            .ok_or_else(|| DomainError::NotFound(format!("SectionSubject {} not found", id)))?;

        if let Some(new_scheme) = input.scheme_id
            && new_scheme != cs.scheme_id
            && self
                .grade_repo
                .has_grades_for_section_subject(ctx.tenant_id, cs.id)
                .await?
        {
            return Err(DomainError::BusinessRule(
                "Cannot change the assessment scheme of a subject offering that already has recorded grades"
                    .into(),
            ));
        }

        apply_section_subject_update(&mut cs, &input)?;
        cs.updated_at = Some(Utc::now());
        self.section_subject_repo.save(&cs).await?;
        Ok(cs)
    }

    /// Batch update multiple SectionSubject assignments (assign/unassign teachers, hours, status)
    pub async fn batch_update_section_subjects(
        &self,
        ctx: &RequestContext,
        input: BatchUpdateSectionSubjectsInput,
    ) -> Result<Vec<SectionSubject>, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SectionWrite)
            .await?;

        if input.ids.is_empty() {
            return Err(DomainError::Validation(
                "At least one assignment ID is required".into(),
            ));
        }

        let patch = UpdateSectionSubjectInput {
            instructor_id: input.instructor_id,
            assistant_instructor_id: input.assistant_instructor_id,
            substitute_instructor_id: input.substitute_instructor_id,
            scheme_id: input.scheme_id,
            weekly_hours: input.weekly_hours,
            status: input.status,
            is_active: input.is_active,
            ..Default::default()
        };

        let mut updated = Vec::with_capacity(input.ids.len());
        let now = Utc::now();
        for id in input.ids {
            let mut cs = self
                .section_subject_repo
                .find_by_id(id)
                .await?
                .filter(|item| item.org_id == ctx.tenant_id)
                .ok_or_else(|| DomainError::NotFound(format!("SectionSubject {} not found", id)))?;
            if let Some(new_scheme) = patch.scheme_id
                && new_scheme != cs.scheme_id
                && self
                    .grade_repo
                    .has_grades_for_section_subject(ctx.tenant_id, cs.id)
                    .await?
            {
                return Err(DomainError::BusinessRule(
                    "Cannot change the assessment scheme of a subject offering that already has recorded grades"
                        .into(),
                ));
            }
            apply_section_subject_update(&mut cs, &patch)?;
            cs.updated_at = Some(now);
            self.section_subject_repo.save(&cs).await?;
            updated.push(cs);
        }

        Ok(updated)
    }

    /// Copy active SectionSubject assignments from one academic period to another
    pub async fn copy_period_section_subjects(
        &self,
        ctx: &RequestContext,
        input: CopyPeriodSectionSubjectsInput,
    ) -> Result<CopyPeriodSectionSubjectsResult, DomainError> {
        self.permission_checker
            .check(ctx, Permission::SectionWrite)
            .await?;

        if input.source_period_id == input.target_period_id {
            return Err(DomainError::Validation(
                "Source and target academic periods must be different".into(),
            ));
        }

        let source_items = self
            .list_all_section_subjects(
                ctx.tenant_id,
                SectionSubjectFilter {
                    period_id: Some(input.source_period_id),
                    ..Default::default()
                },
            )
            .await?;

        let target_items = self
            .list_all_section_subjects(
                ctx.tenant_id,
                SectionSubjectFilter {
                    period_id: Some(input.target_period_id),
                    ..Default::default()
                },
            )
            .await?;

        let existing_keys: std::collections::HashSet<(Uuid, Uuid)> = target_items
            .into_iter()
            .map(|item| (item.section_id, item.subject_id))
            .collect();

        let section_filter: Option<std::collections::HashSet<Uuid>> = input
            .section_ids
            .filter(|ids| !ids.is_empty())
            .map(|ids| ids.into_iter().collect());

        let now = Utc::now();
        let mut created = Vec::new();
        let mut skipped_count = 0usize;

        for source in source_items.into_iter().filter(|item| item.is_active) {
            if let Some(ref allowed) = section_filter {
                if !allowed.contains(&source.section_id) {
                    continue;
                }
            }
            if existing_keys.contains(&(source.section_id, source.subject_id)) {
                skipped_count += 1;
                continue;
            }

            let cs = SectionSubject {
                id: Uuid::new_v4(),
                org_id: ctx.tenant_id,
                section_id: source.section_id,
                subject_id: source.subject_id,
                period_id: input.target_period_id,
                instructor_id: if input.include_teachers {
                    source.instructor_id
                } else {
                    None
                },
                assistant_instructor_id: if input.include_teachers {
                    source.assistant_instructor_id
                } else {
                    None
                },
                substitute_instructor_id: if input.include_teachers {
                    source.substitute_instructor_id
                } else {
                    None
                },
                scheme_id: source.scheme_id,
                weekly_hours: source.weekly_hours,
                theory_hours: source.theory_hours,
                practical_hours: source.practical_hours,
                assessment_config: source.assessment_config,
                grade_groups: source.grade_groups,
                capacity: source.capacity,
                status: "active".to_string(),
                is_active: true,
                created_at: Some(now),
                updated_at: Some(now),
            };
            self.section_subject_repo.save(&cs).await?;
            created.push(cs);
        }

        Ok(CopyPeriodSectionSubjectsResult {
            copied_count: created.len(),
            skipped_count,
            items: created,
        })
    }

    /// Delete a SectionSubject assignment when it has no dependent lessons, grades, attendance, or exams
    pub async fn delete_section_subject(
        &self,
        ctx: &RequestContext,
        id: Uuid,
    ) -> Result<(), DomainError> {
        self.permission_checker
            .check(ctx, Permission::SectionWrite)
            .await?;

        let _cs = self
            .section_subject_repo
            .find_by_id(id)
            .await?
            .filter(|item| item.org_id == ctx.tenant_id)
            .ok_or_else(|| DomainError::NotFound(format!("SectionSubject {} not found", id)))?;

        if self.section_subject_repo.has_dependencies(id).await? {
            return Err(DomainError::Conflict(
                "Cannot delete an assignment with existing scheduled lessons, grades, attendance records, or exam schedules. Unassign the teacher or deactivate it instead."
                    .into(),
            ));
        }

        self.section_subject_repo.delete(id).await
    }

    /// List Section subjects
    pub async fn list_section_subjects(
        &self,
        org_id: Uuid,
        filter: SectionSubjectFilter,
    ) -> Result<PaginatedList<SectionSubject>, DomainError> {
        self.section_subject_repo.list(org_id, filter).await
    }

    pub async fn list_all_section_subjects(
        &self,
        org_id: Uuid,
        mut filter: SectionSubjectFilter,
    ) -> Result<Vec<SectionSubject>, DomainError> {
        let mut items = Vec::new();
        let mut page = 1;

        loop {
            filter.pagination = Some(PaginationParams {
                page: Some(page),
                page_size: Some(PaginationParams::MAX_PAGE_SIZE),
                ..Default::default()
            });
            let result = self
                .section_subject_repo
                .list(org_id, filter.clone())
                .await?;
            let total_pages = result.total_pages;
            let received = result.items.len();
            items.extend(result.items);

            if page >= total_pages {
                break;
            }
            if received == 0 {
                return Err(DomainError::Internal(
                    "Section subject pagination returned an empty page before completion"
                        .to_string(),
                ));
            }

            page += 1;
        }

        Ok(items)
    }

    /// Check prerequisites for a student before enrolling in a subject
    pub async fn check_prerequisites(
        &self,
        student_id: Uuid,
        subject_id: Uuid,
    ) -> Result<Vec<PrerequisiteCheckResult>, DomainError> {
        let prereqs = self.prereq_repo.find_by_subject(subject_id).await?;
        let student_grades = self.grade_repo.find_by_student(student_id).await?;

        let mut results = Vec::new();

        for prereq in prereqs {
            // Find grade for the prerequisite subject by resolving SectionSubject -> Subject
            let mut matching_grade = None;
            for g in &student_grades {
                if let Some(cs) = self
                    .section_subject_repo
                    .find_by_id(g.section_subject_id)
                    .await?
                {
                    if cs.subject_id == prereq.prerequisite_subject_id {
                        matching_grade = Some(g);
                        break;
                    }
                }
            }

            let (is_satisfied, current_score, failure_reason) = match matching_grade {
                Some(g) => {
                    if let Some(min_s) = prereq.min_score {
                        if g.score >= min_s {
                            (true, Some(g.score), None)
                        } else {
                            (
                                false,
                                Some(g.score),
                                Some(format!(
                                    "Score {} is below required minimum {}",
                                    g.score, min_s
                                )),
                            )
                        }
                    } else {
                        (true, Some(g.score), None)
                    }
                }
                None => {
                    let rt = prereq.requirement_type.as_str();
                    if rt == "mandatory" || rt == "enforce" {
                        (
                            false,
                            None,
                            Some("Prerequisite course has not been taken".into()),
                        )
                    } else if rt == "recommended" {
                        (true, None, Some("Recommended course not completed".into()))
                    } else {
                        // corequisite or unknown
                        (true, None, None)
                    }
                }
            };

            results.push(PrerequisiteCheckResult {
                subject_id,
                prerequisite_subject_id: prereq.prerequisite_subject_id,
                requirement_type: prereq.requirement_type,
                is_satisfied,
                min_score_required: prereq.min_score,
                current_score,
                failure_reason,
            });
        }

        Ok(results)
    }
}

fn apply_section_subject_update(
    cs: &mut SectionSubject,
    input: &UpdateSectionSubjectInput,
) -> Result<(), DomainError> {
    if let Some(ins) = input.instructor_id {
        cs.instructor_id = ins;
    }
    if let Some(asst) = input.assistant_instructor_id {
        cs.assistant_instructor_id = asst;
    }
    if let Some(sub) = input.substitute_instructor_id {
        cs.substitute_instructor_id = sub;
    }
    if let Some(scheme) = input.scheme_id {
        cs.scheme_id = scheme;
    }
    if let Some(wh) = input.weekly_hours {
        if !(0..=60).contains(&wh) {
            return Err(DomainError::Validation(
                "Weekly hours must be between 0 and 60".into(),
            ));
        }
        cs.weekly_hours = Some(wh);
    }
    if let Some(th) = input.theory_hours {
        cs.theory_hours = Some(th);
    }
    if let Some(ph) = input.practical_hours {
        cs.practical_hours = Some(ph);
    }
    if let Some(ref cfg) = input.assessment_config {
        cs.assessment_config = Some(cfg.clone());
    }
    if let Some(ref gg) = input.grade_groups {
        cs.grade_groups = Some(gg.clone());
    }
    if let Some(cap) = input.capacity {
        cs.capacity = Some(cap);
    }
    if let Some(ref status) = input.status {
        cs.status = status.clone();
    }
    if let Some(active) = input.is_active {
        cs.is_active = active;
    }
    Ok(())
}

#[cfg(test)]
mod academic_service_tests {
    use super::*;
    use std::sync::Mutex;

    struct AllowPermissions;

    #[async_trait::async_trait]
    impl PermissionCheckerPort for AllowPermissions {
        async fn check(
            &self,
            _ctx: &RequestContext,
            _permission: Permission,
        ) -> Result<(), DomainError> {
            Ok(())
        }
    }

    struct NoopEventBus;

    #[async_trait::async_trait]
    impl EventBus for NoopEventBus {
        async fn publish(
            &self,
            _ctx: &RequestContext,
            _event: &DomainEvent,
        ) -> Result<(), DomainError> {
            Ok(())
        }
    }

    struct InMemorySubjectRepo {
        subjects: Mutex<Vec<Subject>>,
    }

    #[async_trait::async_trait]
    impl SubjectRepository for InMemorySubjectRepo {
        async fn find_by_id(&self, id: Uuid) -> Result<Option<Subject>, DomainError> {
            Ok(self
                .subjects
                .lock()
                .unwrap()
                .iter()
                .find(|s| s.id == id)
                .cloned())
        }
        async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<Subject>, DomainError> {
            let mut list: Vec<Subject> = self
                .subjects
                .lock()
                .unwrap()
                .iter()
                .filter(|s| s.org_id == org_id)
                .cloned()
                .collect();
            list.sort_by_key(|s| (s.sort_order.unwrap_or(i32::MAX), s.name.clone()));
            Ok(list)
        }
        async fn list(
            &self,
            org_id: Uuid,
            _filter: SubjectFilter,
        ) -> Result<PaginatedList<Subject>, DomainError> {
            let items = self.find_by_org(org_id).await?;
            let total = items.len() as u64;
            Ok(PaginatedList::new(items, total, 1, 100))
        }
        async fn save(&self, subject: &Subject) -> Result<(), DomainError> {
            let mut guard = self.subjects.lock().unwrap();
            if let Some(existing) = guard.iter_mut().find(|s| s.id == subject.id) {
                *existing = subject.clone();
            } else {
                guard.push(subject.clone());
            }
            Ok(())
        }
    }

    struct EmptySectionRepo;
    #[async_trait::async_trait]
    impl SectionRepository for EmptySectionRepo {
        async fn find_by_id(&self, _id: Uuid) -> Result<Option<Section>, DomainError> {
            Ok(None)
        }
        async fn find_by_period(&self, _period_id: Uuid) -> Result<Vec<Section>, DomainError> {
            Ok(vec![])
        }
        async fn find_by_org(&self, _org_id: Uuid) -> Result<Vec<Section>, DomainError> {
            Ok(vec![])
        }
        async fn list(
            &self,
            _org_id: Uuid,
            _filter: SectionFilter,
        ) -> Result<PaginatedList<Section>, DomainError> {
            Ok(PaginatedList::empty(20))
        }
        async fn get_summary(
            &self,
            _org_id: Uuid,
            period_id: Option<Uuid>,
        ) -> Result<crate::ports::repositories::SectionsSummary, DomainError> {
            Ok(crate::ports::repositories::SectionsSummary {
                period_id,
                ..Default::default()
            })
        }
        async fn save(&self, _section: &Section) -> Result<(), DomainError> {
            Ok(())
        }
    }

    struct InMemorySectionSubjectRepo {
        items: Mutex<Vec<SectionSubject>>,
        dependencies: Mutex<std::collections::HashSet<Uuid>>,
    }

    #[async_trait::async_trait]
    impl SectionSubjectRepository for InMemorySectionSubjectRepo {
        async fn find_by_id(&self, id: Uuid) -> Result<Option<SectionSubject>, DomainError> {
            Ok(self
                .items
                .lock()
                .unwrap()
                .iter()
                .find(|i| i.id == id)
                .cloned())
        }
        async fn find_by_section_subject_period(
            &self,
            section_id: Uuid,
            subject_id: Uuid,
            period_id: Uuid,
        ) -> Result<Option<SectionSubject>, DomainError> {
            Ok(self
                .items
                .lock()
                .unwrap()
                .iter()
                .find(|i| {
                    i.section_id == section_id
                        && i.subject_id == subject_id
                        && i.period_id == period_id
                })
                .cloned())
        }
        async fn find_by_section(
            &self,
            section_id: Uuid,
        ) -> Result<Vec<SectionSubject>, DomainError> {
            Ok(self
                .items
                .lock()
                .unwrap()
                .iter()
                .filter(|i| i.section_id == section_id)
                .cloned()
                .collect())
        }
        async fn find_by_section_and_period(
            &self,
            section_id: Uuid,
            period_id: Uuid,
        ) -> Result<Vec<SectionSubject>, DomainError> {
            Ok(self
                .items
                .lock()
                .unwrap()
                .iter()
                .filter(|i| i.section_id == section_id && i.period_id == period_id)
                .cloned()
                .collect())
        }
        async fn find_by_period(
            &self,
            period_id: Uuid,
        ) -> Result<Vec<SectionSubject>, DomainError> {
            Ok(self
                .items
                .lock()
                .unwrap()
                .iter()
                .filter(|i| i.period_id == period_id)
                .cloned()
                .collect())
        }
        async fn find_by_teacher(
            &self,
            teacher_id: Uuid,
            period_id: Uuid,
        ) -> Result<Vec<SectionSubject>, DomainError> {
            Ok(self
                .items
                .lock()
                .unwrap()
                .iter()
                .filter(|i| i.period_id == period_id && i.instructor_id == Some(teacher_id))
                .cloned()
                .collect())
        }
        async fn list(
            &self,
            org_id: Uuid,
            filter: SectionSubjectFilter,
        ) -> Result<PaginatedList<SectionSubject>, DomainError> {
            let items: Vec<SectionSubject> = self
                .items
                .lock()
                .unwrap()
                .iter()
                .filter(|i| {
                    i.org_id == org_id
                        && filter.section_id.is_none_or(|sid| i.section_id == sid)
                        && filter.subject_id.is_none_or(|sub| i.subject_id == sub)
                        && filter.period_id.is_none_or(|pid| i.period_id == pid)
                })
                .cloned()
                .collect();
            let total = items.len() as u64;
            Ok(PaginatedList::new(items, total, 1, 100))
        }
        async fn has_dependencies(&self, id: Uuid) -> Result<bool, DomainError> {
            Ok(self.dependencies.lock().unwrap().contains(&id))
        }
        async fn delete(&self, id: Uuid) -> Result<(), DomainError> {
            self.items.lock().unwrap().retain(|i| i.id != id);
            Ok(())
        }
        async fn save(&self, section_subject: &SectionSubject) -> Result<(), DomainError> {
            let mut guard = self.items.lock().unwrap();
            if let Some(existing) = guard.iter_mut().find(|i| i.id == section_subject.id) {
                *existing = section_subject.clone();
            } else {
                guard.push(section_subject.clone());
            }
            Ok(())
        }
    }

    struct EmptyPrereqRepo;
    #[async_trait::async_trait]
    impl PrerequisiteRepository for EmptyPrereqRepo {
        async fn find_by_subject(
            &self,
            _subject_id: Uuid,
        ) -> Result<Vec<orbis_domain::entities::prerequisite::Prerequisite>, DomainError> {
            Ok(vec![])
        }
        async fn find_by_org(
            &self,
            _org_id: Uuid,
        ) -> Result<Vec<orbis_domain::entities::prerequisite::Prerequisite>, DomainError> {
            Ok(vec![])
        }
        async fn save(
            &self,
            _prereq: &orbis_domain::entities::prerequisite::Prerequisite,
        ) -> Result<(), DomainError> {
            Ok(())
        }
        async fn delete(&self, _id: Uuid) -> Result<(), DomainError> {
            Ok(())
        }
    }

    struct EmptyGradeRepo;
    #[async_trait::async_trait]
    impl GradeRepository for EmptyGradeRepo {
        async fn find_by_id(
            &self,
            _id: Uuid,
        ) -> Result<Option<orbis_domain::entities::grade::Grade>, DomainError> {
            Ok(None)
        }
        async fn find_by_org_and_student(
            &self,
            _org_id: Uuid,
            _student_id: Uuid,
        ) -> Result<Vec<orbis_domain::entities::grade::Grade>, DomainError> {
            Ok(vec![])
        }
        async fn find_by_student(
            &self,
            _student_id: Uuid,
        ) -> Result<Vec<orbis_domain::entities::grade::Grade>, DomainError> {
            Ok(vec![])
        }
        async fn find_by_org_student_and_subject(
            &self,
            _org_id: Uuid,
            _student_id: Uuid,
            _cs_id: Uuid,
        ) -> Result<Vec<orbis_domain::entities::grade::Grade>, DomainError> {
            Ok(vec![])
        }
        async fn find_by_student_and_subject(
            &self,
            _student_id: Uuid,
            _cs_id: Uuid,
        ) -> Result<Vec<orbis_domain::entities::grade::Grade>, DomainError> {
            Ok(vec![])
        }
        async fn find_by_org_student_and_period(
            &self,
            _org_id: Uuid,
            _student_id: Uuid,
            _period_id: Uuid,
        ) -> Result<Vec<orbis_domain::entities::grade::Grade>, DomainError> {
            Ok(vec![])
        }
        async fn find_by_student_and_period(
            &self,
            _student_id: Uuid,
            _period_id: Uuid,
        ) -> Result<Vec<orbis_domain::entities::grade::Grade>, DomainError> {
            Ok(vec![])
        }
        async fn find_by_enrollment(
            &self,
            _enrollment_id: Uuid,
        ) -> Result<Vec<orbis_domain::entities::grade::Grade>, DomainError> {
            Ok(vec![])
        }
        async fn find_by_org_and_section_subject(
            &self,
            _org_id: Uuid,
            _section_subject_id: Uuid,
        ) -> Result<Vec<orbis_domain::entities::grade::Grade>, DomainError> {
            Ok(vec![])
        }
        async fn find_by_section_subject(
            &self,
            _section_subject_id: Uuid,
        ) -> Result<Vec<orbis_domain::entities::grade::Grade>, DomainError> {
            Ok(vec![])
        }
        async fn list(
            &self,
            _org_id: Uuid,
            _filter: orbis_domain::queries::filters::GradeFilter,
        ) -> Result<PaginatedList<orbis_domain::entities::grade::Grade>, DomainError> {
            Ok(PaginatedList::empty(20))
        }
        async fn save(
            &self,
            grade: &orbis_domain::entities::grade::Grade,
            _ctx: &crate::context::RequestContext,
        ) -> Result<orbis_domain::entities::grade::Grade, DomainError> {
            Ok(grade.clone())
        }
        async fn save_batch(
            &self,
            grades: &[orbis_domain::entities::grade::Grade],
            _ctx: &crate::context::RequestContext,
        ) -> Result<Vec<orbis_domain::entities::grade::Grade>, DomainError> {
            Ok(grades.to_vec())
        }
        async fn delete(&self, _id: Uuid, _actor_id: Option<Uuid>) -> Result<(), DomainError> {
            Ok(())
        }
    }

    fn build_service() -> (AcademicService, Arc<InMemorySectionSubjectRepo>) {
        let ss_repo = Arc::new(InMemorySectionSubjectRepo {
            items: Mutex::new(Vec::new()),
            dependencies: Mutex::new(std::collections::HashSet::new()),
        });
        let service = AcademicService::new(
            Arc::new(InMemorySubjectRepo {
                subjects: Mutex::new(Vec::new()),
            }),
            Arc::new(EmptySectionRepo),
            ss_repo.clone(),
            Arc::new(EmptyPrereqRepo),
            Arc::new(EmptyGradeRepo),
            Arc::new(NoopEventBus),
            Arc::new(AllowPermissions),
        );
        (service, ss_repo)
    }

    fn ctx_for(org_id: Uuid) -> RequestContext {
        RequestContext {
            tenant_id: org_id,
            actor: orbis_domain::iam::actor::Actor::User(Uuid::new_v4()),
            request_id: "test".into(),
            source: crate::context::ActionSource::Api,
            org_unit_path: None,
        }
    }

    #[tokio::test]
    async fn update_section_subject_can_unassign_and_reassign_teacher() {
        let org_id = Uuid::new_v4();
        let ctx = ctx_for(org_id);
        let (service, _) = build_service();
        let teacher_id = Uuid::new_v4();
        let created = service
            .assign_section_subject(
                &ctx,
                AssignSectionSubjectInput {
                    section_id: Uuid::new_v4(),
                    subject_id: Uuid::new_v4(),
                    period_id: Uuid::new_v4(),
                    instructor_id: Some(teacher_id),
                    assistant_instructor_id: None,
                    substitute_instructor_id: None,
                    scheme_id: None,
                    weekly_hours: Some(4),
                    theory_hours: None,
                    practical_hours: None,
                    assessment_config: None,
                    grade_groups: None,
                    capacity: None,
                    status: None,
                },
            )
            .await
            .unwrap();
        assert_eq!(created.instructor_id, Some(teacher_id));

        // Omitting instructor_id keeps it
        let kept = service
            .update_section_subject(
                &ctx,
                created.id,
                UpdateSectionSubjectInput {
                    weekly_hours: Some(5),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(kept.instructor_id, Some(teacher_id));
        assert_eq!(kept.weekly_hours, Some(5));

        // Passing Some(None) unassigns the teacher
        let unassigned = service
            .update_section_subject(
                &ctx,
                created.id,
                UpdateSectionSubjectInput {
                    instructor_id: Some(None),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(unassigned.instructor_id, None);
    }

    #[tokio::test]
    async fn delete_and_batch_and_copy_section_subjects_work() {
        let org_id = Uuid::new_v4();
        let ctx = ctx_for(org_id);
        let (service, ss_repo) = build_service();
        let period_1 = Uuid::new_v4();
        let period_2 = Uuid::new_v4();
        let section_id = Uuid::new_v4();
        let subject_id = Uuid::new_v4();
        let teacher_id = Uuid::new_v4();

        let cs = service
            .assign_section_subject(
                &ctx,
                AssignSectionSubjectInput {
                    section_id,
                    subject_id,
                    period_id: period_1,
                    instructor_id: Some(teacher_id),
                    assistant_instructor_id: None,
                    substitute_instructor_id: None,
                    scheme_id: None,
                    weekly_hours: Some(3),
                    theory_hours: None,
                    practical_hours: None,
                    assessment_config: None,
                    grade_groups: None,
                    capacity: None,
                    status: None,
                },
            )
            .await
            .unwrap();

        // Duplicate active assignment returns conflict
        let dup = service
            .assign_section_subject(
                &ctx,
                AssignSectionSubjectInput {
                    section_id,
                    subject_id,
                    period_id: period_1,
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
                    status: None,
                },
            )
            .await;
        assert!(matches!(dup, Err(DomainError::Conflict(_))));

        // Copy period 1 -> period 2
        let copied = service
            .copy_period_section_subjects(
                &ctx,
                CopyPeriodSectionSubjectsInput {
                    source_period_id: period_1,
                    target_period_id: period_2,
                    section_ids: None,
                    include_teachers: true,
                },
            )
            .await
            .unwrap();
        assert_eq!(copied.copied_count, 1);
        assert_eq!(copied.items[0].instructor_id, Some(teacher_id));

        // Batch unassign
        let batch = service
            .batch_update_section_subjects(
                &ctx,
                BatchUpdateSectionSubjectsInput {
                    ids: vec![cs.id, copied.items[0].id],
                    instructor_id: Some(None),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert!(batch.iter().all(|item| item.instructor_id.is_none()));

        // Dependency blocks delete; removing dependency allows delete
        ss_repo.dependencies.lock().unwrap().insert(cs.id);
        assert!(matches!(
            service.delete_section_subject(&ctx, cs.id).await,
            Err(DomainError::Conflict(_))
        ));
        ss_repo.dependencies.lock().unwrap().remove(&cs.id);
        service.delete_section_subject(&ctx, cs.id).await.unwrap();
    }
}
