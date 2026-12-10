//! Tenant- and branch-isolated `ScopeResolverPort` implementation.

use async_trait::async_trait;
use orbis_app::context::RequestContext;
use orbis_app::ports::reporting::{ResolvedScope, ScopeResolverPort};
use orbis_domain::entities::report::ExtractionScope;
use orbis_domain::errors::DomainError;
use sea_orm::{ConnectionTrait, DatabaseConnection, Statement};
use uuid::Uuid;

pub struct DbScopeResolver {
    db: DatabaseConnection,
}

impl DbScopeResolver {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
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
                for sid in ids {
                    let row = self
                        .db
                        .query_one(Statement::from_sql_and_values(
                            backend,
                            "SELECT id FROM students WHERE id = $1 AND org_id = $2 AND is_deleted = FALSE",
                            vec![(*sid).into(), org_id.into()],
                        ))
                        .await
                        .map_err(|e| {
                            DomainError::Internal(format!("Scope student group lookup failed: {e}"))
                        })?;
                    if row.is_some() {
                        student_ids.push(*sid);
                    }
                }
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
