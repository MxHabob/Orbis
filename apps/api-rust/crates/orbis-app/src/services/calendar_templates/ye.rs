//! Yemen Official School Calendar Builder
//!
//! Reads the official ministerial calendar definition directly from
//! `orbis_domain::entities::country_profile::CountryProfile::yemen()`
//! so all Yemeni country profile data lives in one canonical place.

use chrono::{DateTime, Duration, NaiveDate, NaiveTime, Utc};
use orbis_domain::entities::academic_period::{AcademicPeriod, AcademicPeriodState, PeriodKind};
use orbis_domain::entities::country_profile::{
    CountryCalendarTemplate, CountryProfile, SupplementaryPeriodDef,
};
use uuid::Uuid;

pub const TEMPLATE_CODE: &str = "YE-OFFICIAL-SCHOOL";
pub const TEMPLATE_NAME: &str = "1448 AH / 2026-2027";
pub const TEMPLATE_NAME_AR: &str = "١٤٤٨ هـ / ٢٠٢٦-٢٠٢٧ م";
pub const DECISION_NUMBER: &str = "100";
pub const DECISION_AUTHORITY: &str =
    "Ministry of Education and Scientific Research, Republic of Yemen";
pub const HIJRI_START_YEAR: i32 = 1448;
pub const HIJRI_START_MONTH: u8 = 1;
pub const HIJRI_START_DAY: u8 = 9;

fn profile_template() -> CountryCalendarTemplate {
    CountryProfile::yemen()
        .calendar_template
        .expect("Yemen CountryProfile must define calendar_template")
}

/// Returns the supplementary period definitions from the Yemen `CountryProfile`.
pub fn supplementary_period_defs() -> Vec<SupplementaryPeriodDef> {
    profile_template().supplementary_periods
}

fn at_day_start(date: NaiveDate) -> DateTime<Utc> {
    date.and_time(NaiveTime::MIN).and_utc()
}

fn at_day_end(date: NaiveDate) -> DateTime<Utc> {
    date.and_hms_opt(23, 59, 59)
        .expect("valid end-of-day time")
        .and_utc()
}

fn period_state(
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    now: DateTime<Utc>,
    is_exam: bool,
) -> AcademicPeriodState {
    if end < now {
        AcademicPeriodState::Closed
    } else if start <= now {
        if is_exam {
            AcademicPeriodState::FinalExams
        } else {
            AcademicPeriodState::ActiveTeaching
        }
    } else {
        AcademicPeriodState::Planning
    }
}

/// Build supplementary `AcademicPeriod` records from any `CountryCalendarTemplate`.
pub fn build_supplementary_periods_from_template(
    tpl: &CountryCalendarTemplate,
    org_id: Uuid,
    year_id: Uuid,
    year_start_date: NaiveDate,
    term1_end_date: Option<NaiveDate>,
    term2_end_date: Option<NaiveDate>,
    existing_period_codes: &[String],
    now: DateTime<Utc>,
) -> Vec<AcademicPeriod> {
    let metadata = &tpl.provenance_metadata;
    let mut result = Vec::new();

    for def in &tpl.supplementary_periods {
        if existing_period_codes.iter().any(|c| c == &def.code) {
            continue;
        }

        let start_date = match def.code.as_str() {
            "YE-MIDYEAR-BREAK" => match term1_end_date {
                Some(t1_end) => t1_end + Duration::days(1),
                None => continue,
            },
            "YE-EXAM-SECONDARY" => match term2_end_date {
                Some(t2_end) => t2_end + Duration::days(1),
                None => continue,
            },
            "YE-EXAM-BASIC" => match term2_end_date {
                Some(t2_end) => t2_end + Duration::days(15),
                None => continue,
            },
            _ => year_start_date + Duration::days(def.start_offset_days),
        };

        let end_date = start_date + Duration::days(def.duration_days - 1);
        let start_dt = at_day_start(start_date);
        let end_dt = at_day_end(end_date);
        let is_exam = def.period_kind == PeriodKind::Examination;

        let role = match def.period_kind {
            PeriodKind::Examination => "term_final_exam",
            PeriodKind::Preparatory => "preparatory",
            PeriodKind::Break => "break",
            PeriodKind::Registration => "registration",
            PeriodKind::Teaching => "monthly_assessment",
        };
        result.push(
            AcademicPeriod {
                id: Uuid::new_v4(),
                org_id,
                year_id,
                parent_id: None,
                name: def.name.clone(),
                name_ar: Some(def.name_ar.clone()),
                code: Some(def.code.clone()),
                period_type: def.period_type,
                period_kind: def.period_kind,
                state: period_state(start_dt, end_dt, now, is_exam),
                start_date: start_dt,
                end_date: end_dt,
                hijri_start: None,
                hijri_end: None,
                enrollment_starts_at: None,
                enrollment_ends_at: None,
                is_enrollment_open: false,
                grade_entry_starts_at: None,
                grade_entry_ends_at: None,
                is_grade_entry_open: false,
                exam_starts_at: if is_exam { Some(start_dt) } else { None },
                exam_ends_at: if is_exam { Some(end_dt) } else { None },
                is_locked: false,
                locked_at: None,
                locked_by: None,
                sort_order: Some(def.sort_order),
                metadata: Some(metadata.clone()),
                created_at: now,
                updated_at: now,
            }
            .with_assessment_binding(role, None),
        );
    }

    result
}

