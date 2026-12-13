//! Scheduling routes — Rooms, TimeSlots, ScheduledLessons.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{delete, get, patch, post},
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::extractors::AuthContext;
use super::{ApiError, ApiResponse};
use crate::state::AppState;
use orbis_domain::iam::permission::Permission;

#[derive(Serialize, ToSchema)]
pub struct RoomDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub name: String,
    pub name_ar: Option<String>,
    pub room_type: String,
    pub is_exam_hall: bool,
    pub capacity: i32,
    pub floor: Option<i32>,
    pub org_unit_id: Option<Uuid>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateRoomRequest {
    #[serde(deserialize_with = "super::serde_helpers::deserialize_trimmed")]
    pub name: String,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub name_ar: Option<String>,
    #[serde(deserialize_with = "super::serde_helpers::deserialize_trimmed")]
    pub room_type: String,
    #[serde(default)]
    pub is_exam_hall: Option<bool>,
    pub capacity: i32,
    pub floor: Option<i32>,
    pub org_unit_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateRoomRequest {
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub name: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub name_ar: Option<String>,
    #[serde(
        default,
        deserialize_with = "super::serde_helpers::deserialize_trimmed_opt"
    )]
    pub room_type: Option<String>,
    pub is_exam_hall: Option<bool>,
    pub capacity: Option<i32>,
    pub floor: Option<i32>,
    #[serde(default, deserialize_with = "deserialize_nullable_field")]
    pub org_unit_id: Option<Option<Uuid>>,
}

use super::serde_helpers::deserialize_nullable_field;

#[cfg(test)]
mod room_update_request_tests {
    use super::UpdateRoomRequest;
    use uuid::Uuid;

