use super::academic_period::{PeriodKind, PeriodType};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub mod eg;
pub mod generic;
pub mod sa;
pub mod ye;

/// Educational stage definition within a national profile.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EducationStage {
    pub code: String,
    pub name: String,
    pub name_ar: String,
    pub order: u32,
    pub levels: Vec<EducationLevel>,
}

/// Specific educational grade/level within a stage.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EducationLevel {
    pub code: String,
    pub name: String,
    pub name_ar: String,
    pub order: u32,
    pub track: Option<String>,
}

/// Regulatory/ministry authority for an institution type in a country.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RegulatoryAuthority {
    pub institution_type: String,
    pub ministry_name: String,
    pub ministry_name_ar: String,
}

/// Default subject definition for a country profile and institution type.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DefaultSubjectDef {
    pub code: String,
    pub name: String,
    pub name_ar: String,
    pub is_core: bool,
    pub credit_hours: i32,
    pub institution_type: String,
}

/// Country-specific grading scale and policy defaults.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CountryGradingPolicy {
    pub passing_percentage: rust_decimal::Decimal,
    pub honors_percentage: rust_decimal::Decimal,
    pub default_scale: String,
    pub grade_bands: Vec<CountryGradeBand>,
    /// Minimum percentage required on a final written examination when the
    /// country rule defines a conditional exam gate.
    #[serde(default)]
    pub minimum_final_exam_percentage: Option<rust_decimal::Decimal>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CountryGradeBand {
    pub code: String,
    pub label: String,
    pub label_ar: String,
    pub minimum_score: rust_decimal::Decimal,
}

/// A supplementary calendar period defined by a country's ministerial calendar
/// beyond the core teaching months (prep, breaks, public exams).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SupplementaryPeriodDef {
    pub code: String,
    pub name: String,
    pub name_ar: String,
    pub period_type: PeriodType,
    pub period_kind: PeriodKind,
    pub start_offset_days: i64,
    pub duration_days: i64,
    pub sort_order: i32,
    pub parent_term_code: Option<String>,
}

/// Official academic calendar template for a country profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CountryCalendarTemplate {
    pub code: String,
    pub name: String,
    pub name_ar: String,
    pub hijri_start_year: i32,
    pub hijri_start_month: u8,
    pub hijri_start_day: u8,
    pub gregorian_years: String,
    pub decision_number: Option<String>,
    pub decision_date_hijri: Option<String>,
    pub decision_date_gregorian: Option<String>,
    pub authority: String,
    pub authority_ar: String,
    pub school_week_days: u8,
    pub total_calendar_days: u16,
    pub total_holiday_days: u16,
    pub preparation_days: u16,
    pub supplementary_periods: Vec<SupplementaryPeriodDef>,
    pub provenance_metadata: serde_json::Value,
}

/// Versioned Country Profile entity.
/// Defines national defaults, localization, regulatory authorities, and education stages.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CountryProfile {
    pub id: Uuid,
    pub country_code: String,
    pub name: String,
    pub name_ar: String,
    pub default_locale: String,
    pub default_timezone: String,
    pub default_currency: String,
    pub default_calendar: String,
    pub is_active: bool,
    pub version: i32,
    pub stages: Vec<EducationStage>,
    pub grading_policy: Option<CountryGradingPolicy>,
    pub authorities: Vec<RegulatoryAuthority>,
    pub default_subjects: Vec<DefaultSubjectDef>,
    pub calendar_template: Option<CountryCalendarTemplate>,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

