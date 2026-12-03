use async_trait::async_trait;
use orbis_app::context::RequestContext;
use orbis_app::ports::repositories::OrganizationRepository;
use orbis_domain::entities::organization::Organization as DomainOrganization;
use orbis_domain::errors::DomainError;
use orbis_domain::events::DomainEvent;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set,
    TransactionTrait,
};
use uuid::Uuid;

use crate::models::organization::{self, Entity as OrganizationEntity};

pub struct OrgRepoImpl {
    pub db: DatabaseConnection,
}

fn map_org_model_to_domain(m: organization::Model) -> DomainOrganization {
    DomainOrganization {
        id: m.id,
        name: m.name,
        name_ar: m.name_ar,
        slug: m.slug,
        code: m.code,
        timezone: m.timezone,
        locale: m.locale,
        date_format: m.date_format,
        format_locale: m.format_locale,
        time_format: m.time_format,
        is_hijri_enabled: m.is_hijri_enabled,
        base_currency_code: m.base_currency_code,
        settings: m.settings,
        features: m.features,
        logo: m.logo,
        favicon: m.favicon,
        primary_color: m.primary_color,
        is_active: m.is_active,
        is_verified: m.is_verified,
        is_deleted: m.is_deleted,
        deleted_at: m.deleted_at,
        deleted_by: m.deleted_by,
        current_period_id: m.current_period_id.map(|u| u.to_string()),
        institution_type: m.institution_type,
        metadata: m.metadata,
        created_by: m.created_by,
        updated_by: m.updated_by,
        version: m.version,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

#[async_trait]
impl OrganizationRepository for OrgRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainOrganization>, DomainError> {
        let model = OrganizationEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(model.map(map_org_model_to_domain))
    }

    async fn find_by_slug(&self, slug: &str) -> Result<Option<DomainOrganization>, DomainError> {
        let model = OrganizationEntity::find()
            .filter(organization::Column::Slug.eq(slug))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(model.map(map_org_model_to_domain))
    }

    async fn find_first(&self) -> Result<Option<DomainOrganization>, DomainError> {
        let model = OrganizationEntity::find()
            .filter(organization::Column::IsDeleted.eq(false))
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(model.map(map_org_model_to_domain))
    }

    async fn list_all(&self) -> Result<Vec<DomainOrganization>, DomainError> {
        let models = OrganizationEntity::find()
            .filter(organization::Column::IsDeleted.eq(false))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        Ok(models.into_iter().map(map_org_model_to_domain).collect())
    }

    async fn save(
        &self,
        ctx: &RequestContext,
        org: &DomainOrganization,
    ) -> Result<(), DomainError> {
        if org.id != ctx.tenant_id {
            return Err(DomainError::NotFound("Organization not found".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let active_model = organization::ActiveModel {
            id: Set(org.id),
            name: Set(org.name.clone()),
            name_ar: Set(org.name_ar.clone()),
            slug: Set(org.slug.clone()),
            code: Set(org.code.clone()),
            timezone: Set(org.timezone.clone()),
            locale: Set(org.locale.clone()),
            date_format: Set(org.date_format.clone()),
            format_locale: Set(org.format_locale.clone()),
            time_format: Set(org.time_format.clone()),
            is_hijri_enabled: Set(org.is_hijri_enabled),
            base_currency_code: Set(org.base_currency_code.clone()),
            settings: Set(org.settings.clone()),
            features: Set(org.features.clone()),
            logo: Set(org.logo.clone()),
            favicon: Set(org.favicon.clone()),
            primary_color: Set(org.primary_color.clone()),
            is_active: Set(org.is_active),
            is_verified: Set(org.is_verified),
            is_deleted: Set(org.is_deleted),
            deleted_at: Set(org.deleted_at),
            deleted_by: Set(org.deleted_by),
            current_period_id: Set(org
                .current_period_id
                .as_deref()
                .and_then(|s| Uuid::parse_str(s).ok())),
            institution_type: Set(org.institution_type.clone()),
            metadata: Set(org.metadata.clone()),
            created_by: Set(org.created_by),
            updated_by: Set(org.updated_by),
            version: Set(org.version),
            created_at: Set(org.created_at),
            updated_at: Set(org.updated_at),
            ..Default::default()
        };

        let existing = OrganizationEntity::find_by_id(org.id)
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let event = if existing.is_some() {
            active_model
                .update(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::OrganizationUpdated {
                org_id: org.id,
                timestamp: org.updated_at,
            }
        } else {
            active_model
                .insert(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::OrganizationCreated {
                org_id: org.id,
                name: org.name.clone(),
                timestamp: org.created_at,
            }
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            org.id,
            "organization",
            Some(org.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::{ConnectionTrait, Database, PaginatorTrait, Schema};

    #[tokio::test]
    async fn organization_and_audit_commit_together() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        for table in [
            schema
                .create_table_from_entity(OrganizationEntity)
                .to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .to_owned(),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        let repo = OrgRepoImpl { db };
        let mut org = DomainOrganization::new(
            "Institution".into(),
            "institution".into(),
            "UTC".into(),
            "en".into(),
        )
        .unwrap();
        let ctx = RequestContext {
            tenant_id: org.id,
            actor: orbis_domain::iam::actor::Actor::System,
            request_id: "organization-audit-test".into(),
            source: orbis_app::context::ActionSource::System,
            org_unit_path: None,
        };
        OrganizationRepository::save(&repo, &ctx, &org)
            .await
            .unwrap();
        org.name = "Updated".into();
        OrganizationRepository::save(&repo, &ctx, &org)
            .await
            .unwrap();
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .count(&repo.db)
                .await
                .unwrap(),
            2
        );
        let foreign_ctx = RequestContext {
            tenant_id: Uuid::new_v4(),
            ..ctx.clone()
        };
        assert!(
            OrganizationRepository::save(&repo, &foreign_ctx, &org)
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
        org.name = "Failed update".into();
        assert!(
            OrganizationRepository::save(&repo, &ctx, &org)
                .await
                .is_err()
        );
        assert_eq!(
            OrganizationRepository::find_by_id(&repo, org.id)
                .await
                .unwrap()
                .unwrap()
                .name,
            "Updated"
        );
        let another = DomainOrganization::new(
            "Another".into(),
            "another".into(),
            "UTC".into(),
            "en".into(),
        )
        .unwrap();
        let another_ctx = RequestContext {
            tenant_id: another.id,
            ..ctx
        };
        assert!(
            OrganizationRepository::save(&repo, &another_ctx, &another)
                .await
                .is_err()
        );
        assert!(
            OrganizationRepository::find_by_id(&repo, another.id)
                .await
                .unwrap()
                .is_none()
        );
    }
}
