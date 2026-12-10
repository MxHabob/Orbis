//! Batched, tenant-isolated data extractors driven by `ResolvedScope` and `BatchSpec`.

use orbis_app::ports::reporting::ResolvedScope;
use orbis_domain::entities::report::{BatchSpec, ExtractionScope};
use orbis_domain::errors::DomainError;
use sea_orm::{ConnectionTrait, DatabaseConnection, Statement};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ScopedStudentRow {
    pub id: Uuid,
    pub index: usize,
    pub student_number: String,
    pub full_name: String,
    pub section_id: Option<Uuid>,
    pub section_name: String,
}

/// Loads a bounded batch of students for any `ResolvedScope` (`Student`, `StudentGroup`,
/// `Section`, `Grade`, `Organization`, `OrgUnit`) while strictly enforcing `org_id`.
pub async fn load_students_batch(
    db: &DatabaseConnection,
    scope: &ResolvedScope,
    period_id: Option<Uuid>,
    batch: &BatchSpec,
    is_ar: bool,
) -> Result<Vec<ScopedStudentRow>, DomainError> {
    let backend = db.get_database_backend();
    let name_expr = if is_ar {
        "COALESCE(NULLIF(TRIM(COALESCE(p.first_name_ar, '') || ' ' || COALESCE(p.last_name_ar, '')), ''), NULLIF(TRIM(COALESCE(p.first_name, '') || ' ' || COALESCE(p.last_name, '')), ''), p.display_name, st.student_number, '') as full_name"
    } else {
        "COALESCE(NULLIF(TRIM(COALESCE(p.first_name, '') || ' ' || COALESCE(p.last_name, '')), ''), p.display_name, st.student_number, '') as full_name"
    };
    let sec_name_expr = if is_ar {
        "COALESCE(NULLIF(TRIM(sec.name_ar), ''), sec.name, '') as section_name"
    } else {
        "COALESCE(sec.name, '') as section_name"
    };

    let mut sql = format!(
        "SELECT DISTINCT st.id, st.student_number, {name_expr}, e.section_id, {sec_name_expr} \
         FROM students st \
         LEFT JOIN persons p ON st.person_id = p.id \
         LEFT JOIN enrollments e ON e.student_id = st.id AND e.org_id = st.org_id AND e.status IN ('active', 'pending_approval') \
         LEFT JOIN sections sec ON e.section_id = sec.id \
         WHERE st.org_id = $1 AND st.is_deleted = FALSE"
    );
    let mut values: Vec<sea_orm::Value> = vec![scope.org_id.into()];

    if let Some(pid) = period_id {
        let idx = values.len() + 1;
        sql.push_str(&format!(
            " AND (e.period_id = ${idx} OR e.period_id IS NULL)"
        ));
        values.push(pid.into());
    }

    match &scope.scope {
        ExtractionScope::Student { .. } | ExtractionScope::StudentGroup { .. } => {
            if scope.student_ids.is_empty() {
                return Ok(vec![]);
            }
            let placeholders: Vec<String> = scope
                .student_ids
                .iter()
                .map(|id| {
                    let idx = values.len() + 1;
                    values.push((*id).into());
                    format!("${idx}")
                })
                .collect();
            sql.push_str(&format!(" AND st.id IN ({})", placeholders.join(", ")));
        }
        ExtractionScope::Section { .. }
        | ExtractionScope::Grade { .. }
        | ExtractionScope::Organization
        | ExtractionScope::OrgUnit { .. } => {
            if scope.section_ids.is_empty() {
                return Ok(vec![]);
            }
            let placeholders: Vec<String> = scope
                .section_ids
                .iter()
                .map(|id| {
                    let idx = values.len() + 1;
                    values.push((*id).into());
                    format!("${idx}")
                })
                .collect();
            sql.push_str(&format!(
                " AND e.section_id IN ({})",
                placeholders.join(", ")
            ));
        }
    }

    let limit_idx = values.len() + 1;
    let offset_idx = values.len() + 2;
    values.push((batch.page_size as i64).into());
    values.push((batch.offset() as i64).into());

    sql.push_str(&format!(
        " ORDER BY sec.name, full_name LIMIT ${limit_idx} OFFSET ${offset_idx}"
    ));

    let rows = db
        .query_all(Statement::from_sql_and_values(backend, &sql, values))
        .await
        .map_err(|e| DomainError::Internal(format!("Scoped student batch query failed: {e}")))?;

    let start_idx = batch.offset() as usize;
    Ok(rows
        .into_iter()
        .enumerate()
        .filter_map(|(i, row)| {
            let id = row.try_get::<Uuid>("", "id").ok()?;
            Some(ScopedStudentRow {
                id,
                index: start_idx + i + 1,
                student_number: row.try_get("", "student_number").unwrap_or_default(),
                full_name: row.try_get("", "full_name").unwrap_or_default(),
                section_id: row.try_get::<Option<Uuid>>("", "section_id").ok().flatten(),
                section_name: row.try_get("", "section_name").unwrap_or_default(),
            })
        })
        .collect())
}