fn canonical_education_institution_type(value: &str) -> Option<&'static str> {
    match value.trim().to_ascii_lowercase().as_str() {
        "school" | "k12_school" | "k12" => Some("school"),
        "university" | "college" | "higher_education" => Some("university"),
        "institute" | "training_center" | "vocational_institute" | "language_center" => {
            Some("institute")
        }
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CountryTaxPolicy {
    pub tax_name: &'static str,
    pub tax_name_ar: &'static str,
    pub standard_rate: f64,
    pub requires_zatca_qr: bool,
    pub currency_decimals: u8,
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Encode ZATCA Phase-1 e-invoice QR payload as Base64 TLV (Tags 1..5).
pub fn encode_zatca_tlv_qr(
    seller_name: &str,
    vat_number: &str,
    timestamp_iso: &str,
    total_with_vat: &str,
    vat_amount: &str,
) -> String {
    let mut buf = Vec::new();
    for (tag, val) in [
        (1u8, seller_name),
        (2u8, vat_number),
        (3u8, timestamp_iso),
        (4u8, total_with_vat),
        (5u8, vat_amount),
    ] {
        let bytes = val.as_bytes();
        let len = bytes.len().min(u8::MAX as usize) as u8;
        buf.push(tag);
        buf.push(len);
        buf.extend_from_slice(&bytes[..len as usize]);
    }
    base64_encode(&buf)
}

impl CountryProfile {
    /// Factory for the official Yemeni educational profile (YE).
    pub fn yemen() -> Self {
        ye::build()
    }

    /// Resolve regional defaults and per-country educational/certificate profile.
    pub fn resolve(code: Option<&str>) -> Self {
        let code = code
            .map(str::trim)
            .filter(|code| !code.is_empty())
            .unwrap_or("YE")
            .to_ascii_uppercase();

        match code.as_str() {
            "YE" => ye::build(),
            "SA" => sa::build(),
            "EG" => eg::build(),
            _ => {
                let region = setup_regions().iter().find(|region| region.code == code);
                generic::build(code, region)
            }
        }
    }

    pub fn recommends_hijri(&self) -> bool {
        setup_regions()
            .iter()
            .any(|region| region.code == self.country_code && region.hijri)
    }

    pub fn default_date_format(&self) -> &'static str {
        setup_regions()
            .iter()
            .find(|region| region.code == self.country_code)
            .map_or("YYYY-MM-DD", |region| region.date_format.as_str())
    }

    /// Resolve regulatory/ministry authority for an institution type under this country profile.
    pub fn authority_for(&self, inst_type: &str) -> Option<&RegulatoryAuthority> {
        let normalized = canonical_education_institution_type(inst_type)?;
        self.authorities
            .iter()
            .find(|a| canonical_education_institution_type(&a.institution_type) == Some(normalized))
    }

    /// Resolve country- & institution-specific workflow approval defaults for Day-1 bootstrap.
    pub fn default_workflow_policies(
        &self,
        inst_type: &str,
    ) -> super::settings::WorkflowApprovalSettings {
        match self.country_code.as_str() {
            "YE" => ye::default_workflow_policies(inst_type),
            _ => ye::default_workflow_policies(inst_type),
        }
    }

    /// Standard VAT / sales tax rate (%) for a given country code.
    /// Jurisdiction-specific: e.g. SA=15%, EG=14%, AE/OM=5%, BH=10%, JO=16%, YE=0%.
    pub fn default_tax_rate_for_country(country_code: &str) -> f64 {
        Self::tax_policy_for_country(country_code).standard_rate
    }

    /// Country-specific tax & currency formatting policy (VAT rate, label, ZATCA QR, decimals).
    pub fn tax_policy_for_country(country_code: &str) -> CountryTaxPolicy {
        match country_code.trim().to_ascii_uppercase().as_str() {
            "SA" => CountryTaxPolicy {
                tax_name: "VAT",
                tax_name_ar: "ضريبة القيمة المضافة",
                standard_rate: 15.0,
                requires_zatca_qr: true,
                currency_decimals: 2,
            },
            "EG" => CountryTaxPolicy {
                tax_name: "VAT",
                tax_name_ar: "ضريبة القيمة المضافة",
                standard_rate: 14.0,
                requires_zatca_qr: false,
                currency_decimals: 2,
            },
            "BH" => CountryTaxPolicy {
                tax_name: "VAT",
                tax_name_ar: "ضريبة القيمة المضافة",
                standard_rate: 10.0,
                requires_zatca_qr: false,
                currency_decimals: 3,
            },
            "AE" => CountryTaxPolicy {
                tax_name: "VAT",
                tax_name_ar: "ضريبة القيمة المضافة",
                standard_rate: 5.0,
                requires_zatca_qr: false,
                currency_decimals: 2,
            },
            "OM" => CountryTaxPolicy {
                tax_name: "VAT",
                tax_name_ar: "ضريبة القيمة المضافة",
                standard_rate: 5.0,
                requires_zatca_qr: false,
                currency_decimals: 3,
            },
            "JO" => CountryTaxPolicy {
                tax_name: "Sales Tax",
                tax_name_ar: "ضريبة المبيعات",
                standard_rate: 16.0,
                requires_zatca_qr: false,
                currency_decimals: 3,
            },
            "KW" => CountryTaxPolicy {
                tax_name: "None",
                tax_name_ar: "معفى",
                standard_rate: 0.0,
                requires_zatca_qr: false,
                currency_decimals: 3,
            },
            _ => CountryTaxPolicy {
                tax_name: "None",
                tax_name_ar: "معفى",
                standard_rate: 0.0,
                requires_zatca_qr: false,
                currency_decimals: 2,
            },
        }
    }

    pub fn tax_policy(&self) -> CountryTaxPolicy {
        Self::tax_policy_for_country(&self.country_code)
    }

    /// Apply country- & institution-specific Day-1 operational defaults
    /// (registration rules, student sorting, academic/enrollment flags, finance,
    /// notifications, autopilot, and workflow policies).
    pub fn apply_operational_defaults(
        &self,
        settings: &mut super::settings::OrganizationSettings,
        inst_type: &str,
        currency_override: Option<&str>,
    ) {
        match self.country_code.as_str() {
            "YE" => ye::apply_operational_defaults(
                &self.default_currency,
                settings,
                inst_type,
                currency_override,
            ),
            _ => ye::apply_operational_defaults(
                &self.default_currency,
                settings,
                inst_type,
                currency_override,
            ),
        }
        settings.finance.tax_rate = Self::default_tax_rate_for_country(&self.country_code);
    }

    /// Filter applicable education stages for an institution type under this country profile.
    pub fn stages_for(&self, inst_type: &str) -> Vec<&EducationStage> {
        let Some(normalized) = canonical_education_institution_type(inst_type) else {
            return Vec::new();
        };
        match normalized {
            "school" => self
                .stages
                .iter()
                .filter(|s| s.code == "BASIC" || s.code == "SECONDARY")
                .collect(),
            "university" => self
                .stages
                .iter()
                .filter(|s| s.code == "HIGHER_ED")
                .collect(),
            "institute" => self
                .stages
                .iter()
                .filter(|s| s.code == "VOCATIONAL")
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Filter default subjects for an institution type under this country profile.
    pub fn subjects_for(&self, inst_type: &str) -> Vec<&DefaultSubjectDef> {
        let Some(normalized) = canonical_education_institution_type(inst_type) else {
            return Vec::new();
        };
        self.default_subjects
            .iter()
            .filter(|s| {
                canonical_education_institution_type(&s.institution_type) == Some(normalized)
            })
            .collect()
    }

    /// Format localized academic year display names according to the country's calendar convention.
    pub fn format_academic_year_names(
        &self,
        hijri_year: i32,
        gregorian_year: i32,
    ) -> (String, String) {
        if self.recommends_hijri() {
            (
                format!(
                    "{} AH / {}-{}",
                    hijri_year,
                    gregorian_year,
                    gregorian_year + 1
                ),
                format!(
                    "{} هـ / {}-{} م",
                    hijri_year,
                    gregorian_year,
                    gregorian_year + 1
                ),
            )
        } else {
            (
                format!("{}-{}", gregorian_year, gregorian_year + 1),
                format!("{}-{} م", gregorian_year, gregorian_year + 1),
            )
        }
    }

    /// Country-specific school term & certificate assessment schemes beyond the
    /// universal monthly/periodic defaults.
    pub fn school_assessment_schemes(
        &self,
        org_id: Uuid,
    ) -> Vec<super::assessment_scheme::AssessmentScheme> {
        match self.country_code.as_str() {
            "YE" => ye::school_assessment_schemes(org_id),
            "SA" => sa::school_assessment_schemes(org_id),
            "EG" => eg::school_assessment_schemes(org_id),
            _ => Vec::new(),
        }
    }
}

#[derive(serde::Deserialize)]
pub(crate) struct SetupRegion {
    pub code: String,
    pub name: String,
    pub name_ar: String,
    pub language: String,
    pub timezone: String,
    pub currency: String,
    pub hijri: bool,
    pub date_format: String,
}

pub(crate) fn setup_regions() -> &'static [SetupRegion] {
    static REGIONS: std::sync::OnceLock<Vec<SetupRegion>> = std::sync::OnceLock::new();
    REGIONS.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../../../../../packages/location/src/setup-regions.json"
        ))
        .expect("invalid setup region catalog")
    })
}

