use chrono::Utc;
use orbis_domain::entities::audit::AuditEvent;
use orbis_domain::events::DomainEvent;
use uuid::Uuid;

use crate::context::RequestContext;

/// Projects domain events into the shared audit record shape.
/// The calling repository persists the result in the business transaction.
pub fn to_audit_event(
    ctx: &RequestContext,
    event: &DomainEvent,
    org_unit_id: Option<Uuid>,
) -> Option<AuditEvent> {
    let (action, entity_type, entity_id) = event.audit_fields()?;
    let (changes, metadata) = match event {
        DomainEvent::StudentRegistered { student_number, .. } => (
            None,
            Some(serde_json::json!({ "student_number": student_number })),
        ),
        DomainEvent::StudentEnrolled {
            student_id,
            section_id,
            study_mode,
            ..
        } => (
            None,
            Some(serde_json::json!({
                "student_id": student_id,
                "section_id": section_id,
                "study_mode": study_mode,
            })),
        ),
        DomainEvent::StudentStatusChanged {
            old_status,
            new_status,
            reason,
            ..
        } => (
            Some(serde_json::json!({
                "status": { "old": old_status, "new": new_status }
            })),
            Some(serde_json::json!({ "reason": reason })),
        ),
        DomainEvent::StudentProfileFieldsUpdated {
            person_id, fields, ..
        } => (
            Some(serde_json::json!({ "updated_fields": fields })),
            Some(serde_json::json!({ "person_id": person_id })),
        ),
        DomainEvent::EnrollmentStudyModeChanged {
            student_id,
            old_mode,
            new_mode,
            reason,
            ..
        } => (
            Some(serde_json::json!({
                "study_mode": { "old": old_mode, "new": new_mode }
            })),
            Some(serde_json::json!({ "student_id": student_id, "reason": reason })),
        ),
        DomainEvent::StudentClassTransferred {
            student_id,
            old_section_id,
            new_section_id,
            reason,
            ..
        } => (
            Some(serde_json::json!({
                "section_id": { "old": old_section_id, "new": new_section_id }
            })),
            Some(serde_json::json!({ "student_id": student_id, "reason": reason })),
        ),
        DomainEvent::StudentDeleted { .. } => {
            (None, Some(serde_json::json!({ "soft_delete": true })))
        }
        DomainEvent::GroupMembersAssigned { count, .. } => {
            (None, Some(serde_json::json!({ "assigned_count": count })))
        }
        DomainEvent::AttendanceMarked {
            student_id,
            section_id,
            section_subject_id,
            scheduled_lesson_id,
            status,
            ..
        } => (
            Some(serde_json::json!({ "status": { "new": status } })),
            Some(serde_json::json!({
                "student_id": student_id,
                "section_id": section_id,
                "section_subject_id": section_subject_id,
                "scheduled_lesson_id": scheduled_lesson_id,
            })),
        ),
        DomainEvent::BehaviorLogged {
            student_id,
            record_type,
            points,
            ..
        } => (
            Some(serde_json::json!({ "points": { "new": points } })),
            Some(serde_json::json!({
                "student_id": student_id,
                "record_type": record_type,
            })),
        ),
        DomainEvent::OverrideStepDecided {
            approver_id,
            decision,
            ..
        } => (
            Some(serde_json::json!({ "decision": { "new": decision } })),
            Some(serde_json::json!({ "approver_id": approver_id })),
        ),
        DomainEvent::ExchangeRateConfigured {
            from_currency,
            to_currency,
            rate,
            ..
        } => (
            Some(serde_json::json!({ "rate": { "new": rate } })),
            Some(serde_json::json!({
                "from_currency": from_currency,
                "to_currency": to_currency,
            })),
        ),
        DomainEvent::JournalEntryPosted { amount, .. } => (
            Some(serde_json::json!({ "amount": { "new": amount } })),
            None,
        ),
        DomainEvent::JournalEntrySaved { status, .. } => (
            Some(serde_json::json!({ "status": { "new": status } })),
            None,
        ),
        DomainEvent::StudentFeeGenerated {
            student_id,
            enrollment_id,
            net_amount,
            ..
        } => (
            Some(serde_json::json!({ "net_amount": { "new": net_amount } })),
            Some(serde_json::json!({
                "student_id": student_id,
                "enrollment_id": enrollment_id,
            })),
        ),
        DomainEvent::PaymentReceived { fee_id, amount, .. } => (
            Some(serde_json::json!({ "amount": { "new": amount } })),
            Some(serde_json::json!({ "fee_id": fee_id })),
        ),
        DomainEvent::PaymentReferenceUpdated {
            previous_reference,
            reference,
            reason,
            ..
        } => (
            Some(
                serde_json::json!({ "reference": { "old": previous_reference, "new": reference } }),
            ),
            Some(serde_json::json!({ "reason": reason })),
        ),
        DomainEvent::JournalEntryReversed { reversal_id, .. } => (
            None,
            Some(serde_json::json!({ "reversal_id": reversal_id })),
        ),
        DomainEvent::StudentFeeCancelled { reason, .. } => (
            Some(serde_json::json!({ "status": { "new": "cancelled" } })),
            Some(serde_json::json!({ "reason": reason })),
        ),
        DomainEvent::StudentFeeRefunded { amount, .. } => (
            Some(serde_json::json!({ "refunded_amount": { "new": amount } })),
            None,
        ),
        DomainEvent::StudentFeeInstallmentsScheduled {
            installment_ids, ..
        } => (
            None,
            Some(serde_json::json!({ "installment_ids": installment_ids })),
        ),
        DomainEvent::AcademicPeriodStateChanged { new_state, .. } => (
            Some(serde_json::json!({ "state": { "new": new_state } })),
            None,
        ),
        DomainEvent::LessonsScheduled { count, .. }
        | DomainEvent::TimeSlotsCreated { count, .. }
        | DomainEvent::SecretNumbersGenerated { count, .. } => {
            (None, Some(serde_json::json!({ "count": count })))
        }
        DomainEvent::SeatingNumbersGenerated { count, .. } => {
            (None, Some(serde_json::json!({ "count": count })))
        }
        _ => (None, None),
    };

    Some(AuditEvent {
        id: Uuid::new_v4(),
        org_id: ctx.tenant_id,
        actor_id: ctx.user_id(),
        actor_type: ctx.actor_type_str().to_string(),
        action: action.to_string(),
        entity_type: entity_type.to_string(),
        entity_id,
        org_unit_id,
        request_id: Some(ctx.request_id.clone()),
        source: ctx.source_str().to_string(),
        changes,
        metadata,
        created_at: Utc::now(),
    })
}