    #[test]
    fn room_location_patch_distinguishes_omitted_from_null() {
        let omitted: UpdateRoomRequest = serde_json::from_str("{}").unwrap();
        assert_eq!(omitted.org_unit_id, None);

        let cleared: UpdateRoomRequest = serde_json::from_str(r#"{"org_unit_id":null}"#).unwrap();
        assert_eq!(cleared.org_unit_id, Some(None));

        let location_id = Uuid::new_v4();
        let assigned: UpdateRoomRequest =
            serde_json::from_str(&format!(r#"{{"org_unit_id":"{location_id}"}}"#)).unwrap();
        assert_eq!(assigned.org_unit_id, Some(Some(location_id)));
    }
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct TimeSlotDto {
    pub id: Uuid,
    pub period_id: Uuid,
    pub day_of_week: i16,
    pub slot_index: i32,
    pub name: Option<String>,
    pub name_ar: Option<String>,
    pub start_time: chrono::NaiveTime,
    pub end_time: chrono::NaiveTime,
    pub is_break: bool,
    pub break_type: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateTimeSlotRequest {
    pub period_id: Uuid,
    pub day_of_week: i16,
    pub slot_index: i32,
    pub name: Option<String>,
    pub name_ar: Option<String>,
    pub start_time: chrono::NaiveTime,
    pub end_time: chrono::NaiveTime,
    #[serde(default)]
    pub is_break: bool,
    pub break_type: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateTimeSlotItemRequest {
    pub day_of_week: i16,
    pub slot_index: i32,
    pub name: Option<String>,
    pub name_ar: Option<String>,
    pub start_time: chrono::NaiveTime,
    pub end_time: chrono::NaiveTime,
    #[serde(default)]
    pub is_break: bool,
    pub break_type: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct BatchCreateTimeSlotsRequest {
    pub period_id: Uuid,
    pub slots: Vec<CreateTimeSlotItemRequest>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateTimeSlotRequest {
    pub day_of_week: Option<i16>,
    pub slot_index: Option<i32>,
    pub name: Option<String>,
    pub name_ar: Option<String>,
    pub start_time: Option<chrono::NaiveTime>,
    pub end_time: Option<chrono::NaiveTime>,
    pub is_break: Option<bool>,
    pub break_type: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct ScheduledLessonDto {
    pub id: Uuid,
    pub section_subject_id: Uuid,
    pub time_slot_id: Uuid,
    pub room_id: Option<Uuid>,
    pub teacher_id: Option<Uuid>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Deserialize, ToSchema)]
pub struct ScheduleLessonRequest {
    pub section_subject_id: Uuid,
    pub time_slot_id: Uuid,
    pub room_id: Option<Uuid>,
    pub teacher_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
pub struct BulkScheduleLessonsRequest {
    pub lessons: Vec<ScheduleLessonRequest>,
}

#[derive(Deserialize)]
pub struct TimeSlotQuery {
    pub period_id: Option<Uuid>,
}

#[derive(Deserialize)]
pub struct LessonQuery {
    pub section_subject_id: Option<Uuid>,
    pub period_id: Option<Uuid>,
    pub section_id: Option<Uuid>,
    pub teacher_id: Option<Uuid>,
}

// ── Handlers ────────────────────────────────────────────────────

#[utoipa::path(post, path = "/api/v1/rooms", request_body = CreateRoomRequest,
    responses((status = 201, body = RoomDto)), security(("bearer" = [])), tag = "Scheduling")]
async fn create_room(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<CreateRoomRequest>,
) -> Result<Json<ApiResponse<RoomDto>>, ApiError> {
    let r = state
        .scheduling_service
        .create_room(
            &ctx,
            ctx.tenant_id,
            p.name,
            p.name_ar,
            p.capacity,
            p.room_type,
            p.floor,
            p.org_unit_id,
            p.is_exam_hall.unwrap_or(false),
        )
        .await?;
    Ok(ApiResponse::ok(RoomDto {
        id: r.id,
        org_id: r.org_id,
        name: r.name,
        name_ar: r.name_ar,
        room_type: r.room_type,
        is_exam_hall: r.is_exam_hall,
        capacity: r.capacity,
        floor: r.floor,
        org_unit_id: r.org_unit_id,
        created_at: r.created_at,
        updated_at: r.updated_at,
    }))
}

#[utoipa::path(get, path = "/api/v1/rooms", responses((status = 200, body = Vec<RoomDto>)),
    security(("bearer" = [])), tag = "Scheduling")]
async fn list_rooms(
    ctx: AuthContext,
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<RoomDto>>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, Permission::ScheduleRead)
        .await?;
    let rooms = state.scheduling_service.list_rooms(ctx.tenant_id).await?;
    let dtos = rooms
        .into_iter()
        .map(|r| RoomDto {
            id: r.id,
            org_id: r.org_id,
            name: r.name,
            name_ar: r.name_ar,
            room_type: r.room_type,
            is_exam_hall: r.is_exam_hall,
            capacity: r.capacity,
            floor: r.floor,
            org_unit_id: r.org_unit_id,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
        .collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(get, path = "/api/v1/rooms/{id}", params(("id" = Uuid, Path, description = "Room ID")),
    responses((status = 200, body = RoomDto)), security(("bearer" = [])), tag = "Scheduling")]
async fn get_room(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<RoomDto>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, Permission::ScheduleRead)
        .await?;
    let r = state
        .scheduling_service
        .get_room(id)
        .await?
        .filter(|room| room.org_id == ctx.tenant_id)
        .ok_or_else(|| ApiError::not_found("Room not found"))?;
    Ok(ApiResponse::ok(RoomDto {
        id: r.id,
        org_id: r.org_id,
        name: r.name,
        name_ar: r.name_ar,
        room_type: r.room_type,
        is_exam_hall: r.is_exam_hall,
        capacity: r.capacity,
        floor: r.floor,
        org_unit_id: r.org_unit_id,
        created_at: r.created_at,
        updated_at: r.updated_at,
    }))
}

#[utoipa::path(patch, path = "/api/v1/rooms/{id}", params(("id" = Uuid, Path, description = "Room ID")),
    request_body = UpdateRoomRequest, responses((status = 200, body = RoomDto)), security(("bearer" = [])), tag = "Scheduling")]
async fn update_room(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateRoomRequest>,
) -> Result<Json<ApiResponse<RoomDto>>, ApiError> {
    let r = state
        .scheduling_service
        .update_room(
            &ctx,
            id,
            p.name,
            p.name_ar,
            p.capacity,
            p.room_type,
            p.is_exam_hall,
            p.floor,
            p.org_unit_id,
        )
        .await?;
    Ok(ApiResponse::ok(RoomDto {
        id: r.id,
        org_id: r.org_id,
        name: r.name,
        name_ar: r.name_ar,
        room_type: r.room_type,
        is_exam_hall: r.is_exam_hall,
        capacity: r.capacity,
        floor: r.floor,
        org_unit_id: r.org_unit_id,
        created_at: r.created_at,
        updated_at: r.updated_at,
    }))
}

#[utoipa::path(delete, path = "/api/v1/rooms/{id}", params(("id" = Uuid, Path, description = "Room ID")),
    responses((status = 200, body = String)), security(("bearer" = [])), tag = "Scheduling")]
async fn delete_room(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<String>>, ApiError> {
    state.scheduling_service.delete_room(&ctx, id).await?;
    Ok(ApiResponse::ok("Room deleted successfully".to_string()))
}

#[utoipa::path(post, path = "/api/v1/time-slots", request_body = CreateTimeSlotRequest,
    responses((status = 201, body = TimeSlotDto)), security(("bearer" = [])), tag = "Scheduling")]
