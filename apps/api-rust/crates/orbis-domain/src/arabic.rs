use crate::entities::settings::{StudentSortDirection, StudentSortField, StudentSortSettings};
use crate::entities::student::StudentDetail;
use uuid::Uuid;

/// Normalizes Arabic (and bilingual) text for fast, hamza/diacritic-insensitive search and sorting.
///
/// Transformations:
/// - Strips Arabic diacritics (harakat U+064B..=U+065F, superscript alef U+0670) and tatweel (U+0640)
/// - Normalizes Alef variants (`أ`, `إ`, `آ`, `ٱ`) -> `ا`
/// - Normalizes Hamza seats (`ؤ` -> `و`, `ئ` -> `ي`)
/// - Normalizes `ى` -> `ي` and `ة` -> `ه`
/// - Normalizes Arabic-Indic (`٠..٩`) and Eastern Arabic (`۰..۹`) digits -> ASCII `0..9`
/// - Lowercases all characters and collapses whitespace
pub fn normalize_arabic(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = true;

    for ch in input.chars() {
        match ch {
            // Diacritics / harakat & tatweel
            '\u{064B}'..='\u{065F}' | '\u{0670}' | '\u{0640}' => continue,
            // Alef variants
            'أ' | 'إ' | 'آ' | 'ٱ' => {
                out.push('ا');
                prev_space = false;
            }
            // Hamza seats
            'ؤ' => {
                out.push('و');
                prev_space = false;
            }
            'ئ' | 'ى' => {
                out.push('ي');
                prev_space = false;
            }
            'ة' => {
                out.push('ه');
                prev_space = false;
            }
            // Arabic-Indic & Persian digits
            '٠'..='٩' => {
                let d = ((ch as u32) - ('٠' as u32)) as u8 + b'0';
                out.push(d as char);
                prev_space = false;
            }
            '۰'..='۹' => {
                let d = ((ch as u32) - ('۰' as u32)) as u8 + b'0';
                out.push(d as char);
                prev_space = false;
            }
            c if c.is_whitespace() => {
                if !prev_space {
                    out.push(' ');
                    prev_space = true;
                }
            }
            c => {
                for lc in c.to_lowercase() {
                    out.push(lc);
                }
                prev_space = false;
            }
        }
    }

    if out.ends_with(' ') {
        out.pop();
    }
    out
}

/// Builds the persisted `normalized_name` column value for a person record.
/// Localized Arabic name parts come first so `ORDER BY normalized_name` sorts
/// Arabic names alphabetically (with `فؤاد` == `فواد` and `أحمد` == `احمد`),
/// followed by English and display name parts for bilingual search coverage.
#[allow(clippy::too_many_arguments)]
pub fn build_person_normalized_name(
    first_name: &str,
    middle_name: Option<&str>,
    last_name: &str,
    first_name_ar: Option<&str>,
    middle_name_ar: Option<&str>,
    last_name_ar: Option<&str>,
    display_name: Option<&str>,
) -> String {
    let mut parts: Vec<String> = Vec::with_capacity(7);
    let push_if_nonempty = |buf: &mut Vec<String>, val: Option<&str>| {
        if let Some(v) = val {
            let norm = normalize_arabic(v);
            if !norm.is_empty() {
                buf.push(norm);
            }
        }
    };

    push_if_nonempty(&mut parts, first_name_ar);
    push_if_nonempty(&mut parts, middle_name_ar);
    push_if_nonempty(&mut parts, last_name_ar);
    push_if_nonempty(&mut parts, Some(first_name));
    push_if_nonempty(&mut parts, middle_name);
    push_if_nonempty(&mut parts, Some(last_name));
    push_if_nonempty(&mut parts, display_name);

    parts.join(" ")
}

pub fn compare_natural_student_number(a: &str, b: &str) -> std::cmp::Ordering {
    let a = a.trim();
    let b = b.trim();
    a.chars()
        .count()
        .cmp(&b.chars().count())
        .then_with(|| a.cmp(b))
}

fn normalized_localized_part(ar: Option<&str>, en: &str) -> String {
    let preferred = ar
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| en.trim());
    normalize_arabic(preferred)
}

