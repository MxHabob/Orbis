use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use orbis_domain::entities::solver::{
    ExamProblem, ExamSolveJobStatus, JobStatus, SolveJobStatus, TimetableProblem,
};

use crate::exam::solve_exam;
use crate::timetable::solve_timetable;

const DEFAULT_SOLVE_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_RETAINED_JOBS: usize = 128;

struct TimetableJobEntry {
    status: SolveJobStatus,
    cancelled: Arc<AtomicBool>,
}

struct ExamJobEntry {
    status: ExamSolveJobStatus,
    cancelled: Arc<AtomicBool>,
}

/// Embedded pure-Rust constraint solver managing async timetable & exam jobs in-process.
#[derive(Clone, Default)]
pub struct EmbeddedOrbisSolver {
    timetable_jobs: Arc<RwLock<HashMap<String, TimetableJobEntry>>>,
    exam_jobs: Arc<RwLock<HashMap<String, ExamJobEntry>>>,
}

impl EmbeddedOrbisSolver {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn check_health(&self) -> bool {
        true
    }

    pub fn submit(&self, problem: TimetableProblem) {
        let job_id = problem.job_id.clone();
        let cancelled = Arc::new(AtomicBool::new(false));

        {
            let mut map = self.timetable_jobs.write().expect("timetable_jobs lock");
            if map.len() >= MAX_RETAINED_JOBS {
                map.retain(|_, v| {
                    matches!(v.status.status, JobStatus::Pending | JobStatus::Running)
                });
            }
            map.insert(
                job_id.clone(),
                TimetableJobEntry {
                    status: SolveJobStatus {
                        job_id: job_id.clone(),
                        status: JobStatus::Running,
                        score: None,
                        best_solution: None,
                        error: None,
                    },
                    cancelled: Arc::clone(&cancelled),
                },
            );
        }

        let jobs = Arc::clone(&self.timetable_jobs);
        tokio::task::spawn_blocking(move || {
            let solution = solve_timetable(&problem, &cancelled, DEFAULT_SOLVE_TIMEOUT);
            let was_cancelled = cancelled.load(Ordering::Relaxed);
            let mut map = jobs.write().expect("timetable_jobs lock");
            if let Some(entry) = map.get_mut(&job_id) {
                if was_cancelled {
                    entry.status.status = JobStatus::Cancelled;
                } else {
                    entry.status.score = solution.score.clone();
                    entry.status.best_solution = Some(solution);
                    entry.status.status = JobStatus::Completed;
                }
            }
        });
    }

    pub fn status(&self, job_id: &str) -> Option<SolveJobStatus> {
        let map = self.timetable_jobs.read().expect("timetable_jobs lock");
        map.get(job_id).map(|e| e.status.clone())
    }

    pub fn cancel(&self, job_id: &str) -> bool {
        let mut map = self.timetable_jobs.write().expect("timetable_jobs lock");
        if let Some(entry) = map.get_mut(job_id) {
            entry.cancelled.store(true, Ordering::Relaxed);
            if matches!(entry.status.status, JobStatus::Pending | JobStatus::Running) {
                entry.status.status = JobStatus::Cancelled;
            }
            true
        } else {
            false
        }
    }

    pub fn submit_exam(&self, problem: ExamProblem) {
        let job_id = problem.job_id.clone();
        let cancelled = Arc::new(AtomicBool::new(false));

        {
            let mut map = self.exam_jobs.write().expect("exam_jobs lock");
            if map.len() >= MAX_RETAINED_JOBS {
                map.retain(|_, v| {
                    matches!(v.status.status, JobStatus::Pending | JobStatus::Running)
                });
            }
            map.insert(
                job_id.clone(),
                ExamJobEntry {
                    status: ExamSolveJobStatus {
                        job_id: job_id.clone(),
                        status: JobStatus::Running,
                        score: None,
                        best_solution: None,
                        error: None,
                    },
                    cancelled: Arc::clone(&cancelled),
                },
            );
        }

        let jobs = Arc::clone(&self.exam_jobs);
        tokio::task::spawn_blocking(move || {
            let solution = solve_exam(&problem, &cancelled, DEFAULT_SOLVE_TIMEOUT);
            let was_cancelled = cancelled.load(Ordering::Relaxed);
            let mut map = jobs.write().expect("exam_jobs lock");
            if let Some(entry) = map.get_mut(&job_id) {
                if was_cancelled {
                    entry.status.status = JobStatus::Cancelled;
                } else {
                    entry.status.score = solution.score.clone();
                    entry.status.best_solution = Some(solution);
                    entry.status.status = JobStatus::Completed;
                }
            }
        });
    }

    pub fn status_exam(&self, job_id: &str) -> Option<ExamSolveJobStatus> {
        let map = self.exam_jobs.read().expect("exam_jobs lock");
        map.get(job_id).map(|e| e.status.clone())
    }

    pub fn cancel_exam(&self, job_id: &str) -> bool {
        let mut map = self.exam_jobs.write().expect("exam_jobs lock");
        if let Some(entry) = map.get_mut(job_id) {
            entry.cancelled.store(true, Ordering::Relaxed);
            if matches!(entry.status.status, JobStatus::Pending | JobStatus::Running) {
                entry.status.status = JobStatus::Cancelled;
            }
            true
        } else {
            false
        }
    }
}