pub(crate) fn standard_arab_grade_bands(passing_score: i64) -> Vec<CountryGradeBand> {
    use rust_decimal::Decimal;
    vec![
        CountryGradeBand {
            code: "A".to_string(),
            label: "Excellent".to_string(),
            label_ar: "ممتاز".to_string(),
            minimum_score: Decimal::from(90),
        },
        CountryGradeBand {
            code: "B".to_string(),
            label: "Very Good".to_string(),
            label_ar: "جيد جداً".to_string(),
            minimum_score: Decimal::from(80),
        },
        CountryGradeBand {
            code: "C".to_string(),
            label: "Good".to_string(),
            label_ar: "جيد".to_string(),
            minimum_score: Decimal::from(65),
        },
        CountryGradeBand {
            code: "D".to_string(),
            label: "Pass".to_string(),
            label_ar: "مقبول".to_string(),
            minimum_score: Decimal::from(passing_score),
        },
        CountryGradeBand {
            code: "F".to_string(),
            label: "Fail".to_string(),
            label_ar: "راسب".to_string(),
            minimum_score: Decimal::ZERO,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::CountryProfile;

    #[test]
    fn regional_defaults_do_not_copy_yemeni_academic_policy() {
        let profile = CountryProfile::resolve(Some(" us "));
        assert_eq!(profile.country_code, "US");
        assert_eq!(profile.default_currency, "USD");
        assert_eq!(profile.default_timezone, "America/New_York");
        assert_eq!(profile.default_date_format(), "MM/DD/YYYY");
        assert!(!profile.recommends_hijri());
        assert!(profile.stages.is_empty());
        assert!(profile.authorities.is_empty());
        assert!(profile.grading_policy.is_none());

        let yemen = CountryProfile::resolve(Some("YE"));
        assert_eq!(yemen.default_currency, "YER");
        assert!(yemen.recommends_hijri());
        assert!(yemen.grading_policy.is_some());
        let cal = yemen
            .calendar_template
            .as_ref()
            .expect("Yemen profile should include official school calendar template");
        assert_eq!(cal.code, "YE-OFFICIAL-SCHOOL");
        assert!(cal.hijri_start_year >= 1447);
        assert_eq!(cal.supplementary_periods.len(), 5);

        let saudi = CountryProfile::resolve(Some("SA"));
        assert_eq!(saudi.default_currency, "SAR");
        assert!(saudi.grading_policy.is_some());
        assert!(!saudi.stages.is_empty());
    }

    #[test]
    fn country_tax_rates_match_regional_vat_policies() {
        let cases = [
            ("YE", 0.0, "YER"),
            ("SA", 15.0, "SAR"),
            ("EG", 14.0, "EGP"),
            ("AE", 5.0, "AED"),
            ("OM", 5.0, "OMR"),
            ("BH", 10.0, "BHD"),
            ("JO", 16.0, "JOD"),
            ("US", 0.0, "USD"),
        ];
        for (code, expected_rate, expected_currency) in cases {
            let profile = CountryProfile::resolve(Some(code));
            assert_eq!(profile.default_currency, expected_currency);
            let mut settings = super::super::settings::OrganizationSettings::default();
            profile.apply_operational_defaults(&mut settings, "school", None);
            assert_eq!(
                settings.finance.tax_rate, expected_rate,
                "unexpected tax_rate for {code}"
            );
            assert_eq!(settings.finance.currency, expected_currency);
        }
        assert!(
            CountryProfile::resolve(Some("SA"))
                .tax_policy()
                .requires_zatca_qr
        );
        assert!(
            !CountryProfile::resolve(Some("YE"))
                .tax_policy()
                .requires_zatca_qr
        );
        assert_eq!(
            CountryProfile::resolve(Some("OM"))
                .tax_policy()
                .currency_decimals,
            3
        );
    }

    #[test]
    fn zatca_phase1_tlv_qr_encodes_expected_tags() {
        let encoded = super::encode_zatca_tlv_qr(
            "Orbis School",
            "300000000000003",
            "2026-12-08T15:00:00Z",
            "1150.00",
            "150.00",
        );
        // "Orbis School" starts with tag 0x01, len 0x0c -> base64 starts with "AQxPcmJp"
        assert!(encoded.starts_with("AQxPcmJp"));
        assert!(!encoded.contains(' '));
    }
}
