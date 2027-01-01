use async_trait::async_trait;
use chrono::{DateTime, Utc};
use hmac::{Hmac, Mac};
use orbis_app::ports::ministry_sync::{
    ApprovedGradesSnapshotData, MinistrySyncRepository, MinistrySyncTransport, RemoteSyncResult,
};
use orbis_domain::entities::ministry_sync::{
    GradeSyncRecord, MinistryOfficeConfig, MinistryOfficeEntry, MinistrySyncBatch,
    MinistrySyncPayload, SyncBatchStatus, SyncTransportMode,
};
use orbis_domain::errors::DomainError;
use sea_orm::{ConnectionTrait, DatabaseConnection, Statement};
use sha2::Sha256;
use std::io::Write;
use uuid::Uuid;

use super::ministry_offices_catalog;

type HmacSha256 = Hmac<Sha256>;

fn sign_payload_hmac(secret: &str, payload_hash: &str) -> Result<String, DomainError> {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|e| DomainError::Internal(format!("Invalid HMAC key: {e}")))?;
    mac.update(payload_hash.as_bytes());
    Ok(hex::encode(mac.finalize().into_bytes()))
}

pub struct SeaMinistrySyncRepo {
    db: DatabaseConnection,
}

impl SeaMinistrySyncRepo {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }
}

#[async_trait]
impl MinistrySyncRepository for SeaMinistrySyncRepo {
    async fn list_offices(&self, country_code: Option<&str>) -> Vec<MinistryOfficeEntry> {
        ministry_offices_catalog::list_ministry_offices(country_code)
    }

    async fn find_office(&self, code: &str) -> Option<MinistryOfficeEntry> {
        ministry_offices_catalog::find_ministry_office(code)
    }

