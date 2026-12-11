//! Tenant- and branch-isolated `ScopeResolverPort` implementation.

use async_trait::async_trait;
use orbis_app::context::RequestContext;
use orbis_app::ports::reporting::{ResolvedScope, ScopeResolverPort};
use orbis_domain::entities::report::ExtractionScope;
use orbis_domain::errors::DomainError;
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, QueryFilter, QuerySelect,
    QueryTrait, Statement,
};
use std::collections::{BTreeSet, HashSet};

use crate::models::{enrollment, section, student};
use uuid::Uuid;

pub struct DbScopeResolver {
    db: DatabaseConnection,
}

impl DbScopeResolver {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }

    pub async fn sections_in_units(
        &self,
        org_id: Uuid,
        units: &[Uuid],
    ) -> Result<std::collections::HashSet<Uuid>, DomainError> {
        let mut sections = HashSet::new();
        for chunk in units.chunks(500) {
            let placeholders = (2..=chunk.len() + 1)
                .map(|index| format!("${index}"))
                .collect::<Vec<_>>()
                .join(", ");
            let mut values = vec![org_id.into()];
            values.extend(chunk.iter().copied().map(sea_orm::Value::from));
            let rows = self.db.query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                format!("SELECT s.id FROM sections s JOIN org_units u ON u.id = s.org_unit_id AND u.org_id = s.org_id
                 WHERE s.org_id = $1 AND s.is_active AND NOT s.is_deleted AND EXISTS (
                    SELECT 1 FROM org_units a WHERE a.org_id = s.org_id AND a.id IN ({placeholders})
                    AND (u.path = a.path OR substr(u.path, 1, length(a.path) + 1) = a.path || '/')
                 )"),
                values,
            )).await.map_err(|error| DomainError::Internal(format!("Report unit lookup failed: {error}")))?;
            sections.extend(
                rows.into_iter()
                    .filter_map(|row| row.try_get::<Uuid>("", "id").ok()),
            );
        }
        Ok(sections)
    }

    /// Computes the effective organizational-unit path prefix, ensuring a caller
    /// scoped to a branch cannot escalate to a sibling or parent branch.
    pub fn effective_org_unit_prefix(
        caller_prefix: Option<&str>,
        requested_prefix: Option<&str>,
    ) -> Result<Option<String>, DomainError> {
        let caller = caller_prefix.map(str::trim).filter(|s| !s.is_empty());
        let requested = requested_prefix.map(str::trim).filter(|s| !s.is_empty());
        match (caller, requested) {
            (Some(c), Some(r)) => {
                if r == c || r.starts_with(&format!("{c}/")) {
                    Ok(Some(r.to_string()))
                } else {
                    Err(DomainError::Forbidden(
                        "Requested org_unit_path is outside caller organizational scope".into(),
                    ))
                }
            }
            (Some(c), None) => Ok(Some(c.to_string())),
            (None, Some(r)) => Ok(Some(r.to_string())),
            (None, None) => Ok(None),
        }
    }
}

