use async_trait::async_trait;
use orbis_domain::entities::ministry_sync::{
    GradeSyncRecord, MinistryOfficeConfig, MinistryOfficeEntry, MinistrySyncBatch,
    MinistrySyncPayload, SyncBatchStatus,
};
use orbis_domain::errors::DomainError;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct RemoteSyncResult {
    pub remote_batch_id: String,
    pub status: SyncBatchStatus,
    pub office_feedback: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ApprovedGradesSnapshotData {
    pub period_name: String,
    pub academic_year_name: Option<String>,
    pub approved_grades: Vec<GradeSyncRecord>,
    pub unapproved_count: usize,
}

#[async_trait]
pub trait MinistrySyncRepository: Send + Sync {
    async fn list_offices(&self, country_code: Option<&str>) -> Vec<MinistryOfficeEntry>;
    async fn find_office(&self, code: &str) -> Option<MinistryOfficeEntry>;

    async fn get_config(&self, org_id: Uuid) -> Result<Option<MinistryOfficeConfig>, DomainError>;
    async fn save_config(&self, config: &MinistryOfficeConfig) -> Result<(), DomainError>;

    async fn list_batches(&self, org_id: Uuid) -> Result<Vec<MinistrySyncBatch>, DomainError>;
    async fn find_batch(
        &self,
        org_id: Uuid,
        batch_id: Uuid,
    ) -> Result<Option<MinistrySyncBatch>, DomainError>;
    async fn save_batch(&self, batch: &MinistrySyncBatch) -> Result<(), DomainError>;

    async fn collect_period_grades(
        &self,
        org_id: Uuid,
        period_id: Uuid,
    ) -> Result<ApprovedGradesSnapshotData, DomainError>;
}

#[async_trait]
pub trait MinistrySyncTransport: Send + Sync {
    async fn test_connection(
        &self,
        api_url: &str,
        school_code: &str,
        sync_secret: &str,
    ) -> Result<String, DomainError>;

    async fn send_batch(
        &self,
        api_url: &str,
        school_code: &str,
        sync_secret: &str,
        payload: &MinistrySyncPayload,
    ) -> Result<RemoteSyncResult, DomainError>;

    async fn fetch_batch_status(
        &self,
        api_url: &str,
        school_code: &str,
        sync_secret: &str,
        remote_batch_id: &str,
    ) -> Result<RemoteSyncResult, DomainError>;

    fn build_offline_bundle(
        &self,
        school_code: &str,
        sync_secret: &str,
        payload: &MinistrySyncPayload,
    ) -> Result<Vec<u8>, DomainError>;
}
