use async_trait::async_trait;
use chrono::Utc;
use orbis_app::context::RequestContext;
use orbis_app::ports::repositories::DocumentRepository;
use orbis_domain::entities::document::Document as DomainDocument;
use orbis_domain::entities::storage::is_tenant_storage_key;
use orbis_domain::errors::DomainError;
use orbis_domain::events::DomainEvent;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set,
    TransactionTrait,
};
use uuid::Uuid;

use crate::models::document::{self, Entity as DocumentEntity};
use crate::models::jobs;
use crate::repositories::job_persistence::{NewJob, insert_job};

pub struct DocumentRepoImpl {
    pub db: DatabaseConnection,
}

fn map_document_model_to_domain(m: document::Model) -> DomainDocument {
    DomainDocument {
        id: m.id,
        org_id: m.org_id,
        org_unit_id: m.org_unit_id,
        folder_id: m.folder_id,
        uploaded_by: m.uploaded_by,
        entity_type: m.entity_type,
        entity_id: m.entity_id,
        name: m.name,
        description: m.description,
        category: m.category,
        asset_type: m.asset_type,
        calendar_id: m.calendar_id,
        term_id: m.period_id,
        tags: m.tags,
        visibility: m.visibility,
        file_size_bytes: m.file_size_bytes,
        mime_type: m.mime_type,
        extension: m.extension,
        checksum_sha256: m.checksum_sha256,
        storage_provider: m.storage_provider,
        file_path: m.file_path,
        storage_key: m.storage_key,
        url: m.url,
        thumbnail_path: m.thumbnail_path,
        preview_path: m.preview_path,
        is_archived: m.is_archived,
        archived_at: m.archived_at.map(|d| d.into()),
        archived_by: m.archived_by,
        archive_reason: m.archive_reason,
        is_legal_hold: m.is_legal_hold,
        deleted_at: m.deleted_at.map(|d| d.into()),
        deleted_by: m.deleted_by,
        created_at: m.created_at.into(),
        updated_at: m.updated_at.into(),
    }
}