async fn create_time_slot(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<CreateTimeSlotRequest>,
) -> Result<Json<ApiResponse<TimeSlotDto>>, ApiError> {
    let t = state
        .scheduling_service
        .create_time_slot(
            &ctx,
            p.period_id,
            p.day_of_week,
            p.slot_index,
            p.name,
            p.name_ar,
            p.start_time,
            p.end_time,
            p.is_break,
            p.break_type,
        )
        .await?;
    Ok(ApiResponse::ok(TimeSlotDto {
        id: t.id,
        period_id: t.period_id,
        day_of_week: t.day_of_week,
        slot_index: t.slot_index,
        name: t.name,
        name_ar: t.name_ar,
        start_time: t.start_time,
        end_time: t.end_time,
        is_break: t.is_break,
        break_type: t.break_type,
        created_at: t.created_at,
        updated_at: t.updated_at,
    }))
}

#[utoipa::path(post, path = "/api/v1/time-slots/batch", request_body = BatchCreateTimeSlotsRequest,
    responses((status = 201, body = Vec<TimeSlotDto>)), security(("bearer" = [])), tag = "Scheduling")]
async fn batch_create_time_slots(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<BatchCreateTimeSlotsRequest>,
) -> Result<Json<ApiResponse<Vec<TimeSlotDto>>>, ApiError> {
    let items = p
        .slots
        .into_iter()
        .map(|s| {
            (
                s.day_of_week,
                s.slot_index,
                s.name,
                s.name_ar,
                s.start_time,
                s.end_time,
                s.is_break,
                s.break_type,
            )
        })
        .collect();
    let slots = state
        .scheduling_service
        .batch_create_time_slots(&ctx, p.period_id, items)
        .await?;
    let dtos = slots
        .into_iter()
        .map(|t| TimeSlotDto {
            id: t.id,
            period_id: t.period_id,
            day_of_week: t.day_of_week,
            slot_index: t.slot_index,
            name: t.name,
            name_ar: t.name_ar,
            start_time: t.start_time,
            end_time: t.end_time,
            is_break: t.is_break,
            break_type: t.break_type,
            created_at: t.created_at,
            updated_at: t.updated_at,
        })
        .collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(get, path = "/api/v1/time-slots", responses((status = 200, body = Vec<TimeSlotDto>)),
    security(("bearer" = [])), tag = "Scheduling")]
