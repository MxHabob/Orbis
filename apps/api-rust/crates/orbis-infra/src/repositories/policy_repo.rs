use async_trait::async_trait;
use orbis_app::ports::repositories::PolicyRepository;
use orbis_domain::entities::settings::OrganizationSettings;
use orbis_domain::errors::DomainError;
use sea_orm::DatabaseConnection;
use uuid::Uuid;

use super::settings_repo::load_settings;

pub struct PgPolicyRepo {
    pub db: DatabaseConnection,
}

impl PgPolicyRepo {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }
}

#[async_trait]
impl PolicyRepository for PgPolicyRepo {
    async fn get_settings(&self, org_id: Uuid) -> Result<OrganizationSettings, DomainError> {
        load_settings(&self.db, org_id).await
    }
}
