use orbis_domain::entities::ministry_sync::MinistryOfficeEntry;

const OFFICES_JSON: &str = include_str!("../../assets/ministry_offices.json");

/// Returns the built-in catalog of Ministry of Education district/regional offices.
pub fn list_ministry_offices(country_code: Option<&str>) -> Vec<MinistryOfficeEntry> {
    let entries: Vec<MinistryOfficeEntry> =
        serde_json::from_str(OFFICES_JSON).expect("invalid ministry_offices.json catalog");
    match country_code.map(str::trim).filter(|c| !c.is_empty()) {
        Some(cc) => entries
            .into_iter()
            .filter(|e| e.country_code.eq_ignore_ascii_case(cc))
            .collect(),
        None => entries,
    }
}

pub fn find_ministry_office(code: &str) -> Option<MinistryOfficeEntry> {
    list_ministry_offices(None)
        .into_iter()
        .find(|e| e.code.eq_ignore_ascii_case(code.trim()))
}