async fn list_time_slots(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<TimeSlotQuery>,
) -> Result<Json<ApiResponse<Vec<TimeSlotDto>>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, Permission::ScheduleRead)
        .await?;
    let slots = match q.period_id {
        Some(pid) => {
            let period = state
                .period_repo
                .find_by_id(pid)
                .await?
                .filter(|period| period.org_id == ctx.tenant_id)
                .ok_or_else(|| ApiError::not_found("Academic period not found"))?;
            state.scheduling_service.list_time_slots(period.id).await?
        }
        None => vec![],
    };
    let dtos = slots
        .into_iter()
        .map(|t| TimeSlotDto {
            id: t.id,
            period_id: t.period_id,
            day_of_week: t.day_of_week,
            slot_index: t.slot_index,
            name: t.name,
            name_ar: t.name_ar,
            start_time: t.start_time,
            end_time: t.end_time,
            is_break: t.is_break,
            break_type: t.break_type,
            created_at: t.created_at,
            updated_at: t.updated_at,
        })
        .collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(get, path = "/api/v1/time-slots/{id}", params(("id" = Uuid, Path, description = "TimeSlot ID")),
    responses((status = 200, body = TimeSlotDto)), security(("bearer" = [])), tag = "Scheduling")]
async fn get_time_slot(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<TimeSlotDto>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, Permission::ScheduleRead)
        .await?;
    let t = state
        .scheduling_service
        .get_time_slot(id)
        .await?
        .ok_or_else(|| ApiError::not_found("Time slot not found"))?;
    state
        .period_repo
        .find_by_id(t.period_id)
        .await?
        .filter(|period| period.org_id == ctx.tenant_id)
        .ok_or_else(|| ApiError::not_found("Time slot not found"))?;
    Ok(ApiResponse::ok(TimeSlotDto {
        id: t.id,
        period_id: t.period_id,
        day_of_week: t.day_of_week,
        slot_index: t.slot_index,
        name: t.name,
        name_ar: t.name_ar,
        start_time: t.start_time,
        end_time: t.end_time,
        is_break: t.is_break,
        break_type: t.break_type,
        created_at: t.created_at,
        updated_at: t.updated_at,
    }))
}

#[utoipa::path(patch, path = "/api/v1/time-slots/{id}", params(("id" = Uuid, Path, description = "TimeSlot ID")),
    request_body = UpdateTimeSlotRequest, responses((status = 200, body = TimeSlotDto)), security(("bearer" = [])), tag = "Scheduling")]
async fn update_time_slot(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<UpdateTimeSlotRequest>,
) -> Result<Json<ApiResponse<TimeSlotDto>>, ApiError> {
    let t = state
        .scheduling_service
        .update_time_slot(
            &ctx,
            id,
            p.day_of_week,
            p.slot_index,
            p.name.map(Some),
            p.name_ar.map(Some),
            p.start_time,
            p.end_time,
            p.is_break,
            p.break_type.map(Some),
        )
        .await?;
    Ok(ApiResponse::ok(TimeSlotDto {
        id: t.id,
        period_id: t.period_id,
        day_of_week: t.day_of_week,
        slot_index: t.slot_index,
        name: t.name,
        name_ar: t.name_ar,
        start_time: t.start_time,
        end_time: t.end_time,
        is_break: t.is_break,
        break_type: t.break_type,
        created_at: t.created_at,
        updated_at: t.updated_at,
    }))
}

#[utoipa::path(delete, path = "/api/v1/time-slots/{id}", params(("id" = Uuid, Path, description = "TimeSlot ID")),
    responses((status = 200, body = String)), security(("bearer" = [])), tag = "Scheduling")]
async fn delete_time_slot(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<String>>, ApiError> {
    state.scheduling_service.delete_time_slot(&ctx, id).await?;
    Ok(ApiResponse::ok(
        "Time slot deleted successfully".to_string(),
    ))
}

#[utoipa::path(post, path = "/api/v1/scheduled-lessons", request_body = ScheduleLessonRequest,
    responses((status = 201, body = ScheduledLessonDto)), security(("bearer" = [])), tag = "Scheduling")]
