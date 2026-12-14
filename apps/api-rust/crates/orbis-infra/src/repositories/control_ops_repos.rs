use async_trait::async_trait;
use orbis_app::context::RequestContext;
use orbis_app::ports::repositories::{
    ExamCommitteeAssignmentRepository, ExamCommitteeRepository, ExamCustodyLogRepository,
};
use orbis_domain::entities::exam_committee::{
    ExamCommittee as DomainExamCommittee, ExamCommitteeAssignment as DomainExamCommitteeAssignment,
};
use orbis_domain::entities::exam_control_ops::ExamCustodyLog as DomainExamCustodyLog;
use orbis_domain::errors::DomainError;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder, Set,
    TransactionTrait,
};
use uuid::Uuid;

use crate::models::{
    exam_committee::{self, Entity as ExamCommitteeEntity},
    exam_committee_assignment::{self, Entity as ExamCommitteeAssignmentEntity},
    exam_custody_log::{self, Entity as ExamCustodyLogEntity},
};

pub struct ControlOpsRepoImpl {
    pub db: DatabaseConnection,
}

fn committee_from_model(m: exam_committee::Model) -> DomainExamCommittee {
    DomainExamCommittee {
        id: m.id,
        org_id: m.org_id,
        exam_session_id: m.exam_session_id,
        room_id: m.room_id,
        code: m.code,
        name: m.name,
        name_ar: m.name_ar,
        location: m.location,
        capacity: m.capacity,
        committee_type: m.committee_type,
        rule_group: m.rule_group,
        sort_order: m.sort_order,
        notes: m.notes,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

fn assignment_from_model(m: exam_committee_assignment::Model) -> DomainExamCommitteeAssignment {
    DomainExamCommitteeAssignment {
        id: m.id,
        org_id: m.org_id,
        exam_session_id: m.exam_session_id,
        committee_id: m.committee_id,
        exam_schedule_id: m.exam_schedule_id,
        student_id: m.student_id,
        grade_level_id: m.grade_level_id,
        section_id: m.section_id,
        subgroup_label: m.subgroup_label,
        seat_position: m.seat_position,
        is_pinned: m.is_pinned,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

fn custody_from_model(m: exam_custody_log::Model) -> DomainExamCustodyLog {
    DomainExamCustodyLog {
        id: m.id,
        org_id: m.org_id,
        exam_session_id: m.exam_session_id,
        exam_schedule_id: m.exam_schedule_id,
        committee_id: m.committee_id,
        event_type: m.event_type,
        envelope_code: m.envelope_code,
        seal_number: m.seal_number,
        paper_count: m.paper_count,
        absent_count: m.absent_count,
        recorded_by: m.recorded_by,
        verified_by: m.verified_by,
        notes: m.notes,
        occurred_at: m.occurred_at,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

#[async_trait]
impl ExamCommitteeRepository for ControlOpsRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainExamCommittee>, DomainError> {
        let model = ExamCommitteeEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(committee_from_model))
    }

    async fn find_by_session(
        &self,
        session_id: Uuid,
    ) -> Result<Vec<DomainExamCommittee>, DomainError> {
        let models = ExamCommitteeEntity::find()
            .filter(exam_committee::Column::ExamSessionId.eq(session_id))
            .order_by_asc(exam_committee::Column::SortOrder)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(committee_from_model).collect())
    }

    async fn save(
        &self,
        ctx: &RequestContext,
        committee: &DomainExamCommittee,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != committee.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let existing = ExamCommitteeEntity::find_by_id(committee.id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let active = exam_committee::ActiveModel {
            id: Set(committee.id),
            org_id: Set(committee.org_id),
            exam_session_id: Set(committee.exam_session_id),
            room_id: Set(committee.room_id),
            code: Set(committee.code.trim().to_owned()),
            name: Set(committee.name.trim().to_owned()),
            name_ar: Set(committee.name_ar.clone()),
            location: Set(committee.location.clone()),
            capacity: Set(committee.capacity),
            committee_type: Set(committee.committee_type.clone()),
            rule_group: Set(committee.rule_group.clone()),
            sort_order: Set(committee.sort_order),
            notes: Set(committee.notes.clone()),
            created_at: Set(committee.created_at),
            updated_at: Set(committee.updated_at),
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

    async fn delete(
        &self,
        ctx: &RequestContext,
        committee: &DomainExamCommittee,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != committee.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let res = ExamCommitteeEntity::delete_many()
            .filter(exam_committee::Column::Id.eq(committee.id))
            .filter(exam_committee::Column::OrgId.eq(ctx.tenant_id))
            .exec(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if res.rows_affected == 0 {
            return Err(DomainError::NotFound("Exam committee not found".into()));
        }
        Ok(())
    }
}

#[async_trait]
impl ExamCommitteeAssignmentRepository for ControlOpsRepoImpl {
    async fn find_by_session(
        &self,
        session_id: Uuid,
    ) -> Result<Vec<DomainExamCommitteeAssignment>, DomainError> {
        let models = ExamCommitteeAssignmentEntity::find()
            .filter(exam_committee_assignment::Column::ExamSessionId.eq(session_id))
            .order_by_asc(exam_committee_assignment::Column::SeatPosition)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(assignment_from_model).collect())
    }

    async fn find_by_committee(
        &self,
        committee_id: Uuid,
    ) -> Result<Vec<DomainExamCommitteeAssignment>, DomainError> {
        let models = ExamCommitteeAssignmentEntity::find()
            .filter(exam_committee_assignment::Column::CommitteeId.eq(committee_id))
            .order_by_asc(exam_committee_assignment::Column::SeatPosition)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(assignment_from_model).collect())
    }

    async fn replace_session_assignments(
        &self,
        ctx: &RequestContext,
        session_id: Uuid,
        schedule_id: Option<Uuid>,
        assignments: &[DomainExamCommitteeAssignment],
    ) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let mut delete_q = ExamCommitteeAssignmentEntity::delete_many()
            .filter(exam_committee_assignment::Column::ExamSessionId.eq(session_id))
            .filter(exam_committee_assignment::Column::OrgId.eq(ctx.tenant_id))
            .filter(exam_committee_assignment::Column::IsPinned.eq(false));
        delete_q = match schedule_id {
            Some(sid) => delete_q.filter(exam_committee_assignment::Column::ExamScheduleId.eq(sid)),
            None => delete_q.filter(exam_committee_assignment::Column::ExamScheduleId.is_null()),
        };
        delete_q
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        for batch in assignments.chunks(100) {
            let active_models = batch
                .iter()
                .map(|a| exam_committee_assignment::ActiveModel {
                    id: Set(a.id),
                    org_id: Set(a.org_id),
                    exam_session_id: Set(a.exam_session_id),
                    committee_id: Set(a.committee_id),
                    exam_schedule_id: Set(a.exam_schedule_id),
                    student_id: Set(a.student_id),
                    grade_level_id: Set(a.grade_level_id),
                    section_id: Set(a.section_id),
                    subgroup_label: Set(a.subgroup_label.clone()),
                    seat_position: Set(a.seat_position),
                    is_pinned: Set(a.is_pinned),
                    created_at: Set(a.created_at),
                    updated_at: Set(a.updated_at),
                });
            ExamCommitteeAssignmentEntity::insert_many(active_models)
                .exec(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
        }
        txn.commit()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))
    }

    async fn save(
        &self,
        ctx: &RequestContext,
        assignment: &DomainExamCommitteeAssignment,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != assignment.org_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let existing = ExamCommitteeAssignmentEntity::find_by_id(assignment.id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let active = exam_committee_assignment::ActiveModel {
            id: Set(assignment.id),
            org_id: Set(assignment.org_id),
            exam_session_id: Set(assignment.exam_session_id),
            committee_id: Set(assignment.committee_id),
            exam_schedule_id: Set(assignment.exam_schedule_id),
            student_id: Set(assignment.student_id),
            grade_level_id: Set(assignment.grade_level_id),
            section_id: Set(assignment.section_id),
            subgroup_label: Set(assignment.subgroup_label.clone()),
            seat_position: Set(assignment.seat_position),
            is_pinned: Set(assignment.is_pinned),
            created_at: Set(assignment.created_at),
            updated_at: Set(assignment.updated_at),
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

    async fn delete_by_id(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError> {
        let res = ExamCommitteeAssignmentEntity::delete_many()
            .filter(exam_committee_assignment::Column::Id.eq(id))
            .filter(exam_committee_assignment::Column::OrgId.eq(ctx.tenant_id))
            .exec(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if res.rows_affected == 0 {
            return Err(DomainError::NotFound(
                "Committee assignment not found".into(),
            ));
        }
        Ok(())
    }
}

#[async_trait]
impl ExamCustodyLogRepository for ControlOpsRepoImpl {
    async fn find_by_session(
        &self,
        session_id: Uuid,
    ) -> Result<Vec<DomainExamCustodyLog>, DomainError> {
        let models = ExamCustodyLogEntity::find()
            .filter(exam_custody_log::Column::ExamSessionId.eq(session_id))
            .order_by_desc(exam_custody_log::Column::OccurredAt)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(custody_from_model).collect())
    }

    async fn find_by_schedule(
        &self,
        schedule_id: Uuid,
    ) -> Result<Vec<DomainExamCustodyLog>, DomainError> {
        let models = ExamCustodyLogEntity::find()
            .filter(exam_custody_log::Column::ExamScheduleId.eq(schedule_id))
            .order_by_desc(exam_custody_log::Column::OccurredAt)
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(custody_from_model).collect())
    }

    async fn save(
        &self,
        ctx: &RequestContext,
        log: &DomainExamCustodyLog,
    ) -> Result<(), DomainError> {
        if log.org_id != ctx.tenant_id {
            return Err(DomainError::Unauthorized("Organization mismatch".into()));
        }
        let active = exam_custody_log::ActiveModel {
            id: Set(log.id),
            org_id: Set(log.org_id),
            exam_session_id: Set(log.exam_session_id),
            exam_schedule_id: Set(log.exam_schedule_id),
            committee_id: Set(log.committee_id),
            event_type: Set(log.event_type.clone()),
            envelope_code: Set(log.envelope_code.clone()),
            seal_number: Set(log.seal_number.clone()),
            paper_count: Set(log.paper_count),
            absent_count: Set(log.absent_count),
            recorded_by: Set(log.recorded_by),
            verified_by: Set(log.verified_by),
            notes: Set(log.notes.clone()),
            occurred_at: Set(log.occurred_at),
            created_at: Set(log.created_at),
            updated_at: Set(log.updated_at),
        };
        active
            .insert(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(())
    }
}