#[async_trait]
impl DocumentRepository for DocumentRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainDocument>, DomainError> {
        let model = DocumentEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(map_document_model_to_domain))
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DomainDocument>, DomainError> {
        let models = DocumentEntity::find()
            .filter(document::Column::OrgId.eq(org_id))
            .filter(document::Column::DeletedAt.is_null())
            .filter(document::Column::IsArchived.eq(false))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_document_model_to_domain)
            .collect())
    }

    async fn find_by_entity(
        &self,
        org_id: Uuid,
        entity_type: &str,
        entity_id: Uuid,
    ) -> Result<Vec<DomainDocument>, DomainError> {
        let models = DocumentEntity::find()
            .filter(document::Column::OrgId.eq(org_id))
            .filter(document::Column::EntityType.eq(entity_type))
            .filter(document::Column::EntityId.eq(entity_id))
            .filter(document::Column::DeletedAt.is_null())
            .filter(document::Column::IsArchived.eq(false))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_document_model_to_domain)
            .collect())
    }

    async fn find_by_folder(
        &self,
        org_id: Uuid,
        folder_id: Uuid,
    ) -> Result<Vec<DomainDocument>, DomainError> {
        let models = DocumentEntity::find()
            .filter(document::Column::OrgId.eq(org_id))
            .filter(document::Column::FolderId.eq(Some(folder_id)))
            .filter(document::Column::DeletedAt.is_null())
            .filter(document::Column::IsArchived.eq(false))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_document_model_to_domain)
            .collect())
    }

    async fn find_by_curriculum(
        &self,
        org_id: Uuid,
        calendar_id: Option<Uuid>,
        term_id: Option<Uuid>,
    ) -> Result<Vec<DomainDocument>, DomainError> {
        let mut query = DocumentEntity::find()
            .filter(document::Column::OrgId.eq(org_id))
            .filter(document::Column::Category.eq("curriculum"))
            .filter(document::Column::DeletedAt.is_null())
            .filter(document::Column::IsArchived.eq(false));

        if let Some(ay) = calendar_id {
            query = query.filter(document::Column::CalendarId.eq(Some(ay)));
        }
        if let Some(t) = term_id {
            query = query.filter(document::Column::PeriodId.eq(Some(t)));
        }

        let models = query
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_document_model_to_domain)
            .collect())
    }

    async fn find_archived(&self, org_id: Uuid) -> Result<Vec<DomainDocument>, DomainError> {
        let models = DocumentEntity::find()
            .filter(document::Column::OrgId.eq(org_id))
            .filter(document::Column::DeletedAt.is_null())
            .filter(document::Column::IsArchived.eq(true))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_document_model_to_domain)
            .collect())
    }

    async fn find_trash(&self, org_id: Uuid) -> Result<Vec<DomainDocument>, DomainError> {
        let models = DocumentEntity::find()
            .filter(document::Column::OrgId.eq(org_id))
            .filter(document::Column::DeletedAt.is_not_null())
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models
            .into_iter()
            .map(map_document_model_to_domain)
            .collect())
    }

    async fn save(
        &self,
        ctx: &RequestContext,
        document: &DomainDocument,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != document.org_id {
            return Err(DomainError::NotFound("Document not found".into()));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let active = document::ActiveModel {
            id: Set(document.id),
            org_id: Set(document.org_id),
            org_unit_id: Set(document.org_unit_id),
            folder_id: Set(document.folder_id),
            uploaded_by: Set(document.uploaded_by),
            entity_type: Set(document.entity_type.clone()),
            entity_id: Set(document.entity_id),
            name: Set(document.name.clone()),
            description: Set(document.description.clone()),
            category: Set(document.category.clone()),
            asset_type: Set(document.asset_type.clone()),
            calendar_id: Set(document.calendar_id),
            period_id: Set(document.term_id),
            tags: Set(document.tags.clone()),
            visibility: Set(document.visibility.clone()),
            file_size_bytes: Set(document.file_size_bytes),
            mime_type: Set(document.mime_type.clone()),
            extension: Set(document.extension.clone()),
            checksum_sha256: Set(document.checksum_sha256.clone()),
            storage_provider: Set(document.storage_provider.clone()),
            file_path: Set(document.file_path.clone()),
            storage_key: Set(document.storage_key.clone()),
            url: Set(document.url.clone()),
            thumbnail_path: Set(document.thumbnail_path.clone()),
            preview_path: Set(document.preview_path.clone()),
            is_archived: Set(document.is_archived),
            archived_at: Set(document.archived_at.map(|d| d.into())),
            archived_by: Set(document.archived_by),
            archive_reason: Set(document.archive_reason.clone()),
            is_legal_hold: Set(document.is_legal_hold),
            deleted_at: Set(document.deleted_at.map(|d| d.into())),
            deleted_by: Set(document.deleted_by),
            created_at: Set(document.created_at.into()),
            updated_at: Set(document.updated_at.into()),
        };

        let existing = DocumentEntity::find_by_id(document.id)
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if existing
            .as_ref()
            .is_some_and(|row| row.org_id != ctx.tenant_id)
        {
            return Err(DomainError::NotFound("Document not found".into()));
        }
        if existing
            .as_ref()
            .is_some_and(|row| row.deleted_at.is_some())
        {
            return Err(DomainError::BusinessRule(
                "Restore the document before updating it".into(),
            ));
        }
        let event = if let Some(previous) = existing {
            active
                .update(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            if document.is_archived && !previous.is_archived {
                DomainEvent::DocumentArchived {
                    document_id: document.id,
                    org_id: document.org_id,
                    reason: document.archive_reason.clone(),
                    timestamp: document.updated_at,
                }
            } else {
                DomainEvent::DocumentUpdated {
                    document_id: document.id,
                    org_id: document.org_id,
                    timestamp: document.updated_at,
                }
            }
        } else {
            active
                .insert(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::DocumentUploaded {
                document_id: document.id,
                entity_type: document.entity_type.clone(),
                entity_id: document.entity_id,
                timestamp: document.created_at,
            }
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            document.org_id,
            "document",
            Some(document.id),
            document.org_unit_id,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn soft_delete(
        &self,
        ctx: &RequestContext,
        id: Uuid,
        deleted_by: Option<Uuid>,
    ) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let doc = DocumentEntity::find_by_id(id)
            .filter(document::Column::OrgId.eq(ctx.tenant_id))
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Document not found".into()))?;

        if doc.is_legal_hold {
            return Err(DomainError::BusinessRule(
                "Cannot delete a document with active legal hold".to_string(),
            ));
        }

        if doc.deleted_at.is_some() {
            return Ok(());
        }
        let org_unit_id = doc.org_unit_id;
        let now = Utc::now();
        let mut active: document::ActiveModel = doc.into();
        active.deleted_at = Set(Some(now.into()));
        active.deleted_by = Set(deleted_by);
        active.updated_at = Set(now.into());
        active
            .update(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::DocumentDeleted {
                document_id: id,
                timestamp: now,
            },
            ctx.tenant_id,
            "document",
            Some(id),
            org_unit_id,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn restore(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let doc = DocumentEntity::find_by_id(id)
            .filter(document::Column::OrgId.eq(ctx.tenant_id))
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Document not found".into()))?;

        if doc.deleted_at.is_none() && !doc.is_archived {
            return Ok(());
        }
        let org_unit_id = doc.org_unit_id;
        let now = Utc::now();
        let mut active: document::ActiveModel = doc.into();
        active.deleted_at = Set(None);
        active.deleted_by = Set(None);
        active.is_archived = Set(false);
        active.archived_at = Set(None);
        active.archived_by = Set(None);
        active.archive_reason = Set(None);
        active.updated_at = Set(now.into());
        active
            .update(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::DocumentRestored {
                document_id: id,
                org_id: ctx.tenant_id,
                timestamp: now,
            },
            ctx.tenant_id,
            "document",
            Some(id),
            org_unit_id,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn purge(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let doc = DocumentEntity::find_by_id(id)
            .filter(document::Column::OrgId.eq(ctx.tenant_id))
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Document not found".into()))?;

        if doc.is_legal_hold {
            return Err(DomainError::BusinessRule(
                "Cannot purge a document with active legal hold".to_string(),
            ));
        }

        let storage_key = doc
            .storage_key
            .as_deref()
            .or(Some(doc.file_path.as_str()))
            .filter(|key| !key.trim().is_empty());
        if let Some(key) = storage_key {
            if !is_tenant_storage_key(ctx.tenant_id, key) {
                return Err(DomainError::BusinessRule(
                    "Document has an unsafe storage key and requires reconciliation before purge"
                        .into(),
                ));
            }
        }
        DocumentEntity::delete_by_id(id)
            .exec(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::DocumentPurged {
                document_id: id,
                org_id: ctx.tenant_id,
                timestamp: Utc::now(),
            },
            ctx.tenant_id,
            "document",
            Some(id),
            doc.org_unit_id,
        )
        .await?;
        if let Some(key) = storage_key {
            let now = Utc::now();
            insert_job(
                &txn,
                NewJob {
                    id: Uuid::new_v4(),
                    org_id: ctx.tenant_id,
                    job_type: jobs::STORAGE_DELETE_JOB_TYPE.into(),
                    status: "pending".into(),
                    payload: serde_json::json!({
                        "document_id": id,
                        "storage_provider": doc.storage_provider.clone(),
                        "storage_key": key,
                    }),
                    result: serde_json::json!({}),
                    progress: 0,
                    attempts: 0,
                    max_attempts: 5,
                    requested_by: ctx.user_id(),
                    idempotency_key: Some(format!("document-purge:{id}")),
                    scheduled_at: None,
                    started_at: None,
                    heartbeat_at: None,
                    completed_at: None,
                    error_message: None,
                    created_at: now,
                    updated_at: now,
                },
            )
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        }
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }
}

use crate::models::document_requirement::{self as doc_req_model, Entity as DocRequirementEntity};
use orbis_app::ports::repositories::DocumentRequirementRepository;
use orbis_domain::entities::document_requirement::DocumentRequirement as DomainDocRequirement;

pub struct DocumentRequirementRepoImpl {
    pub db: DatabaseConnection,
}

impl DocumentRequirementRepoImpl {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }
}

#[async_trait]
impl DocumentRequirementRepository for DocumentRequirementRepoImpl {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<DomainDocRequirement>, DomainError> {
        let model = DocRequirementEntity::find_by_id(id)
            .one(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(model.map(|m| m.into()))
    }

    async fn find_by_org(&self, org_id: Uuid) -> Result<Vec<DomainDocRequirement>, DomainError> {
        let models = DocRequirementEntity::find()
            .filter(doc_req_model::Column::OrgId.eq(org_id))
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(|m| m.into()).collect())
    }

    async fn find_by_target(
        &self,
        org_id: Uuid,
        target_type: &str,
        target_id: Option<Uuid>,
    ) -> Result<Vec<DomainDocRequirement>, DomainError> {
        let mut query = DocRequirementEntity::find()
            .filter(doc_req_model::Column::OrgId.eq(org_id))
            .filter(doc_req_model::Column::TargetType.eq(target_type));

        if let Some(tid) = target_id {
            query = query.filter(doc_req_model::Column::TargetId.eq(tid));
        }

        let models = query
            .all(&self.db)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(models.into_iter().map(|m| m.into()).collect())
    }

    async fn save(
        &self,
        ctx: &RequestContext,
        req: &DomainDocRequirement,
    ) -> Result<(), DomainError> {
        if ctx.tenant_id != req.org_id {
            return Err(DomainError::NotFound(
                "Document requirement not found".into(),
            ));
        }
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let active: doc_req_model::ActiveModel = req.into();
        let exists = DocRequirementEntity::find_by_id(req.id)
            .one(&txn)
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        if exists
            .as_ref()
            .is_some_and(|record| record.org_id != ctx.tenant_id)
        {
            return Err(DomainError::NotFound(
                "Document requirement not found".into(),
            ));
        }
        let event = if exists.is_some() {
            active
                .update(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::DocumentRequirementUpdated {
                requirement_id: req.id,
                org_id: req.org_id,
                timestamp: req.updated_at,
            }
        } else {
            active
                .insert(&txn)
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
            DomainEvent::DocumentRequirementCreated {
                requirement_id: req.id,
                org_id: req.org_id,
                code: req.code.clone(),
                timestamp: req.created_at,
            }
        };
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &event,
            req.org_id,
            "document_requirement",
            Some(req.id),
            None,
        )
        .await?;
        txn.commit()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))
    }

    async fn delete(&self, ctx: &RequestContext, id: Uuid) -> Result<(), DomainError> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        let req = DocRequirementEntity::find_by_id(id)
            .filter(doc_req_model::Column::OrgId.eq(ctx.tenant_id))
            .one(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?
            .ok_or_else(|| DomainError::NotFound("Document requirement not found".into()))?;
        DocRequirementEntity::delete_by_id(id)
            .exec(&txn)
            .await
            .map_err(|error| DomainError::Internal(error.to_string()))?;
        super::domain_event_persistence::insert_event(
            &txn,
            ctx,
            &DomainEvent::DocumentRequirementDeleted {
                requirement_id: id,
                org_id: req.org_id,
                timestamp: Utc::now(),
            },
            req.org_id,
            "document_requirement",
            Some(id),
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
    use orbis_domain::entities::document_requirement::{DocumentCondition, RequirementTargetType};
    use orbis_domain::iam::actor::Actor;
    use sea_orm::{ConnectionTrait, Database, Schema};

    fn test_document(org_id: Uuid) -> DomainDocument {
        let now = Utc::now();
        DomainDocument {
            id: Uuid::new_v4(),
            org_id,
            org_unit_id: None,
            folder_id: None,
            uploaded_by: None,
            entity_type: Some("student".into()),
            entity_id: Some(Uuid::new_v4()),
            name: "Proof".into(),
            description: None,
            category: "identity".into(),
            asset_type: "file".into(),
            calendar_id: None,
            term_id: None,
            tags: None,
            visibility: "internal".into(),
            file_size_bytes: Some(5),
            mime_type: Some("application/pdf".into()),
            extension: Some("pdf".into()),
            checksum_sha256: None,
            storage_provider: "local".into(),
            file_path: format!("org_{org_id}/proof.pdf"),
            storage_key: Some(format!("org_{org_id}/proof.pdf")),
            url: None,
            thumbnail_path: None,
            preview_path: None,
            is_archived: false,
            archived_at: None,
            archived_by: None,
            archive_reason: None,
            is_legal_hold: false,
            deleted_at: None,
            deleted_by: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[tokio::test]
    async fn document_and_audit_commit_together() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        db.execute(sea_orm::Statement::from_string(
            backend,
            "CREATE TABLE organizations (id TEXT PRIMARY KEY)",
        ))
        .await
        .unwrap();
        for table in [
            schema.create_table_from_entity(DocumentEntity).to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .to_owned(),
            schema
                .create_table_from_entity(crate::models::jobs::Entity)
                .to_owned(),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        let repo = DocumentRepoImpl { db };
        let org_id = Uuid::new_v4();
        repo.db
            .execute(sea_orm::Statement::from_sql_and_values(
                backend,
                "INSERT INTO organizations (id) VALUES (?)",
                [org_id.into()],
            ))
            .await
            .unwrap();
        let ctx = RequestContext {
            tenant_id: org_id,
            actor: Actor::System,
            request_id: "document-audit".into(),
            source: ActionSource::System,
            org_unit_path: None,
        };
        let mut doc = test_document(org_id);
        repo.save(&ctx, &doc).await.unwrap();
        let foreign = RequestContext {
            tenant_id: Uuid::new_v4(),
            ..ctx.clone()
        };
        assert!(repo.save(&foreign, &doc).await.is_err());
        assert!(repo.purge(&foreign, doc.id).await.is_err());
        doc.is_archived = true;
        doc.archive_reason = Some("Completed".into());
        doc.updated_at = Utc::now();
        repo.save(&ctx, &doc).await.unwrap();
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .all(&repo.db)
                .await
                .unwrap()
                .len(),
            2
        );
        let other = test_document(org_id);
        repo.save(&ctx, &other).await.unwrap();
        repo.purge(&ctx, other.id).await.unwrap();
        assert!(repo.find_by_id(other.id).await.unwrap().is_none());
        let jobs = crate::models::jobs::Entity::find()
            .all(&repo.db)
            .await
            .unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(
            jobs[0].job_type,
            crate::models::jobs::STORAGE_DELETE_JOB_TYPE
        );
        assert_eq!(jobs[0].org_id, org_id);
        assert_eq!(
            jobs[0].payload["storage_key"],
            format!("org_{org_id}/proof.pdf")
        );
        let mut unsafe_doc = test_document(org_id);
        unsafe_doc.storage_key = Some(format!("org_{}/other.pdf", foreign.tenant_id));
        repo.save(&ctx, &unsafe_doc).await.unwrap();
        assert!(repo.purge(&ctx, unsafe_doc.id).await.is_err());
        assert!(repo.find_by_id(unsafe_doc.id).await.unwrap().is_some());
        assert_eq!(
            crate::models::jobs::Entity::find()
                .all(&repo.db)
                .await
                .unwrap()
                .len(),
            1
        );
        repo.db
            .execute(sea_orm::Statement::from_string(
                backend,
                "DROP TABLE audit_events",
            ))
            .await
            .unwrap();
        assert!(repo.restore(&ctx, doc.id).await.is_err());
        assert!(repo.find_by_id(doc.id).await.unwrap().unwrap().is_archived);
        assert!(repo.purge(&ctx, doc.id).await.is_err());
        assert!(repo.find_by_id(doc.id).await.unwrap().is_some());
    }

    #[tokio::test]
    async fn requirement_and_audit_commit_together() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let backend = db.get_database_backend();
        let schema = Schema::new(backend);
        for table in [
            schema
                .create_table_from_entity(DocRequirementEntity)
                .to_owned(),
            schema
                .create_table_from_entity(crate::models::audit_event::Entity)
                .to_owned(),
        ] {
            db.execute(backend.build(&table)).await.unwrap();
        }
        let repo = DocumentRequirementRepoImpl { db };
        let org_id = Uuid::new_v4();
        let ctx = RequestContext {
            tenant_id: org_id,
            actor: Actor::System,
            request_id: "document-requirement-audit".into(),
            source: ActionSource::System,
            org_unit_path: None,
        };
        let mut req = DomainDocRequirement::new(
            org_id,
            RequirementTargetType::Global,
            None,
            "IDENTITY".into(),
            "هوية".into(),
            "Identity".into(),
            true,
            true,
            DocumentCondition::AllStudents,
        );
        repo.save(&ctx, &req).await.unwrap();
        req.name_en = "Identity proof".into();
        repo.save(&ctx, &req).await.unwrap();
        assert_eq!(
            crate::models::audit_event::Entity::find()
                .all(&repo.db)
                .await
                .unwrap()
                .len(),
            2
        );
        let foreign = RequestContext {
            tenant_id: Uuid::new_v4(),
            ..ctx.clone()
        };
        assert!(repo.save(&foreign, &req).await.is_err());
        assert!(repo.delete(&foreign, req.id).await.is_err());
        repo.db
            .execute(sea_orm::Statement::from_string(
                backend,
                "DROP TABLE audit_events",
            ))
            .await
            .unwrap();
        req.name_en = "Failed update".into();
        assert!(repo.save(&ctx, &req).await.is_err());
        assert_eq!(
            repo.find_by_id(req.id).await.unwrap().unwrap().name_en,
            "Identity proof"
        );
        assert!(repo.delete(&ctx, req.id).await.is_err());
        assert!(repo.find_by_id(req.id).await.unwrap().is_some());
    }
}