async fn schedule_lesson(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<ScheduleLessonRequest>,
) -> Result<Json<ApiResponse<ScheduledLessonDto>>, ApiError> {
    let l = state
        .scheduling_service
        .schedule_lesson(
            &ctx,
            p.section_subject_id,
            p.time_slot_id,
            p.room_id,
            p.teacher_id,
        )
        .await?;
    Ok(ApiResponse::ok(ScheduledLessonDto {
        id: l.id,
        section_subject_id: l.section_subject_id,
        time_slot_id: l.time_slot_id,
        room_id: l.room_id,
        teacher_id: l.teacher_id,
        created_at: l.created_at,
        updated_at: l.updated_at,
    }))
}

#[utoipa::path(patch, path = "/api/v1/scheduled-lessons/{id}",
    params(("id" = Uuid, Path, description = "Scheduled Lesson ID")),
    request_body = ScheduleLessonRequest,
    responses((status = 200, body = ScheduledLessonDto)), security(("bearer" = [])), tag = "Scheduling")]
async fn update_lesson(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(p): Json<ScheduleLessonRequest>,
) -> Result<Json<ApiResponse<ScheduledLessonDto>>, ApiError> {
    let lesson = state
        .scheduling_service
        .update_scheduled_lesson(
            &ctx,
            id,
            p.section_subject_id,
            p.time_slot_id,
            p.room_id,
            p.teacher_id,
        )
        .await?;
    Ok(ApiResponse::ok(ScheduledLessonDto {
        id: lesson.id,
        section_subject_id: lesson.section_subject_id,
        time_slot_id: lesson.time_slot_id,
        room_id: lesson.room_id,
        teacher_id: lesson.teacher_id,
        created_at: lesson.created_at,
        updated_at: lesson.updated_at,
    }))
}

#[utoipa::path(post, path = "/api/v1/scheduled-lessons/bulk", request_body = BulkScheduleLessonsRequest,
    responses((status = 201, body = Vec<ScheduledLessonDto>)), security(("bearer" = [])), tag = "Scheduling")]
async fn bulk_schedule_lessons(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(p): Json<BulkScheduleLessonsRequest>,
) -> Result<Json<ApiResponse<Vec<ScheduledLessonDto>>>, ApiError> {
    let items = p
        .lessons
        .into_iter()
        .map(|l| {
            (
                l.section_subject_id,
                l.time_slot_id,
                l.room_id,
                l.teacher_id,
            )
        })
        .collect();
    let lessons = state
        .scheduling_service
        .bulk_schedule_lessons(&ctx, items)
        .await?;
    let dtos = lessons
        .into_iter()
        .map(|l| ScheduledLessonDto {
            id: l.id,
            section_subject_id: l.section_subject_id,
            time_slot_id: l.time_slot_id,
            room_id: l.room_id,
            teacher_id: l.teacher_id,
            created_at: l.created_at,
            updated_at: l.updated_at,
        })
        .collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(get, path = "/api/v1/scheduled-lessons", responses((status = 200, body = Vec<ScheduledLessonDto>)),
    security(("bearer" = [])), tag = "Scheduling")]
