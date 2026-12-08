use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Person {
    pub id: Uuid,
    pub org_id: Option<Uuid>,
    pub first_name: String,
    pub middle_name: Option<String>,
    pub last_name: String,
    pub first_name_ar: Option<String>,
    pub middle_name_ar: Option<String>,
    pub last_name_ar: Option<String>,
    pub display_name: Option<String>,
    pub national_id: Option<String>,
    pub passport_number: Option<String>,
    pub gender: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub place_of_birth: Option<String>,
    pub nationality: Option<String>,
    pub blood_type: Option<String>,
    pub marital_status: Option<String>,
    pub medical_notes: Option<String>,
    pub special_needs_notes: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub avatar_url: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Person {
    pub fn full_name(&self) -> String {
        let full = match (&self.middle_name, &self.last_name) {
            (Some(mid), last) if !mid.trim().is_empty() => {
                format!("{} {} {}", self.first_name, mid, last)
            }
            _ => format!("{} {}", self.first_name, self.last_name),
        };
        let trimmed = full.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
        if let Some(ref disp) = self.display_name {
            let disp_trimmed = disp.trim();
            if !disp_trimmed.is_empty() {
                return disp_trimmed.to_string();
            }
        }
        String::new()
    }

    pub fn full_name_ar(&self) -> Option<String> {
        let first = self.first_name_ar.as_deref().unwrap_or("").trim();
        let middle = self.middle_name_ar.as_deref().unwrap_or("").trim();
        let last = self.last_name_ar.as_deref().unwrap_or("").trim();

        if first.is_empty() && last.is_empty() {
            return None;
        }

        if !middle.is_empty() {
            Some(format!("{} {} {}", first, middle, last).trim().to_string())
        } else {
            Some(format!("{} {}", first, last).trim().to_string())
        }
    }
}