#[async_trait]
impl ScopeResolverPort for DbScopeResolver {
    async fn resolve_scope(
        &self,
        ctx: &RequestContext,
        scope: &ExtractionScope,
    ) -> Result<ResolvedScope, DomainError> {
        scope.validate()?;

        let org_id = ctx.tenant_id;
        let requested_unit = match scope {
            ExtractionScope::OrgUnit { org_unit_path } => Some(org_unit_path.as_str()),
            _ => None,
        };
        let effective_prefix =
            Self::effective_org_unit_prefix(ctx.org_unit_path.as_deref(), requested_unit)?;

        let backend = self.db.get_database_backend();
        let mut section_ids = Vec::new();
        let mut student_ids = Vec::new();

        match scope {
            ExtractionScope::Student { student_id } => {
                let row = self
                    .db
                    .query_one(Statement::from_sql_and_values(
                        backend,
                        "SELECT id FROM students WHERE id = $1 AND org_id = $2 AND is_deleted = FALSE",
                        vec![(*student_id).into(), org_id.into()],
                    ))
                    .await
                    .map_err(|e| DomainError::Internal(format!("Scope student lookup failed: {e}")))?;
                if row.is_none() {
                    return Err(DomainError::NotFound(
                        "Student not found within organization".into(),
                    ));
                }
                student_ids.push(*student_id);
            }
            ExtractionScope::StudentGroup { student_ids: ids } => {
                let mut allowed = HashSet::new();
                for chunk in ids.chunks(500) {
                    let verified = student::Entity::find()
                        .select_only()
                        .column(student::Column::Id)
                        .filter(student::Column::OrgId.eq(org_id))
                        .filter(student::Column::IsDeleted.eq(false))
                        .filter(student::Column::Id.is_in(chunk.iter().copied()))
                        .into_tuple::<Uuid>()
                        .all(&self.db)
                        .await
                        .map_err(|error| {
                            DomainError::Internal(format!(
                                "Scope student group lookup failed: {error}"
                            ))
                        })?;
                    allowed.extend(verified);
                }
                student_ids.extend(ids.iter().copied().filter(|id| allowed.remove(id)));
                if student_ids.is_empty() {
                    return Err(DomainError::NotFound(
                        "No matching students found within organization".into(),
                    ));
                }
            }
            ExtractionScope::Section { section_id } => {
                let row = self
                    .db
                    .query_one(Statement::from_sql_and_values(
                        backend,
                        "SELECT id FROM sections WHERE id = $1 AND org_id = $2 AND is_active = TRUE AND is_deleted = FALSE",
                        vec![(*section_id).into(), org_id.into()],
                    ))
                    .await
                    .map_err(|e| DomainError::Internal(format!("Scope section lookup failed: {e}")))?;
                if row.is_none() {
                    return Err(DomainError::NotFound(
                        "Section not found within organization".into(),
                    ));
                }
                section_ids.push(*section_id);
            }
            ExtractionScope::SectionGroup { section_ids: ids } => {
                let mut allowed = HashSet::new();
                for chunk in ids.chunks(500) {
                    let verified = section::Entity::find()
                        .select_only()
                        .column(section::Column::Id)
                        .filter(section::Column::OrgId.eq(org_id))
                        .filter(section::Column::IsActive.eq(true))
                        .filter(section::Column::IsDeleted.eq(false))
                        .filter(section::Column::Id.is_in(chunk.iter().copied()))
                        .into_tuple::<Uuid>()
                        .all(&self.db)
                        .await
                        .map_err(|error| {
                            DomainError::Internal(format!(
                                "Scope section group lookup failed: {error}"
                            ))
                        })?;
                    allowed.extend(verified);
                }
                section_ids.extend(ids.iter().copied().filter(|id| allowed.remove(id)));
            }
            ExtractionScope::Grade { grade_id, level } => {
                let rows = if let Some(gid) = grade_id {
                    self.db
                        .query_all(Statement::from_sql_and_values(
                            backend,
                            "SELECT id FROM sections WHERE org_id = $1 AND org_unit_id = $2 AND is_active = TRUE AND is_deleted = FALSE ORDER BY name",
                            vec![org_id.into(), (*gid).into()],
                        ))
                        .await
                } else {
                    let lvl = level.as_deref().unwrap_or_default().trim();
                    self.db
                        .query_all(Statement::from_sql_and_values(
                            backend,
                            "SELECT id FROM sections WHERE org_id = $1 AND level = $2 AND is_active = TRUE AND is_deleted = FALSE ORDER BY name",
                            vec![org_id.into(), lvl.into()],
                        ))
                        .await
                }
                .map_err(|e| DomainError::Internal(format!("Scope grade lookup failed: {e}")))?;
                for row in rows {
                    if let Ok(id) = row.try_get::<Uuid>("", "id") {
                        section_ids.push(id);
                    }
                }
            }
            ExtractionScope::Organization | ExtractionScope::OrgUnit { .. } => {
                let rows = self
                    .db
                    .query_all(Statement::from_sql_and_values(
                        backend,
                        "SELECT id FROM sections WHERE org_id = $1 AND is_active = TRUE AND is_deleted = FALSE ORDER BY name",
                        vec![org_id.into()],
                    ))
                    .await
                    .map_err(|e| {
                        DomainError::Internal(format!("Scope organization lookup failed: {e}"))
                    })?;
                for row in rows {
                    if let Ok(id) = row.try_get::<Uuid>("", "id") {
                        section_ids.push(id);
                    }
                }
            }
        }

        if !student_ids.is_empty() {
            let mut enrolled_sections = BTreeSet::new();
            for chunk in student_ids.chunks(500) {
                let valid_sections = section::Entity::find()
                    .select_only()
                    .column(section::Column::Id)
                    .filter(section::Column::OrgId.eq(org_id))
                    .filter(section::Column::IsDeleted.eq(false))
                    .into_query();
                let ids = enrollment::Entity::find()
                    .select_only()
                    .column(enrollment::Column::SectionId)
                    .distinct()
                    .filter(enrollment::Column::OrgId.eq(org_id))
                    .filter(enrollment::Column::StudentId.is_in(chunk.iter().copied()))
                    .filter(enrollment::Column::Status.is_in(["active", "pending_approval"]))
                    .filter(enrollment::Column::SectionId.in_subquery(valid_sections))
                    .into_tuple::<Uuid>()
                    .all(&self.db)
                    .await
                    .map_err(|error| {
                        DomainError::Internal(format!("Report roster scope lookup failed: {error}"))
                    })?;
                enrolled_sections.extend(ids);
            }
            section_ids.extend(enrolled_sections);
        }

        if let Some(prefix) = effective_prefix.as_deref() {
            let allowed = self.db.query_all(Statement::from_sql_and_values(
                backend,
                "SELECT s.id FROM sections s JOIN org_units u ON u.id = s.org_unit_id AND u.org_id = s.org_id                  WHERE s.org_id = $1 AND s.is_active AND NOT s.is_deleted                  AND (u.path = $2 OR substr(u.path, 1, length($2) + 1) = $2 || '/')",
                vec![org_id.into(), prefix.into()],
            )).await.map_err(|error| DomainError::Internal(format!("Report branch lookup failed: {error}")))?;
            let allowed: std::collections::HashSet<Uuid> = allowed
                .into_iter()
                .filter_map(|row| row.try_get("", "id").ok())
                .collect();
            section_ids.retain(|id| allowed.contains(id));
        }

        Ok(ResolvedScope {
            org_id,
            org_unit_path_prefix: effective_prefix,
            scope: scope.clone(),
            section_ids,
            student_ids,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn section_group_filters_tenants_and_inactive_sections_without_duplicates() {
        let db = sea_orm::Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared(
            "CREATE TABLE sections (id BLOB, org_id BLOB, is_active BOOLEAN, is_deleted BOOLEAN)",
        )
        .await
        .unwrap();

        let org = Uuid::new_v4();
        let first = Uuid::new_v4();
        let second = Uuid::new_v4();
        let inactive = Uuid::new_v4();
        let foreign = Uuid::new_v4();
        for (id, tenant, active) in [
            (first, org, true),
            (second, org, true),
            (inactive, org, false),
            (foreign, Uuid::new_v4(), true),
        ] {
            db.execute(Statement::from_sql_and_values(
                sea_orm::DbBackend::Sqlite,
                "INSERT INTO sections VALUES ($1, $2, $3, FALSE)",
                [id.into(), tenant.into(), active.into()],
            ))
            .await
            .unwrap();
        }

        let context = RequestContext {
            tenant_id: org,
            actor: orbis_domain::iam::actor::Actor::System,
            request_id: "test-section-group".into(),
            source: orbis_app::context::ActionSource::System,
            org_unit_path: None,
        };
        let scope = ExtractionScope::SectionGroup {
            section_ids: vec![second, foreign, first, inactive, second],
        };
        let resolved = DbScopeResolver::new(db)
            .resolve_scope(&context, &scope)
            .await
            .unwrap();

        assert_eq!(resolved.section_ids, vec![second, first]);
    }

    #[test]
    fn org_unit_prefix_prevents_branch_escalation() {
        assert_eq!(
            DbScopeResolver::effective_org_unit_prefix(Some("/branch-a"), Some("/branch-a/sub"))
                .unwrap(),
            Some("/branch-a/sub".to_string())
        );
        assert_eq!(
            DbScopeResolver::effective_org_unit_prefix(Some("/branch-a"), None).unwrap(),
            Some("/branch-a".to_string())
        );
        assert!(
            DbScopeResolver::effective_org_unit_prefix(Some("/branch-a"), Some("/branch-b"))
                .is_err()
        );
        assert!(DbScopeResolver::effective_org_unit_prefix(Some("/branch-a"), Some("/")).is_err());
    }
}