/// Build the supplementary `AcademicPeriod` records for the Yemen official calendar.
pub fn build_supplementary_periods(
    org_id: Uuid,
    year_id: Uuid,
    year_start_date: NaiveDate,
    term1_end_date: Option<NaiveDate>,
    term2_end_date: Option<NaiveDate>,
    existing_period_codes: &[String],
    now: DateTime<Utc>,
) -> Vec<AcademicPeriod> {
    let tpl = profile_template();
    build_supplementary_periods_from_template(
        &tpl,
        org_id,
        year_id,
        year_start_date,
        term1_end_date,
        term2_end_date,
        existing_period_codes,
        now,
    )
}

/// Returns the list of available official calendar templates from `CountryProfile`.
pub fn list_templates() -> Vec<CalendarTemplateInfo> {
    let profile = CountryProfile::yemen();
    let Some(tpl) = profile.calendar_template else {
        return Vec::new();
    };
    vec![CalendarTemplateInfo {
        code: tpl.code,
        name: tpl.name,
        name_ar: tpl.name_ar,
        country: profile.country_code,
        country_name: "Republic of Yemen".to_string(),
        country_name_ar: profile.name_ar,
        hijri_year: tpl.hijri_start_year,
        gregorian_years: tpl.gregorian_years,
        decision_number: tpl.decision_number,
        decision_date: tpl.decision_date_gregorian,
        authority: tpl.authority,
        authority_ar: tpl.authority_ar,
    }]
}

/// Summary info about an available official calendar template.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CalendarTemplateInfo {
    pub code: String,
    pub name: String,
    pub name_ar: String,
    pub country: String,
    pub country_name: String,
    pub country_name_ar: String,
    pub hijri_year: i32,
    pub gregorian_years: String,
    pub decision_number: Option<String>,
    pub decision_date: Option<String>,
    pub authority: String,
    pub authority_ar: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_yemen_calendar_from_country_profile() {
        let templates = list_templates();
        assert_eq!(templates.len(), 1);
        assert_eq!(templates[0].code, "YE-OFFICIAL-SCHOOL");
        assert!(templates[0].hijri_year >= 1447);

        let org_id = Uuid::new_v4();
        let year_id = Uuid::new_v4();
        let start = NaiveDate::from_ymd_opt(2026, 6, 27).unwrap();
        let t1_end = NaiveDate::from_ymd_opt(2026, 10, 20).unwrap();
        let t2_end = NaiveDate::from_ymd_opt(2027, 3, 10).unwrap();
        let periods = build_supplementary_periods(
            org_id,
            year_id,
            start,
            Some(t1_end),
            Some(t2_end),
            &[],
            Utc::now(),
        );
        assert_eq!(periods.len(), 5);
        assert!(
            periods
                .iter()
                .any(|p| p.code.as_deref() == Some("YE-MIDYEAR-BREAK"))
        );
        assert!(
            periods
                .iter()
                .any(|p| p.code.as_deref() == Some("YE-EXAM-SECONDARY"))
        );
    }
}
