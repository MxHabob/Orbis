//! Official Calendar Templates
//!
//! Generic builder that derives official academic calendar templates and
//! supplementary periods directly from `CountryProfile` definitions in `orbis-domain`.

use chrono::{DateTime, Duration, NaiveDate, NaiveTime, Utc};
use orbis_domain::entities::academic_period::{AcademicPeriod, AcademicPeriodState, PeriodKind};
use orbis_domain::entities::country_profile::{CountryCalendarTemplate, CountryProfile};
use uuid::Uuid;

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
    #[serde(skip)]
    pub template: Option<CountryCalendarTemplate>,
}

fn supported_profiles() -> Vec<CountryProfile> {
    ["YE", "SA", "EG"]
        .into_iter()
        .map(|code| CountryProfile::resolve(Some(code)))
        .collect()
}

/// Returns all available official calendar templates across all country profiles.
pub fn list_all_templates() -> Vec<CalendarTemplateInfo> {
    supported_profiles()
        .into_iter()
        .filter_map(|profile| {
            let tpl = profile.calendar_template?;
            Some(CalendarTemplateInfo {
                code: tpl.code.clone(),
                name: tpl.name.clone(),
                name_ar: tpl.name_ar.clone(),
                country: profile.country_code,
                country_name: profile.name,
                country_name_ar: profile.name_ar,
                hijri_year: tpl.hijri_start_year,
                gregorian_years: tpl.gregorian_years.clone(),
                decision_number: tpl.decision_number.clone(),
                decision_date: tpl.decision_date_gregorian.clone(),
                authority: tpl.authority.clone(),
                authority_ar: tpl.authority_ar.clone(),
                template: Some(tpl),
            })
        })
        .collect()
}

/// Look up a template by its code (e.g. `"YE-OFFICIAL-SCHOOL"`).
pub fn find_template(code: &str) -> Option<CalendarTemplateInfo> {
    list_all_templates()
        .into_iter()
        .find(|t| t.code == code || (code == "YE-1447-1448" && t.code == "YE-OFFICIAL-SCHOOL"))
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
    annual_parent_id: Option<Uuid>,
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
                parent_id: annual_parent_id,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_and_builds_calendar_from_country_profile() {
        let templates = list_all_templates();
        assert!(!templates.is_empty());
        let ye = find_template("YE-OFFICIAL-SCHOOL").expect("YE-OFFICIAL-SCHOOL template");
        let tpl = ye.template.expect("CountryCalendarTemplate");
        assert!(ye.hijri_year >= 1447);

        let org_id = Uuid::new_v4();
        let year_id = Uuid::new_v4();
        let start = NaiveDate::from_ymd_opt(2026, 6, 27).unwrap();
        let t1_end = NaiveDate::from_ymd_opt(2026, 10, 20).unwrap();
        let t2_end = NaiveDate::from_ymd_opt(2027, 3, 10).unwrap();
        let periods = build_supplementary_periods_from_template(
            &tpl,
            org_id,
            year_id,
            None,
            start,
            Some(t1_end),
            Some(t2_end),
            &[],
            Utc::now(),
        );
        assert_eq!(periods.len(), 5);
    }
}
