//! Native Desktop Solver IPC Commands (Built-in Orbis Solver).

use crate::state::BackendState;
use orbis_app::ports::gateways::SchedulingSolverPort;
use orbis_domain::entities::solver::{
    ExamProblem, ExamSolveJobStatus, SolveJobStatus, TimetableProblem,
};
use serde::Serialize;
use tauri::State;
use uuid::Uuid;

#[derive(Serialize)]
pub struct ApiResponse<T: Serialize> {
    pub data: T,
}

fn ok<T: Serialize>(data: T) -> ApiResponse<T> {
    ApiResponse { data }
}

#[tauri::command]
pub async fn solver_submit_timetable(
    problem: TimetableProblem,
    backend: State<'_, BackendState>,
) -> Result<ApiResponse<()>, String> {
    let state = backend.get()?;
    let ctx = orbis_app::context::RequestContext {
        tenant_id: Uuid::parse_str(&problem.org_id).unwrap_or_else(|_| Uuid::nil()),
        actor: orbis_domain::iam::actor::Actor::System,
        request_id: Uuid::new_v4().to_string(),
        source: orbis_app::context::ActionSource::TauriIpc,
        org_unit_path: None,
    };

    state
        .server_state
        .integration_resolver
        .submit_timetable(&ctx, &problem)
        .await
        .map_err(|error| error.to_string())?;

    Ok(ok(()))
}

#[tauri::command]
pub async fn solver_get_timetable_status(
    job_id: String,
    backend: State<'_, BackendState>,
) -> Result<ApiResponse<SolveJobStatus>, String> {
    let state = backend.get()?;
    let ctx = orbis_app::context::RequestContext {
        tenant_id: Uuid::nil(),
        actor: orbis_domain::iam::actor::Actor::System,
        request_id: Uuid::new_v4().to_string(),
        source: orbis_app::context::ActionSource::TauriIpc,
        org_unit_path: None,
    };

    let status = state
        .server_state
        .integration_resolver
        .get_timetable_status(&ctx, &job_id)
        .await
        .map_err(|e| e.to_string())?;

    Ok(ok(status))
}

#[tauri::command]
pub async fn solver_submit_exam(
    problem: ExamProblem,
    backend: State<'_, BackendState>,
) -> Result<ApiResponse<()>, String> {
    let state = backend.get()?;
    let ctx = orbis_app::context::RequestContext {
        tenant_id: Uuid::parse_str(&problem.org_id).unwrap_or_else(|_| Uuid::nil()),
        actor: orbis_domain::iam::actor::Actor::System,
        request_id: Uuid::new_v4().to_string(),
        source: orbis_app::context::ActionSource::TauriIpc,
        org_unit_path: None,
    };

    state
        .server_state
        .integration_resolver
        .submit_exam(&ctx, &problem)
        .await
        .map_err(|error| error.to_string())?;

    Ok(ok(()))
}

#[tauri::command]
pub async fn solver_get_exam_status(
    job_id: String,
    backend: State<'_, BackendState>,
) -> Result<ApiResponse<ExamSolveJobStatus>, String> {
    let state = backend.get()?;
    let ctx = orbis_app::context::RequestContext {
        tenant_id: Uuid::nil(),
        actor: orbis_domain::iam::actor::Actor::System,
        request_id: Uuid::new_v4().to_string(),
        source: orbis_app::context::ActionSource::TauriIpc,
        org_unit_path: None,
    };

    let status = state
        .server_state
        .integration_resolver
        .get_exam_status(&ctx, &job_id)
        .await
        .map_err(|e| e.to_string())?;

    Ok(ok(status))
}