async fn list_lessons(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<LessonQuery>,
) -> Result<Json<ApiResponse<Vec<ScheduledLessonDto>>>, ApiError> {
    state
        .permission_checker
        .check(&ctx, Permission::ScheduleRead)
        .await?;
    let filter_count = [
        q.section_subject_id.is_some(),
        q.period_id.is_some(),
        q.section_id.is_some(),
        q.teacher_id.is_some(),
    ]
    .into_iter()
    .filter(|present| *present)
    .count();
    if filter_count != 1 {
        return Err(ApiError::bad_request(
            "Exactly one organization-scoped schedule filter is required",
        ));
    }
    let lessons = if let Some(csid) = q.section_subject_id {
        state
            .section_subject_repo
            .find_by_id(csid)
            .await?
            .filter(|item| item.org_id == ctx.tenant_id)
            .ok_or_else(|| ApiError::not_found("Section subject not found"))?;
        state
            .scheduling_service
            .list_lessons_by_section_subject(csid)
            .await?
    } else if let Some(cid) = q.section_id {
        state
            .section_repo
            .find_by_id(cid)
            .await?
            .filter(|section| section.org_id == ctx.tenant_id)
            .ok_or_else(|| ApiError::not_found("Section not found"))?;
        state.scheduling_service.list_lessons_by_class(cid).await?
    } else if let Some(tid) = q.teacher_id {
        state
            .employee_repo
            .find_by_id(tid)
            .await?
            .filter(|employee| employee.org_id == ctx.tenant_id)
            .ok_or_else(|| ApiError::not_found("Employee not found"))?;
        state
            .scheduling_service
            .list_lessons_by_teacher(tid)
            .await?
    } else if let Some(pid) = q.period_id {
        let period = state
            .period_repo
            .find_by_id(pid)
            .await?
            .filter(|period| period.org_id == ctx.tenant_id)
            .ok_or_else(|| ApiError::not_found("Academic period not found"))?;
        state
            .scheduling_service
            .list_lessons_by_period(period.id)
            .await?
    } else {
        vec![]
    };
    let dtos = lessons
        .into_iter()
        .map(|l| ScheduledLessonDto {
            id: l.id,
            section_subject_id: l.section_subject_id,
            time_slot_id: l.time_slot_id,
            room_id: l.room_id,
            teacher_id: l.teacher_id,
            created_at: l.created_at,
            updated_at: l.updated_at,
        })
        .collect();
    Ok(ApiResponse::ok(dtos))
}

#[utoipa::path(delete, path = "/api/v1/scheduled-lessons/{id}", params(("id" = Uuid, Path, description = "Scheduled Lesson ID")),
    responses((status = 200, body = String)), security(("bearer" = [])), tag = "Scheduling")]
