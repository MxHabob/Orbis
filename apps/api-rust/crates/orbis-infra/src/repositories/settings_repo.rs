//! Infrastructure implementation of SettingsRepository.

use async_trait::async_trait;
use orbis_app::context::RequestContext;
use orbis_app::ports::repositories::SettingsRepository;
use orbis_domain::entities::settings::OrganizationSettings;
use orbis_domain::errors::DomainError;
use orbis_domain::events::DomainEvent;
use sea_orm::{ActiveModelTrait, DatabaseConnection, EntityTrait, Set, TransactionTrait};
use uuid::Uuid;

use crate::models::organization;

pub struct SettingsRepoImpl {
    pub db: DatabaseConnection,
}

pub(crate) async fn load_settings(
    db: &DatabaseConnection,
    org_id: Uuid,
) -> Result<OrganizationSettings, DomainError> {
    let org = organization::Entity::find_by_id(org_id)
        .one(db)
        .await
        .map_err(|error| DomainError::Internal(error.to_string()))?
        .ok_or_else(|| DomainError::NotFound("Organization not found".into()))?;
    let mut settings: OrganizationSettings = match org.settings {
        Some(settings) => serde_json::from_value(settings).map_err(|error| {
            DomainError::Internal(format!(
                "Organization settings are invalid for {org_id}: {error}"
            ))
        }),
        None => Ok(OrganizationSettings::default()),
    }?;
    if let Some(base_currency_code) = org.base_currency_code {
        settings.finance.currency = base_currency_code;
    }
    Ok(settings)
}

#[async_trait]
impl SettingsRepository for SettingsRepoImpl {
    async fn get_settings(&self, org_id: Uuid) -> Result<OrganizationSettings, DomainError> {
        load_settings(&self.db, org_id).await
    }

    async fn save_settings(
        &self,
        ctx: &RequestContext,
        org_id: Uuid,
        settings: &OrganizationSettings,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != org_id {
            return Err(DomainError::NotFound("Organization not found".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let org = organization::Entity::find_by_id(org_id)
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Organization not found".into()))?;
        if let Some(base_currency_code) = org.base_currency_code.as_deref()
            && !settings
                .finance
                .currency
                .eq_ignore_ascii_case(base_currency_code)
        {
            return Err(DomainError::Validation(
                "Finance currency differs from organization base currency".into(),
            ));
        }

        let json_val = serde_json::to_value(settings)
            .map_err(|e| DomainError::Internal(format!("Failed to serialize settings: {}", e)))?;

        let now = chrono::Utc::now();
        let mut active: organization::ActiveModel = org.into();
        active.settings = Set(Some(json_val));
        active.updated_at = Set(now);
        active
            .update(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::OrganizationSettingsUpdated {
                org_id,
                timestamp: now,
            },
            org_id,
            "organization",
            Some(org_id),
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
    use orbis_app::context::ActionSource;
    use orbis_domain::iam::actor::Actor;
    use sea_orm::{ConnectionTrait, Database, Schema};

    #[tokio::test]
    async fn settings_and_audit_commit_together() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        for table in [
            schema
                .create_table_from_entity(organization::Entity)
                .to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .to_owned(),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        let mut org = orbis_domain::entities::organization::Organization::new(
            "Institution".into(),
            "institution".into(),
            "UTC".into(),
            "en".into(),
        )
        .unwrap();
        org.base_currency_code = Some("USD".into());
        let ctx = RequestContext {
            tenant_id: org.id,
            actor: Actor::System,
            request_id: "settings-audit-test".into(),
            source: ActionSource::System,
            org_unit_path: None,
        };
        orbis_app::ports::repositories::OrganizationRepository::save(
            &super::super::org_repo::OrgRepoImpl { db: db.clone() },
            &ctx,
            &org,
        )
        .await
        .unwrap();
        let repo = SettingsRepoImpl { db };
        let mut settings = OrganizationSettings::default();
        settings.finance.currency = "USD".into();
        settings.finance.invoice_due_days = 21;
        SettingsRepository::save_settings(&repo, &ctx, org.id, &settings)
            .await
            .unwrap();
        assert_eq!(
            SettingsRepository::get_settings(&repo, org.id)
                .await
                .unwrap()
                .finance
                .invoice_due_days,
            21
        );
        assert!(
            SettingsRepository::save_settings(
                &repo,
                &RequestContext {
                    tenant_id: Uuid::new_v4(),
                    ..ctx.clone()
                },
                org.id,
                &settings,
            )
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
        settings.finance.invoice_due_days = 40;
        assert!(
            SettingsRepository::save_settings(&repo, &ctx, org.id, &settings)
                .await
                .is_err()
        );
        assert_eq!(
            SettingsRepository::get_settings(&repo, org.id)
                .await
                .unwrap()
                .finance
                .invoice_due_days,
            21
        );
    }
}
