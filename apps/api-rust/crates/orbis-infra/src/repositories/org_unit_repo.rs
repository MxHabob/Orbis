use async_trait::async_trait;
use chrono::Utc;
use orbis_app::context::RequestContext;
use orbis_app::ports::repositories::OrgUnitRepository;
use orbis_domain::entities::org_unit::OrgUnit as DomainOrgUnit;
use orbis_domain::errors::DomainError;
use orbis_domain::events::DomainEvent;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
    Set, TransactionTrait,
};
use uuid::Uuid;

use crate::models::org_unit::{self, Entity as OrgUnitEntity};

pub struct OrgUnitRepoImpl {
    pub db: DatabaseConnection,
}

#[async_trait]
impl OrgUnitRepository for OrgUnitRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainOrgUnit>, DomainError> {
        let model = OrgUnitEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(model.map(into_domain))
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DomainOrgUnit>, DomainError> {
        let models = OrgUnitEntity::find()
            .filter(org_unit::Column::OrgId.eq(org_id))
            .filter(org_unit::Column::IsActive.eq(true))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(models.into_iter().map(into_domain).collect())
    }

    async fn delete(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let unit = OrgUnitEntity::find_by_id(id)
            .filter(org_unit::Column::OrgId.eq(ctx.tenant_id))
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Organization unit not found".into()))?;
        if OrgUnitEntity::find()
            .filter(org_unit::Column::ParentId.eq(id))
            .count(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            > 0
        {
            return Err(DomainError::Validation(
                "Cannot delete a unit with children".into(),
            ));
        }
        let deleted = OrgUnitEntity::delete_many()
            .filter(org_unit::Column::Id.eq(id))
            .filter(org_unit::Column::OrgId.eq(ctx.tenant_id))
            .exec(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if deleted.rows_affected != 1 {
            return Err(DomainError::NotFound("Organization unit not found".into()));
        }
        let event = DomainEvent::OrgUnitDeleted {
            unit_id: id,
            org_id: unit.org_id,
            timestamp: Utc::now(),
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            unit.org_id,
            "org_unit",
            Some(id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn find_children(&self, parent_id: Uuid) -> Result<Vec<DomainOrgUnit>, DomainError> {
        let models = OrgUnitEntity::find()
            .filter(org_unit::Column::ParentId.eq(parent_id))
            .filter(org_unit::Column::IsActive.eq(true))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(models.into_iter().map(into_domain).collect())
    }

    async fn find_descendants(
        &self,
        org_id: Uuid,
        path_prefix: &str,
    ) -> Result<Vec<DomainOrgUnit>, DomainError> {
        let slash_prefix = path_prefix.trim_end_matches('/');
        let models = OrgUnitEntity::find()
            .filter(org_unit::Column::OrgId.eq(org_id))
            .filter(org_unit::Column::IsActive.eq(true))
            .filter(
                org_unit::Column::Path
                    .starts_with(format!("{}.", path_prefix))
                    .or(org_unit::Column::Path.starts_with(format!("{}/", slash_prefix))),
            )
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(models.into_iter().map(into_domain).collect())
    }

    async fn count_branches(&self, org_id: Uuid) -> Result<u32, DomainError> {
        let count = OrgUnitEntity::find()
            .filter(org_unit::Column::OrgId.eq(org_id))
            .filter(org_unit::Column::UnitType.eq("branch"))
            .filter(org_unit::Column::IsActive.eq(true))
            .count(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(count as u32)
    }

    async fn save(&self, ctx: &RequestContext, unit: &DomainOrgUnit) -> Result<(), DomainError> {
        if unit.org_id != ctx.tenant_id {
            return Err(DomainError::NotFound("Organization unit not found".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let existing = OrgUnitEntity::find_by_id(unit.id)
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        if existing
            .as_ref()
            .is_some_and(|previous| previous.org_id != ctx.tenant_id)
        {
            return Err(DomainError::NotFound("Organization unit not found".into()));
        }
        let expected = if let Some(parent_id) = unit.parent_id {
            if parent_id == unit.id {
                return Err(DomainError::Validation(
                    "A unit cannot parent itself".into(),
                ));
            }
            let parent = OrgUnitEntity::find_by_id(parent_id)
                .filter(org_unit::Column::OrgId.eq(ctx.tenant_id))
                .one(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?
                .ok_or_else(|| {
                    DomainError::NotFound("Parent organization unit not found".into())
                })?;
            if !parent.is_active {
                return Err(DomainError::Validation(
                    "Parent organization unit is inactive".into(),
                ));
            }
            (
                DomainOrgUnit::child_path(&parent.path, unit.id),
                parent.depth + 1,
            )
        } else {
            (DomainOrgUnit::root_path(unit.id), 0)
        };
        let unchanged_legacy_path = existing.as_ref().is_some_and(|previous| {
            previous.parent_id == unit.parent_id
                && previous.path == unit.path
                && previous.depth == unit.depth
        });
        if !unchanged_legacy_path && (unit.path != expected.0 || unit.depth != expected.1) {
            return Err(DomainError::Validation(
                "Organization unit path does not match its parent".into(),
            ));
        }
        if existing
            .as_ref()
            .is_some_and(|previous| previous.parent_id != unit.parent_id)
            && OrgUnitEntity::find()
                .filter(org_unit::Column::ParentId.eq(unit.id))
                .count(&txn)
                .await
                .map_err(|error| DomainError::Internal(error.to_string()))?
                > 0
        {
            return Err(DomainError::Validation("Only leaf units can move".into()));
        }
        let active_model = org_unit::ActiveModel {
            id: Set(unit.id),
            org_id: Set(unit.org_id),
            parent_id: Set(unit.parent_id),
            path: Set(unit.path.clone()),
            depth: Set(unit.depth),
            name: Set(unit.name.clone()),
            name_ar: Set(unit.name_ar.clone()),
            code: Set(unit.code.clone()),
            unit_type: Set(unit.unit_type.clone()),
            head_id: Set(unit.head_id),
            capacity: Set(unit.capacity),
            room_number: Set(unit.room_number.clone()),
            floor: Set(unit.floor),
            building: Set(unit.building.clone()),
            settings: Set(unit.settings.clone()),
            local_policies: Set(unit.local_policies.clone()),
            data_isolation: Set(unit.data_isolation.clone()),
            clearing_account_id: Set(unit.clearing_account_id),
            children_count: Set(unit.children_count),
            descendant_count: Set(unit.descendant_count),
            sort_order: Set(unit.sort_order),
            is_active: Set(unit.is_active),
            created_by: Set(unit.created_by),
            updated_by: Set(ctx.user_id()),
            created_at: Set(unit.created_at),
            updated_at: Set(unit.updated_at),
            ..Default::default()
        };

        let event = if existing.is_some() {
            active_model
                .update(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::OrgUnitUpdated {
                unit_id: unit.id,
                org_id: unit.org_id,
                timestamp: unit.updated_at,
            }
        } else {
            active_model
                .insert(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::OrgUnitCreated {
                unit_id: unit.id,
                org_id: unit.org_id,
                parent_id: unit.parent_id,
                unit_type: unit.unit_type.clone(),
                timestamp: unit.created_at,
            }
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            unit.org_id,
            "org_unit",
            Some(unit.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }
}

fn into_domain(m: org_unit::Model) -> DomainOrgUnit {
    DomainOrgUnit {
        id: m.id,
        org_id: m.org_id,
        parent_id: m.parent_id,
        path: m.path,
        depth: m.depth,
        name: m.name,
        name_ar: m.name_ar,
        code: m.code,
        unit_type: m.unit_type,
        head_id: m.head_id,
        capacity: m.capacity,
        room_number: m.room_number,
        floor: m.floor,
        building: m.building,
        settings: m.settings,
        local_policies: m.local_policies,
        data_isolation: m.data_isolation,
        clearing_account_id: m.clearing_account_id,
        children_count: m.children_count,
        descendant_count: m.descendant_count,
        sort_order: m.sort_order,
        is_active: m.is_active,
        created_by: m.created_by,
        updated_by: m.updated_by,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use sea_orm::{ConnectionTrait, Database, PaginatorTrait, Schema};

    #[tokio::test]
    async fn unit_hierarchy_and_audit_commit_together() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        for table in [
            schema.create_table_from_entity(OrgUnitEntity).to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .to_owned(),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        let repo = OrgUnitRepoImpl { db };
        let org_id = Uuid::new_v4();
        let user_id = Uuid::new_v4();
        let ctx = RequestContext {
            tenant_id: org_id,
            actor: orbis_domain::iam::actor::Actor::User(user_id),
            request_id: "unit-audit-test".into(),
            source: orbis_app::context::ActionSource::Api,
            org_unit_path: None,
        };
        let now = Utc::now();
        let root_id = Uuid::new_v4();
        let root = DomainOrgUnit {
            id: root_id,
            org_id,
            parent_id: None,
            path: DomainOrgUnit::root_path(root_id),
            depth: 0,
            name: "Root".into(),
            name_ar: None,
            code: None,
            unit_type: "branch".into(),
            head_id: None,
            capacity: None,
            room_number: None,
            floor: None,
            building: None,
            settings: None,
            local_policies: None,
            data_isolation: "shared".into(),
            clearing_account_id: None,
            children_count: 0,
            descendant_count: 0,
            sort_order: None,
            is_active: true,
            created_by: Some(user_id),
            updated_by: Some(user_id),
            created_at: now,
            updated_at: now,
        };
        OrgUnitRepository::save(&repo, &ctx, &root).await.unwrap();
        let child_id = Uuid::new_v4();
        let child = DomainOrgUnit {
            id: child_id,
            parent_id: Some(root_id),
            path: DomainOrgUnit::child_path(&root.path, child_id),
            depth: 1,
            name: "Child".into(),
            ..root.clone()
        };
        OrgUnitRepository::save(&repo, &ctx, &child).await.unwrap();
        assert_eq!(
            OrgUnitRepository::find_descendants(&repo, org_id, &root.path)
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            OrgUnitEntity::find_by_id(root_id)
                .one(&repo.db)
                .await
                .unwrap()
                .unwrap()
                .created_by,
            Some(user_id)
        );
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .count(&repo.db)
                .await
                .unwrap(),
            2
        );
        assert!(
            OrgUnitRepository::delete(&repo, &ctx, root_id)
                .await
                .is_err()
        );
        let foreign_ctx = RequestContext {
            tenant_id: Uuid::new_v4(),
            ..ctx.clone()
        };
        assert!(
            OrgUnitRepository::save(&repo, &foreign_ctx, &root)
                .await
                .is_err()
        );
        assert!(
            OrgUnitRepository::delete(&repo, &foreign_ctx, child_id)
                .await
                .is_err()
        );
        repo.db
            .execute(sea_orm::Statement::from_string(
                backend,
                "DROP TABLE audit_events",
            ))
            .await
            .unwrap();
        assert!(
            OrgUnitRepository::delete(&repo, &ctx, child_id)
                .await
                .is_err()
        );
        assert!(
            OrgUnitRepository::find_by_id(&repo, child_id)
                .await
                .unwrap()
                .is_some()
        );
        let mut updated = root.clone();
        updated.name = "Changed".into();
        assert!(
            OrgUnitRepository::save(&repo, &ctx, &updated)
                .await
                .is_err()
        );
        assert_eq!(
            OrgUnitRepository::find_by_id(&repo, root_id)
                .await
                .unwrap()
                .unwrap()
                .name,
            "Root"
        );
    }

    #[test]
    fn legacy_slash_paths_keep_child_separators() {
        let id = Uuid::new_v4();
        assert_eq!(
            DomainOrgUnit::child_path("/MAIN/", id),
            format!("/MAIN/{id}/")
        );
    }
}