async fn delete_lesson(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<String>>, ApiError> {
    state
        .scheduling_service
        .delete_scheduled_lesson(&ctx, id)
        .await?;
    Ok(ApiResponse::ok(
        "Scheduled lesson deleted successfully".to_string(),
    ))
}

// ── Lesson Substitutions (reuses HR Employee status) ─────────────────────────

#[derive(Serialize, ToSchema)]
pub struct LessonSubstitutionDto {
    pub id: Uuid,
    pub org_id: Uuid,
    pub period_id: Uuid,
    pub scheduled_lesson_id: Uuid,
    pub substitute_date: chrono::NaiveDate,
    pub original_teacher_id: Uuid,
    pub substitute_teacher_id: Uuid,
    pub notes: Option<String>,
    pub status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

impl From<orbis_domain::entities::lesson_substitution::LessonSubstitution>
    for LessonSubstitutionDto
{
    fn from(s: orbis_domain::entities::lesson_substitution::LessonSubstitution) -> Self {
        Self {
            id: s.id,
            org_id: s.org_id,
            period_id: s.period_id,
            scheduled_lesson_id: s.scheduled_lesson_id,
            substitute_date: s.substitute_date,
            original_teacher_id: s.original_teacher_id,
            substitute_teacher_id: s.substitute_teacher_id,
            notes: s.notes,
            status: s.status,
            created_at: s.created_at,
            updated_at: s.updated_at,
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct SubstituteCandidateDto {
    pub teacher_id: Uuid,
    pub full_name: String,
    pub full_name_ar: Option<String>,
    pub is_designated_substitute: bool,
    pub is_assistant: bool,
    pub weekly_load: usize,
    pub has_conflict: bool,
}

#[derive(Deserialize)]
pub struct ListSubstitutionsQuery {
    pub period_id: Uuid,
    pub substitute_date: Option<chrono::NaiveDate>,
}

#[derive(Deserialize)]
pub struct SubstituteCandidatesQuery {
    pub period_id: Uuid,
    pub scheduled_lesson_id: Uuid,
    pub substitute_date: chrono::NaiveDate,
}

#[derive(Deserialize, ToSchema)]
pub struct AssignSubstitutionRequest {
    pub period_id: Uuid,
    pub scheduled_lesson_id: Uuid,
    pub substitute_date: chrono::NaiveDate,
    pub substitute_teacher_id: Uuid,
    pub notes: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct AutoAssignSubstitutionsRequest {
    pub period_id: Uuid,
    pub substitute_date: chrono::NaiveDate,
}

async fn list_lesson_substitutions(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<ListSubstitutionsQuery>,
) -> Result<Json<ApiResponse<Vec<LessonSubstitutionDto>>>, ApiError> {
    let subs = state
        .scheduling_service
        .list_lesson_substitutions(&ctx, q.period_id, q.substitute_date)
        .await?;
    Ok(ApiResponse::ok(
        subs.into_iter().map(LessonSubstitutionDto::from).collect(),
    ))
}

async fn assign_lesson_substitution(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<AssignSubstitutionRequest>,
) -> Result<Json<ApiResponse<LessonSubstitutionDto>>, ApiError> {
    let sub = state
        .scheduling_service
        .assign_lesson_substitution(
            &ctx,
            req.period_id,
            req.scheduled_lesson_id,
            req.substitute_date,
            req.substitute_teacher_id,
            req.notes,
        )
        .await?;
    Ok(ApiResponse::ok(LessonSubstitutionDto::from(sub)))
}

async fn delete_lesson_substitution(
    ctx: AuthContext,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<String>>, ApiError> {
    state
        .scheduling_service
        .delete_lesson_substitution(&ctx, id)
        .await?;
    Ok(ApiResponse::ok(
        "Lesson substitution deleted successfully".to_string(),
    ))
}

async fn auto_assign_lesson_substitutions(
    ctx: AuthContext,
    State(state): State<AppState>,
    Json(req): Json<AutoAssignSubstitutionsRequest>,
) -> Result<Json<ApiResponse<Vec<LessonSubstitutionDto>>>, ApiError> {
    let subs = state
        .scheduling_service
        .auto_assign_substitutions(&ctx, req.period_id, req.substitute_date)
        .await?;
    Ok(ApiResponse::ok(
        subs.into_iter().map(LessonSubstitutionDto::from).collect(),
    ))
}

async fn list_substitute_candidates(
    ctx: AuthContext,
    State(state): State<AppState>,
    Query(q): Query<SubstituteCandidatesQuery>,
) -> Result<Json<ApiResponse<Vec<SubstituteCandidateDto>>>, ApiError> {
    let candidates = state
        .scheduling_service
        .find_available_substitutes(&ctx, q.period_id, q.scheduled_lesson_id, q.substitute_date)
        .await?;
    Ok(ApiResponse::ok(
        candidates
            .into_iter()
            .map(|c| SubstituteCandidateDto {
                teacher_id: c.teacher_id,
                full_name: c.full_name,
                full_name_ar: c.full_name_ar,
                is_designated_substitute: c.is_designated_substitute,
                is_assistant: c.is_assistant,
                weekly_load: c.weekly_load,
                has_conflict: c.has_conflict,
            })
            .collect(),
    ))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/rooms", post(create_room).get(list_rooms))
        .route(
            "/api/v1/rooms/:id",
            get(get_room).patch(update_room).delete(delete_room),
        )
        .route(
            "/api/v1/time-slots",
            post(create_time_slot).get(list_time_slots),
        )
        .route("/api/v1/time-slots/batch", post(batch_create_time_slots))
        .route(
            "/api/v1/time-slots/:id",
            get(get_time_slot)
                .patch(update_time_slot)
                .delete(delete_time_slot),
        )
        .route(
            "/api/v1/scheduled-lessons",
            post(schedule_lesson).get(list_lessons),
        )
        .route(
            "/api/v1/scheduled-lessons/bulk",
            post(bulk_schedule_lessons),
        )
        .route(
            "/api/v1/scheduled-lessons/:id",
            patch(update_lesson).delete(delete_lesson),
        )
        .route(
            "/api/v1/lesson-substitutions",
            post(assign_lesson_substitution).get(list_lesson_substitutions),
        )
        .route(
            "/api/v1/lesson-substitutions/:id",
            delete(delete_lesson_substitution),
        )
        .route(
            "/api/v1/lesson-substitutions/candidates",
            get(list_substitute_candidates),
        )
        .route(
            "/api/v1/lesson-substitutions/auto-assign",
            post(auto_assign_lesson_substitutions),
        )
}