    async fn get_config(&self, org_id: Uuid) -> Result<Option<MinistryOfficeConfig>, DomainError> {
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT id, org_id, office_code, office_name, office_name_ar, api_url, school_code, sync_secret, auto_sync_enabled, last_tested_at, created_at, updated_at \
                 FROM ministry_office_configs WHERE org_id = $1 LIMIT 1",
                vec![org_id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to load ministry config: {e}")))?;

        let Some(r) = row else {
            return Ok(None);
        };
        Ok(Some(MinistryOfficeConfig {
            id: r
                .try_get("", "id")
                .map_err(|e| DomainError::Internal(e.to_string()))?,
            org_id: r
                .try_get("", "org_id")
                .map_err(|e| DomainError::Internal(e.to_string()))?,
            office_code: r.try_get("", "office_code").unwrap_or_default(),
            office_name: r.try_get("", "office_name").unwrap_or_default(),
            office_name_ar: r.try_get("", "office_name_ar").unwrap_or_default(),
            api_url: r.try_get("", "api_url").unwrap_or_default(),
            school_code: r.try_get("", "school_code").unwrap_or_default(),
            sync_secret: r.try_get("", "sync_secret").unwrap_or_default(),
            auto_sync_enabled: r
                .try_get::<bool>("", "auto_sync_enabled")
                .or_else(|_| r.try_get::<i32>("", "auto_sync_enabled").map(|v| v != 0))
                .unwrap_or(false),
            last_tested_at: r
                .try_get::<Option<DateTime<Utc>>>("", "last_tested_at")
                .ok()
                .flatten(),
            created_at: r
                .try_get::<DateTime<Utc>>("", "created_at")
                .unwrap_or_else(|_| Utc::now()),
            updated_at: r
                .try_get::<DateTime<Utc>>("", "updated_at")
                .unwrap_or_else(|_| Utc::now()),
        }))
    }

    async fn save_config(&self, config: &MinistryOfficeConfig) -> Result<(), DomainError> {
        let backend = self.db.get_database_backend();
        let existing = self
            .db
            .query_one(Statement::from_sql_and_values(
                backend,
                "SELECT id FROM ministry_office_configs WHERE org_id = $1",
                vec![config.org_id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        if existing.is_some() {
            self.db
                .execute(Statement::from_sql_and_values(
                    backend,
                    "UPDATE ministry_office_configs \
                     SET office_code = $2, office_name = $3, office_name_ar = $4, api_url = $5, school_code = $6, sync_secret = $7, auto_sync_enabled = $8, last_tested_at = $9, updated_at = $10 \
                     WHERE org_id = $1",
                    vec![
                        config.org_id.into(),
                        config.office_code.clone().into(),
                        config.office_name.clone().into(),
                        config.office_name_ar.clone().into(),
                        config.api_url.clone().into(),
                        config.school_code.clone().into(),
                        config.sync_secret.clone().into(),
                        config.auto_sync_enabled.into(),
                        config.last_tested_at.into(),
                        config.updated_at.into(),
                    ],
                ))
                .await
                .map_err(|e| DomainError::Internal(format!("Failed to update ministry config: {e}")))?;
        } else {
            self.db
                .execute(Statement::from_sql_and_values(
                    backend,
                    "INSERT INTO ministry_office_configs (id, org_id, office_code, office_name, office_name_ar, api_url, school_code, sync_secret, auto_sync_enabled, last_tested_at, created_at, updated_at) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
                    vec![
                        config.id.into(),
                        config.org_id.into(),
                        config.office_code.clone().into(),
                        config.office_name.clone().into(),
                        config.office_name_ar.clone().into(),
                        config.api_url.clone().into(),
                        config.school_code.clone().into(),
                        config.sync_secret.clone().into(),
                        config.auto_sync_enabled.into(),
                        config.last_tested_at.into(),
                        config.created_at.into(),
                        config.updated_at.into(),
                    ],
                ))
                .await
                .map_err(|e| DomainError::Internal(format!("Failed to insert ministry config: {e}")))?;
        }
        Ok(())
    }

    async fn list_batches(&self, org_id: Uuid) -> Result<Vec<MinistrySyncBatch>, DomainError> {
        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT id, org_id, period_id, period_name, office_code, office_name_ar, sync_type, transport_mode, status, records_count, reports_count, payload_hash, remote_batch_id, office_feedback, synced_by, synced_at, updated_at \
                 FROM ministry_sync_batches WHERE org_id = $1 ORDER BY synced_at DESC LIMIT 50",
                vec![org_id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to list sync batches: {e}")))?;

        Ok(rows
            .into_iter()
            .filter_map(|r| parse_batch_row(&r).ok())
            .collect())
    }

    async fn find_batch(
        &self,
        org_id: Uuid,
        batch_id: Uuid,
    ) -> Result<Option<MinistrySyncBatch>, DomainError> {
        let row = self
            .db
            .query_one(Statement::from_sql_and_values(
                self.db.get_database_backend(),
                "SELECT id, org_id, period_id, period_name, office_code, office_name_ar, sync_type, transport_mode, status, records_count, reports_count, payload_hash, remote_batch_id, office_feedback, synced_by, synced_at, updated_at \
                 FROM ministry_sync_batches WHERE org_id = $1 AND id = $2 LIMIT 1",
                vec![org_id.into(), batch_id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        row.map(|r| parse_batch_row(&r)).transpose()
    }

    async fn save_batch(&self, batch: &MinistrySyncBatch) -> Result<(), DomainError> {
        let backend = self.db.get_database_backend();
        let existing = self
            .db
            .query_one(Statement::from_sql_and_values(
                backend,
                "SELECT id FROM ministry_sync_batches WHERE id = $1",
                vec![batch.id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        if existing.is_some() {
            self.db
                .execute(Statement::from_sql_and_values(
                    backend,
                    "UPDATE ministry_sync_batches \
                     SET status = $2, remote_batch_id = $3, office_feedback = $4, updated_at = $5 \
                     WHERE id = $1",
                    vec![
                        batch.id.into(),
                        batch.status.as_str().into(),
                        batch.remote_batch_id.clone().into(),
                        batch.office_feedback.clone().into(),
                        batch.updated_at.into(),
                    ],
                ))
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
        } else {
            self.db
                .execute(Statement::from_sql_and_values(
                    backend,
                    "INSERT INTO ministry_sync_batches (id, org_id, period_id, period_name, office_code, office_name_ar, sync_type, transport_mode, status, records_count, reports_count, payload_hash, remote_batch_id, office_feedback, synced_by, synced_at, updated_at) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)",
                    vec![
                        batch.id.into(),
                        batch.org_id.into(),
                        batch.period_id.into(),
                        batch.period_name.clone().into(),
                        batch.office_code.clone().into(),
                        batch.office_name_ar.clone().into(),
                        batch.sync_type.clone().into(),
                        batch.transport_mode.as_str().into(),
                        batch.status.as_str().into(),
                        batch.records_count.into(),
                        batch.reports_count.into(),
                        batch.payload_hash.clone().into(),
                        batch.remote_batch_id.clone().into(),
                        batch.office_feedback.clone().into(),
                        batch.synced_by.into(),
                        batch.synced_at.into(),
                        batch.updated_at.into(),
                    ],
                ))
                .await
                .map_err(|e| DomainError::Internal(e.to_string()))?;
        }
        Ok(())
    }

    async fn collect_period_grades(
        &self,
        org_id: Uuid,
        period_id: Uuid,
    ) -> Result<ApprovedGradesSnapshotData, DomainError> {
        let backend = self.db.get_database_backend();
        let period_row = self
            .db
            .query_one(Statement::from_sql_and_values(
                backend,
                "SELECT COALESCE(NULLIF(trim(ap.name_ar), ''), ap.name, '') AS period_name, \
                        COALESCE(NULLIF(trim(ay.name_ar), ''), ay.name, '') AS year_name \
                 FROM academic_periods ap \
                 LEFT JOIN academic_periods ay ON ap.parent_id = ay.id \
                 WHERE ap.id = $1 AND ap.org_id = $2",
                vec![period_id.into(), org_id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let (period_name, academic_year_name) = match period_row {
            Some(r) => (
                r.try_get::<String>("", "period_name").unwrap_or_default(),
                r.try_get::<String>("", "year_name")
                    .ok()
                    .filter(|s| !s.is_empty()),
            ),
            None => return Err(DomainError::NotFound("Academic period not found".into())),
        };

        let rows = self
            .db
            .query_all(Statement::from_sql_and_values(
                backend,
                "SELECT rs.id AS snapshot_id, rs.learner_id, rs.result_type, rs.result_key, \
                        rs.policy_version, rs.revision, rs.state, rs.approved_at, rs.payload_json, \
                        COALESCE(st.student_number, '') AS student_number, \
                        COALESCE(p.national_id, '') AS national_id, \
                        COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name), ''), NULLIF(trim(p.middle_name), ''), NULLIF(trim(p.last_name), '')), ''), p.display_name, st.student_number, '') AS student_name, \
                        COALESCE(NULLIF(concat_ws(' ', NULLIF(trim(p.first_name_ar), ''), NULLIF(trim(p.middle_name_ar), ''), NULLIF(trim(p.last_name_ar), '')), ''), p.display_name, st.student_number, '') AS student_name_ar, \
                        COALESCE(NULLIF(trim(sub.name_ar), ''), sub.name, '') AS subject_name, \
                        COALESCE(NULLIF(trim(sec.name_ar), ''), sec.name, '') AS section_name, \
                        COALESCE(sec.level, '') AS grade_level \
                 FROM result_snapshots rs \
                 JOIN students st ON st.id = rs.learner_id AND st.org_id = rs.org_id \
                 LEFT JOIN persons p ON p.id = st.person_id \
                 LEFT JOIN subjects sub ON sub.id = rs.subject_id \
                 LEFT JOIN enrollments enr ON enr.student_id = st.id AND enr.org_id = rs.org_id AND enr.status = 'active' \
                 LEFT JOIN sections sec ON sec.id = enr.section_id \
                 WHERE rs.org_id = $1 AND rs.period_id = $2 \
                 ORDER BY sec.level, sec.name, student_name_ar, rs.result_key",
                vec![org_id.into(), period_id.into()],
            ))
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to query result snapshots: {e}")))?;

        let mut approved_grades = Vec::new();
        let mut unapproved_count = 0usize;

        for r in rows {
            let state: String = r.try_get("", "state").unwrap_or_default();
            if state != "approved" && state != "published" {
                unapproved_count += 1;
                continue;
            }
            let payload_str: String = r
                .try_get("", "payload_json")
                .unwrap_or_else(|_| "{}".into());
            let payload: serde_json::Value =
                serde_json::from_str(&payload_str).unwrap_or_else(|_| serde_json::json!({}));
            let score = payload
                .get("score")
                .or_else(|| payload.get("total_score"))
                .and_then(|v| v.as_f64());
            let max_score = payload
                .get("max_score")
                .or_else(|| payload.get("total_max_score"))
                .and_then(|v| v.as_f64());
            let percentage = payload.get("percentage").and_then(|v| v.as_f64());
            let grade_label = payload
                .get("grade_label")
                .or_else(|| payload.get("letter_grade"))
                .and_then(|v| v.as_str())
                .map(ToOwned::to_owned);
            let outcome = payload
                .get("outcome")
                .or_else(|| payload.get("status"))
                .and_then(|v| v.as_str())
                .map(ToOwned::to_owned);

            approved_grades.push(GradeSyncRecord {
                snapshot_id: r
                    .try_get("", "snapshot_id")
                    .map_err(|e| DomainError::Internal(e.to_string()))?,
                student_id: r
                    .try_get("", "learner_id")
                    .map_err(|e| DomainError::Internal(e.to_string()))?,
                student_number: r.try_get("", "student_number").unwrap_or_default(),
                national_id: r
                    .try_get::<String>("", "national_id")
                    .ok()
                    .filter(|s| !s.is_empty()),
                seat_number: payload
                    .get("seat_number")
                    .and_then(|v| v.as_str())
                    .map(ToOwned::to_owned),
                student_name: r.try_get("", "student_name").unwrap_or_default(),
                student_name_ar: r.try_get("", "student_name_ar").unwrap_or_default(),
                section_name: r
                    .try_get::<String>("", "section_name")
                    .ok()
                    .filter(|s| !s.is_empty()),
                grade_level: r
                    .try_get::<String>("", "grade_level")
                    .ok()
                    .filter(|s| !s.is_empty()),
                subject_name: r
                    .try_get::<String>("", "subject_name")
                    .ok()
                    .filter(|s| !s.is_empty()),
                result_type: r.try_get("", "result_type").unwrap_or_default(),
                result_key: r.try_get("", "result_key").unwrap_or_default(),
                score,
                max_score,
                percentage,
                grade_label,
                outcome,
                policy_version: r.try_get::<i32>("", "policy_version").unwrap_or(1) as u32,
                revision: r.try_get::<i32>("", "revision").unwrap_or(1) as u32,
                approved_at: r
                    .try_get::<Option<DateTime<Utc>>>("", "approved_at")
                    .ok()
                    .flatten(),
                payload,
            });
        }

        Ok(ApprovedGradesSnapshotData {
            period_name,
            academic_year_name,
            approved_grades,
            unapproved_count,
        })
    }
}

fn parse_batch_row(r: &sea_orm::QueryResult) -> Result<MinistrySyncBatch, DomainError> {
    let transport_str: String = r.try_get("", "transport_mode").unwrap_or_default();
    let status_str: String = r.try_get("", "status").unwrap_or_default();
    Ok(MinistrySyncBatch {
        id: r
            .try_get("", "id")
            .map_err(|e| DomainError::Internal(e.to_string()))?,
        org_id: r
            .try_get("", "org_id")
            .map_err(|e| DomainError::Internal(e.to_string()))?,
        period_id: r
            .try_get("", "period_id")
            .map_err(|e| DomainError::Internal(e.to_string()))?,
        period_name: r.try_get("", "period_name").unwrap_or_default(),
        office_code: r.try_get("", "office_code").unwrap_or_default(),
        office_name_ar: r.try_get("", "office_name_ar").unwrap_or_default(),
        sync_type: r.try_get("", "sync_type").unwrap_or_default(),
        transport_mode: SyncTransportMode::from_str_loose(&transport_str),
        status: SyncBatchStatus::from_str_loose(&status_str),
        records_count: r.try_get("", "records_count").unwrap_or(0),
        reports_count: r.try_get("", "reports_count").unwrap_or(0),
        payload_hash: r.try_get("", "payload_hash").unwrap_or_default(),
        remote_batch_id: r.try_get("", "remote_batch_id").ok().flatten(),
        office_feedback: r.try_get("", "office_feedback").ok().flatten(),
        synced_by: r.try_get("", "synced_by").ok().flatten(),
        synced_at: r
            .try_get::<DateTime<Utc>>("", "synced_at")
            .unwrap_or_else(|_| Utc::now()),
        updated_at: r
            .try_get::<DateTime<Utc>>("", "updated_at")
            .unwrap_or_else(|_| Utc::now()),
    })
}

pub struct HttpMinistrySyncTransport {
    client: reqwest::Client,
}

impl HttpMinistrySyncTransport {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        Self { client }
    }
}

impl Default for HttpMinistrySyncTransport {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl MinistrySyncTransport for HttpMinistrySyncTransport {
    async fn test_connection(
        &self,
        api_url: &str,
        school_code: &str,
        sync_secret: &str,
    ) -> Result<String, DomainError> {
        let url = format!("{}/api/v1/ministry/ping", api_url.trim_end_matches('/'));
        let sig = sign_payload_hmac(sync_secret, school_code)?;
        let res = self
            .client
            .get(&url)
            .header("X-School-Code", school_code)
            .header("X-Payload-Signature", sig)
            .send()
            .await
            .map_err(|e| DomainError::Internal(format!("Ministry office unreachable: {e}")))?;

        if !res.status().is_success() {
            let status = res.status();
            let text = res.text().await.unwrap_or_default();
            return Err(DomainError::Internal(format!(
                "Ministry office rejected connection ({status}): {text}"
            )));
        }
        let body: serde_json::Value = res.json().await.unwrap_or_default();
        Ok(body
            .get("office_name")
            .and_then(|v| v.as_str())
            .unwrap_or("Ministry District Office")
            .to_string())
    }

    async fn send_batch(
        &self,
        api_url: &str,
        school_code: &str,
        sync_secret: &str,
        payload: &MinistrySyncPayload,
    ) -> Result<RemoteSyncResult, DomainError> {
        let url = format!(
            "{}/api/v1/ministry/sync/batches",
            api_url.trim_end_matches('/')
        );
        let sig = sign_payload_hmac(sync_secret, &payload.payload_hash)?;
        let res = self
            .client
            .post(&url)
            .header("X-School-Code", school_code)
            .header("X-Payload-Signature", sig)
            .json(payload)
            .send()
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to reach ministry office: {e}")))?;

        if !res.status().is_success() {
            let status = res.status();
            let text = res.text().await.unwrap_or_default();
            return Err(DomainError::Internal(format!(
                "Ministry office sync error ({status}): {text}"
            )));
        }
        let body: serde_json::Value = res
            .json()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let remote_id = body
            .get("batch_id")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let status_str = body
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("synced");
        let feedback = body
            .get("message")
            .and_then(|v| v.as_str())
            .map(ToOwned::to_owned);
        Ok(RemoteSyncResult {
            remote_batch_id: remote_id,
            status: SyncBatchStatus::from_str_loose(status_str),
            office_feedback: feedback,
        })
    }

    async fn fetch_batch_status(
        &self,
        api_url: &str,
        school_code: &str,
        sync_secret: &str,
        remote_batch_id: &str,
    ) -> Result<RemoteSyncResult, DomainError> {
        let url = format!(
            "{}/api/v1/ministry/sync/batches/{}",
            api_url.trim_end_matches('/'),
            remote_batch_id
        );
        let sig = sign_payload_hmac(sync_secret, remote_batch_id)?;
        let res = self
            .client
            .get(&url)
            .header("X-School-Code", school_code)
            .header("X-Payload-Signature", sig)
            .send()
            .await
            .map_err(|e| DomainError::Internal(format!("Failed to query batch status: {e}")))?;

        if !res.status().is_success() {
            let status = res.status();
            let text = res.text().await.unwrap_or_default();
            return Err(DomainError::Internal(format!(
                "Ministry status check error ({status}): {text}"
            )));
        }
        let body: serde_json::Value = res
            .json()
            .await
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        let status_str = body
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("synced");
        let feedback = body
            .get("review_notes")
            .and_then(|v| v.as_str())
            .map(ToOwned::to_owned);
        Ok(RemoteSyncResult {
            remote_batch_id: remote_batch_id.to_string(),
            status: SyncBatchStatus::from_str_loose(status_str),
            office_feedback: feedback,
        })
    }

    fn build_offline_bundle(
        &self,
        school_code: &str,
        sync_secret: &str,
        payload: &MinistrySyncPayload,
    ) -> Result<Vec<u8>, DomainError> {
        let sig = sign_payload_hmac(sync_secret, &payload.payload_hash)?;
        let envelope = serde_json::json!({
            "school_code": school_code,
            "signature": sig,
            "payload": payload,
        });
        let json_bytes = serde_json::to_vec_pretty(&envelope)
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let cursor = std::io::Cursor::new(Vec::new());
        let mut zip = zip::ZipWriter::new(cursor);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("manifest.json", options)
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        zip.write_all(&json_bytes)
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        zip.start_file("checksum.sha256", options)
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        zip.write_all(payload.payload_hash.as_bytes())
            .map_err(|e| DomainError::Internal(e.to_string()))?;

        let finished = zip
            .finish()
            .map_err(|e| DomainError::Internal(e.to_string()))?;
        Ok(finished.into_inner())
    }
}
