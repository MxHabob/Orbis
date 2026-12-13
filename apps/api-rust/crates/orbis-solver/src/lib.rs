pub mod exam;
pub mod jobs;
pub mod score;
pub mod substitution;
pub mod timetable;

pub use exam::solve_exam;
pub use jobs::EmbeddedOrbisSolver;
pub use score::HardSoftScore;
pub use substitution::{
    SubstitutionAssignmentOutput, SubstitutionLessonInput, SubstitutionTeacherInput,
    solve_substitutions,
};
pub use timetable::solve_timetable;
