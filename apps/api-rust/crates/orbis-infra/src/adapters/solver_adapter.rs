use orbis_domain::errors::DomainError;
use orbis_solver::EmbeddedOrbisSolver;
use std::sync::OnceLock;

pub use orbis_domain::entities::solver::*;

static SHARED_EMBEDDED_SOLVER: OnceLock<EmbeddedOrbisSolver> = OnceLock::new();

pub fn shared_embedded_solver() -> &'static EmbeddedOrbisSolver {
    SHARED_EMBEDDED_SOLVER.get_or_init(EmbeddedOrbisSolver::new)
}

pub enum SolverBackend {
    Embedded(&'static EmbeddedOrbisSolver),
}

impl SolverBackend {
    pub async fn submit(&self, problem: &TimetableProblem) -> Result<(), DomainError> {
        match self {
            Self::Embedded(solver) => {
                solver.submit(problem.clone());
                Ok(())
            }
        }
    }

    pub async fn status(&self, job_id: &str) -> Result<SolveJobStatus, DomainError> {
        match self {
            Self::Embedded(solver) => solver
                .status(job_id)
                .ok_or_else(|| DomainError::NotFound(format!("Solve job {job_id} not found"))),
        }
    }

    pub async fn cancel(&self, job_id: &str) -> Result<(), DomainError> {
        match self {
            Self::Embedded(solver) => {
                solver.cancel(job_id);
                Ok(())
            }
        }
    }

    pub async fn submit_exam(&self, problem: &ExamProblem) -> Result<(), DomainError> {
        match self {
            Self::Embedded(solver) => {
                solver.submit_exam(problem.clone());
                Ok(())
            }
        }
    }

    pub async fn status_exam(&self, job_id: &str) -> Result<ExamSolveJobStatus, DomainError> {
        match self {
            Self::Embedded(solver) => solver
                .status_exam(job_id)
                .ok_or_else(|| DomainError::NotFound(format!("Exam solve job {job_id} not found"))),
        }
    }

    pub async fn cancel_exam(&self, job_id: &str) -> Result<(), DomainError> {
        match self {
            Self::Embedded(solver) => {
                solver.cancel_exam(job_id);
                Ok(())
            }
        }
    }

    pub async fn check_health(&self) -> Result<(), DomainError> {
        match self {
            Self::Embedded(solver) => {
                if solver.check_health() {
                    Ok(())
                } else {
                    Err(DomainError::Internal(
                        "Embedded solver health check failed".into(),
                    ))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_timetable_problem_serialization() {
        let problem = TimetableProblem {
            job_id: "test-job-1".to_string(),
            org_id: "org-1".to_string(),
            period_id: "period-1".to_string(),
            mode: SolveMode::Full,
            time_slots: vec![TimeSlotDto {
                id: "slot-1".to_string(),
                slot_number: 1,
                start_time: "08:00".to_string(),
                end_time: "08:45".to_string(),
                is_break: false,
                applicable_days: None,
            }],
            rooms: vec![RoomDto {
                id: "room-101".to_string(),
                name: "Room 101".to_string(),
                capacity: Some(30),
                room_type: "Classroom".to_string(),
            }],
            assignments: vec![LessonAssignmentDto {
                id: "lesson-1".to_string(),
                section_subject_id: "cs-1".to_string(),
                section_id: "class-1".to_string(),
                subject_id: "sub-math".to_string(),
                teacher_id: "teacher-1".to_string(),
                hour_index: 0,
                requires_lab: None,
                is_core: None,
                student_count: None,
                home_room_id: None,
                lecture_group_id: None,
                allowed_days: None,
                consecutive_group_id: None,
                time_slot_id: None,
                day_of_week: None,
                room_id: None,
            }],
            pinned_lessons: vec![],
            unavailable_slots: vec![],
            teacher_constraints: vec![],
            employment_type_rules: vec![],
            solver_preferences: Default::default(),
        };

        let json = serde_json::to_string(&problem).expect("Must serialize to JSON");
        assert!(json.contains("test-job-1"));
        assert!(json.contains("sub-math"));
        assert!(json.contains("\"cycle_id\":\"period-1\""));
        assert!(json.contains("\"section_subject_id\":\"cs-1\""));
        assert!(json.contains("\"section_id\":\"class-1\""));
        assert!(!json.contains("\"period_id\""));
        assert!(!json.contains("\"class_subject_id\""));
    }

    #[test]
    fn test_timetable_problem_accepts_legacy_class_field_names() {
        let problem: TimetableProblem = serde_json::from_value(serde_json::json!({
            "job_id": "test-job-2",
            "org_id": "org-1",
            "period_id": "period-1",
            "mode": "incremental",
            "time_slots": [],
            "rooms": [],
            "assignments": [{
                "id": "lesson-1",
                "class_subject_id": "cs-1",
                "class_id": "class-1",
                "subject_id": "sub-math",
                "teacher_id": "teacher-1",
                "hour_index": 0
            }],
            "pinned_lessons": [],
            "unavailable_slots": []
        }))
        .expect("Desktop IPC field names must deserialize");

        assert_eq!(problem.period_id, "period-1");
        assert_eq!(problem.assignments[0].section_subject_id, "cs-1");
        assert_eq!(problem.assignments[0].section_id, "class-1");
    }

    #[test]
    fn test_exam_solve_job_status_uses_canonical_section_id() {
        let status: ExamSolveJobStatus = serde_json::from_value(serde_json::json!({
            "job_id": "exam-job-1",
            "status": "completed",
            "score": "0hard/0soft",
            "best_solution": {
                "job_id": "exam-job-1",
                "score": "0hard/0soft",
                "assignments": [{
                    "id": "exam-assign-1",
                    "exam_subject_id": "es-1",
                    "subject_id": "sub-math",
                    "section_id": "sec-1",
                    "conflict_group_id": 2,
                    "is_core": true,
                    "pinned": false,
                    "slot_id": "slot-1"
                }]
            }
        }))
        .expect("ExamSolveJobStatus must deserialize section_id");

        let solution = status.best_solution.expect("best_solution present");
        assert_eq!(solution.assignments[0].section_id, "sec-1");
        assert_eq!(solution.assignments[0].is_core, Some(true));
        assert_eq!(solution.assignments[0].slot_id.as_deref(), Some("slot-1"));
    }
}