/// Canonical student comparator respecting organization `StudentSortSettings`
/// and Arabic-normalized alphabetical ordering (`فؤاد` == `فواد`, `أحمد` == `احمد`).
#[allow(clippy::too_many_arguments)]
pub fn compare_student_details(
    a_id: Uuid,
    a_fallback_number: Option<&str>,
    a_detail: Option<&StudentDetail>,
    a_section_name: Option<&str>,
    b_id: Uuid,
    b_fallback_number: Option<&str>,
    b_detail: Option<&StudentDetail>,
    b_section_name: Option<&str>,
    settings: &StudentSortSettings,
) -> std::cmp::Ordering {
    let num_a = a_detail
        .map(|d| d.student.student_number.as_str())
        .or(a_fallback_number)
        .unwrap_or("");
    let num_b = b_detail
        .map(|d| d.student.student_number.as_str())
        .or(b_fallback_number)
        .unwrap_or("");

    let criteria = settings.criteria();
    for criterion in &criteria {
        let cmp = match criterion.field {
            StudentSortField::StudentNumber => compare_natural_student_number(num_a, num_b),
            StudentSortField::Name => match (a_detail, b_detail) {
                (Some(da), Some(db)) => normalized_localized_part(
                    da.person.first_name_ar.as_deref(),
                    &da.person.first_name,
                )
                .cmp(&normalized_localized_part(
                    db.person.first_name_ar.as_deref(),
                    &db.person.first_name,
                ))
                .then_with(|| {
                    normalized_localized_part(
                        da.person.middle_name_ar.as_deref(),
                        da.person.middle_name.as_deref().unwrap_or(""),
                    )
                    .cmp(&normalized_localized_part(
                        db.person.middle_name_ar.as_deref(),
                        db.person.middle_name.as_deref().unwrap_or(""),
                    ))
                })
                .then_with(|| {
                    normalized_localized_part(
                        da.person.last_name_ar.as_deref(),
                        &da.person.last_name,
                    )
                    .cmp(&normalized_localized_part(
                        db.person.last_name_ar.as_deref(),
                        &db.person.last_name,
                    ))
                }),
                _ => std::cmp::Ordering::Equal,
            },
            StudentSortField::CreatedAt => a_detail
                .map(|d| d.student.created_at)
                .cmp(&b_detail.map(|d| d.student.created_at)),
            StudentSortField::AdmittedAt => a_detail
                .map(|d| d.student.admitted_at)
                .cmp(&b_detail.map(|d| d.student.admitted_at)),
            StudentSortField::Status => a_detail
                .map(|d| d.student.status.to_string())
                .cmp(&b_detail.map(|d| d.student.status.to_string())),
            StudentSortField::BirthDate => a_detail
                .map(|d| d.person.birth_date)
                .cmp(&b_detail.map(|d| d.person.birth_date)),
            StudentSortField::Gender => a_detail
                .and_then(|d| d.person.gender.as_deref())
                .cmp(&b_detail.and_then(|d| d.person.gender.as_deref())),
            StudentSortField::Section => normalize_arabic(a_section_name.unwrap_or(""))
                .cmp(&normalize_arabic(b_section_name.unwrap_or(""))),
        };
        if cmp != std::cmp::Ordering::Equal {
            return match criterion.direction {
                StudentSortDirection::Asc => cmp,
                StudentSortDirection::Desc => cmp.reverse(),
            };
        }
    }

    compare_natural_student_number(num_a, num_b).then_with(|| a_id.cmp(&b_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_hamza_alef_and_diacritics() {
        assert_eq!(normalize_arabic("فؤاد"), "فواد");
        assert_eq!(normalize_arabic("فُؤَاد"), "فواد");
        assert_eq!(normalize_arabic("أحمد"), "احمد");
        assert_eq!(normalize_arabic("إبراهيم"), "ابراهيم");
        assert_eq!(normalize_arabic("آدم"), "ادم");
        assert_eq!(normalize_arabic("رئيس"), "رييس");
        assert_eq!(normalize_arabic("فاطمة"), "فاطمه");
        assert_eq!(normalize_arabic("سلمى"), "سلمي");
    }

    #[test]
    fn arabic_sort_order_places_fuad_with_waw_between_ha_and_ya() {
        let mut names = vec!["فيصل", "فؤاد", "فارس", "فهد"];
        names.sort_by_cached_key(|n| normalize_arabic(n));
        // فارس (ف ا) < فهد (ف هـ) < فؤاد/فواد (ف و) < فيصل (ف ي)
        assert_eq!(names, vec!["فارس", "فهد", "فؤاد", "فيصل"]);
    }
}
