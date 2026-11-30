//! Official Calendar Templates
//!
//! Each template encapsulates the data from an officially published ministerial
//! or ministry-level decision that defines the academic calendar for a specific
//! country and academic year.

pub mod ye;

pub use ye::CalendarTemplateInfo;

/// Returns all available official calendar templates.
pub fn list_all_templates() -> Vec<CalendarTemplateInfo> {
    let mut templates = Vec::new();
    templates.extend(ye::list_templates());
    templates
}

/// Look up a template by its code (e.g. `"YE-OFFICIAL-SCHOOL"`).
pub fn find_template(code: &str) -> Option<CalendarTemplateInfo> {
    list_all_templates()
        .into_iter()
        .find(|t| t.code == code || (code == "YE-1447-1448" && t.code == "YE-OFFICIAL-SCHOOL"))
}
