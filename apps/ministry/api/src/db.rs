use crate::auth::{MinistryRole, hash_password, verify_license_key, verify_password};
use chrono::{Duration, Utc};
use hmac::{Hmac, Mac};
use orbis_domain::entities::ministry_sync::{GradeSyncRecord, MinistrySyncPayload};
use sea_orm::{ConnectionTrait, Database, DatabaseConnection, Statement};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OfficeSettingsDto {
    pub office_code: String,
    pub office_name_ar: String,
    pub office_name: String,
    pub listen_port: u16,
    #[serde(default)]
    pub upstream_url: Option<String>,
    #[serde(default)]
    pub upstream_secret: Option<String>,
    #[serde(default)]
    pub auto_forward_upstream: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisteredOfficeDto {
    pub id: String,
    pub office_code: String,
    pub name_ar: String,
    pub name: String,
    pub sync_secret: String,
    pub status: String,
    pub last_sync_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalStepDto {
    pub office_code: String,
    pub office_name_ar: String,
    pub approved_by: String,
    pub approved_at: String,
    pub role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpstreamSyncEnvelope {
    pub source_office_code: String,
    pub source_office_name_ar: String,
    pub idempotency_key: String,
    pub approval_chain: Vec<ApprovalStepDto>,
    pub payload: MinistrySyncPayload,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisteredSchoolDto {
    pub id: String,
    pub school_code: String,
    pub name_ar: String,
    pub name: String,
    pub sync_secret: String,
    pub status: String,
    pub last_sync_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IncomingBatchDto {
    pub id: String,
    pub school_code: String,
    pub school_name_ar: String,
    pub period_name: String,
    pub academic_year_name: Option<String>,
    pub grades_count: i64,
    pub reports_count: i64,
    pub payload_hash: String,
    pub status: String,
    pub review_notes: Option<String>,
    pub source_mode: String,
    pub received_at: String,
    pub reviewed_at: Option<String>,
    #[serde(default)]
    pub source_office_code: Option<String>,
    #[serde(default)]
    pub source_office_name_ar: Option<String>,
    #[serde(default)]
    pub approval_chain_json: String,
    #[serde(default)]
    pub upstream_status: String,
    #[serde(default)]
    pub upstream_synced_at: Option<String>,
    #[serde(default)]
    pub upstream_error: Option<String>,
    #[serde(default)]
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncedGradeRowDto {
    pub id: String,
    pub batch_id: String,
    pub school_code: String,
    pub school_name_ar: String,
    pub period_name: String,
    pub student_number: String,
    pub seat_number: Option<String>,
    pub student_name_ar: String,
    pub grade_level: Option<String>,
    pub section_name: Option<String>,
    pub subject_name: Option<String>,
    pub score: Option<f64>,
    pub max_score: Option<f64>,
    pub percentage: Option<f64>,
    pub outcome: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncedReportDto {
    pub id: String,
    pub batch_id: String,
    pub report_code: String,
    pub title_ar: String,
    pub format: String,
    pub sha256: String,
    pub content_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchDetailsDto {
    pub batch: IncomingBatchDto,
    pub grades: Vec<SyncedGradeRowDto>,
    pub reports: Vec<SyncedReportDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MinistryUserDto {
    pub id: String,
    pub username: String,
    pub email: Option<String>,
    pub full_name_ar: String,
    pub full_name_en: String,
    pub role: String,
    pub is_active: bool,
    pub created_at: String,
    pub last_login_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogDto {
    pub id: String,
    pub user_id: String,
    pub username: String,
    pub action: String,
    pub target_type: String,
    pub target_id: String,
    pub details_json: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LicenseStatusDto {
    pub office_code: String,
    pub plan: String,
    pub max_schools: i64,
    pub current_schools: i64,
    pub status: String,
    pub expires_at: String,
    pub activated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchoolRankingRowDto {
    pub id: String,
    pub school_code: String,
    pub school_name_ar: String,
    pub students_count: i64,
    pub records_count: i64,
    pub avg_percentage: f64,
    pub pass_rate: f64,
    pub excellence_rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectBreakdownRowDto {
    pub id: String,
    pub subject_name: String,
    pub records_count: i64,
    pub avg_percentage: f64,
    pub pass_rate: f64,
    pub excellence_rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyticsOverviewDto {
    pub total_schools: i64,
    pub total_batches: i64,
    pub approved_batches: i64,
    pub pending_batches: i64,
    pub total_students: i64,
    pub total_records: i64,
    pub avg_percentage: f64,
    pub pass_rate: f64,
    pub excellence_rate: f64,
    pub at_risk_rate: f64,
    pub intelligence_index: f64,
    pub filter_schools: Vec<String>,
    pub filter_offices: Vec<String>,
    pub filter_periods: Vec<String>,
    pub filter_levels: Vec<String>,
    pub filter_subjects: Vec<String>,
    pub school_rankings: Vec<SchoolRankingRowDto>,
    pub subject_breakdown: Vec<SubjectBreakdownRowDto>,
}

#[derive(Clone)]
pub struct MinistryDb {
    pub conn: DatabaseConnection,
}

impl MinistryDb {
    pub async fn connect_sqlite(db_path: &Path) -> Result<Self, String> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create db directory: {e}"))?;
        }
        let url = format!("sqlite://{}?mode=rwc", db_path.display());
        Self::connect_url(&url).await
    }

    pub async fn connect_url(database_url: &str) -> Result<Self, String> {
        let conn = Database::connect(database_url)
            .await
            .map_err(|e| format!("Failed to connect database: {e}"))?;
        let db = Self { conn };
        db.init_schema().await?;
        Ok(db)
    }

    async fn exec(&self, sql: &str, values: Vec<sea_orm::Value>) -> Result<(), String> {
        let backend = self.conn.get_database_backend();
        self.conn
            .execute(Statement::from_sql_and_values(backend, sql, values))
            .await
            .map(|_| ())
            .map_err(|e| format!("DB exec error: {e}"))
    }

    async fn init_schema(&self) -> Result<(), String> {
        let is_sqlite = matches!(
            self.conn.get_database_backend(),
            sea_orm::DatabaseBackend::Sqlite
        );
        if is_sqlite {
            let _ = self.exec("PRAGMA journal_mode=WAL;", vec![]).await;
            let _ = self.exec("PRAGMA synchronous=NORMAL;", vec![]).await;
        }

        let stmts = [
            "CREATE TABLE IF NOT EXISTS ministry_office_config (
                id INTEGER PRIMARY KEY,
                office_code TEXT NOT NULL,
                office_name_ar TEXT NOT NULL,
                office_name TEXT NOT NULL,
                listen_port INTEGER NOT NULL DEFAULT 3100
            );",
            "CREATE TABLE IF NOT EXISTS ministry_registered_schools (
                id TEXT PRIMARY KEY,
                school_code TEXT NOT NULL UNIQUE,
                name_ar TEXT NOT NULL,
                name TEXT NOT NULL,
                sync_secret TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'active',
                last_sync_at TEXT,
                created_at TEXT NOT NULL
            );",
            "CREATE TABLE IF NOT EXISTS ministry_incoming_batches (
                id TEXT PRIMARY KEY,
                school_code TEXT NOT NULL,
                school_name_ar TEXT NOT NULL,
                period_name TEXT NOT NULL,
                academic_year_name TEXT,
                grades_count INTEGER NOT NULL DEFAULT 0,
                reports_count INTEGER NOT NULL DEFAULT 0,
                payload_hash TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'pending_review',
                review_notes TEXT,
                source_mode TEXT NOT NULL DEFAULT 'direct_api',
                received_at TEXT NOT NULL,
                reviewed_at TEXT
            );",
            "CREATE TABLE IF NOT EXISTS ministry_synced_grades (
                id TEXT PRIMARY KEY,
                batch_id TEXT NOT NULL,
                school_code TEXT NOT NULL,
                school_name_ar TEXT NOT NULL,
                period_name TEXT NOT NULL,
                student_number TEXT NOT NULL,
                seat_number TEXT,
                student_name_ar TEXT NOT NULL,
                grade_level TEXT,
                section_name TEXT,
                subject_name TEXT,
                score REAL,
                max_score REAL,
                percentage REAL,
                outcome TEXT
            );",
            "CREATE TABLE IF NOT EXISTS ministry_synced_reports (
                id TEXT PRIMARY KEY,
                batch_id TEXT NOT NULL,
                report_code TEXT NOT NULL,
                title_ar TEXT NOT NULL,
                format TEXT NOT NULL,
                sha256 TEXT NOT NULL,
                content_base64 TEXT NOT NULL
            );",
            "CREATE TABLE IF NOT EXISTS ministry_users (
                id TEXT PRIMARY KEY,
                username TEXT NOT NULL UNIQUE,
                email TEXT,
                full_name_ar TEXT NOT NULL,
                full_name_en TEXT NOT NULL,
                password_hash TEXT NOT NULL,
                role TEXT NOT NULL,
                is_active INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL,
                last_login_at TEXT
            );",
            "CREATE TABLE IF NOT EXISTS ministry_audit_logs (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL,
                username TEXT NOT NULL,
                action TEXT NOT NULL,
                target_type TEXT NOT NULL,
                target_id TEXT NOT NULL,
                details_json TEXT NOT NULL,
                created_at TEXT NOT NULL
            );",
            "CREATE TABLE IF NOT EXISTS ministry_license (
                id INTEGER PRIMARY KEY,
                license_key TEXT NOT NULL,
                office_code TEXT NOT NULL,
                plan TEXT NOT NULL,
                max_schools INTEGER NOT NULL,
                status TEXT NOT NULL,
                expires_at TEXT NOT NULL,
                activated_at TEXT NOT NULL
            );",
            "CREATE TABLE IF NOT EXISTS ministry_sync_nonces (
                nonce TEXT PRIMARY KEY,
                school_code TEXT NOT NULL,
                received_at TEXT NOT NULL
            );",
            "CREATE INDEX IF NOT EXISTS idx_ministry_grades_search ON ministry_synced_grades (student_name_ar, student_number, seat_number);",
            "CREATE INDEX IF NOT EXISTS idx_ministry_grades_batch ON ministry_synced_grades (batch_id);",
            "CREATE INDEX IF NOT EXISTS idx_ministry_grades_analytics ON ministry_synced_grades (school_code, period_name, grade_level, subject_name);",
            "CREATE INDEX IF NOT EXISTS idx_ministry_batches_received ON ministry_incoming_batches (received_at);",
            "CREATE INDEX IF NOT EXISTS idx_ministry_audit_created ON ministry_audit_logs (created_at);",
        ];

        for sql in stmts {
            self.exec(sql, vec![]).await?;
        }
        let _ = self.exec("ALTER TABLE ministry_users ADD COLUMN email TEXT", vec![]).await;

        let hierarchy_stmts = [
            "CREATE TABLE IF NOT EXISTS ministry_registered_offices (
                id TEXT PRIMARY KEY,
                office_code TEXT NOT NULL UNIQUE,
                name_ar TEXT NOT NULL,
                name TEXT NOT NULL,
                sync_secret TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'active',
                last_sync_at TEXT,
                created_at TEXT NOT NULL
            );",
            "CREATE TABLE IF NOT EXISTS ministry_sync_outbox (
                id TEXT PRIMARY KEY,
                batch_id TEXT NOT NULL UNIQUE,
                status TEXT NOT NULL DEFAULT 'queued',
                attempts INTEGER NOT NULL DEFAULT 0,
                last_error TEXT,
                next_retry_at TEXT NOT NULL,
                created_at TEXT NOT NULL,
                synced_at TEXT
            );",
            "CREATE INDEX IF NOT EXISTS idx_ministry_outbox_due ON ministry_sync_outbox (status, next_retry_at);",
        ];
        for sql in hierarchy_stmts {
            self.exec(sql, vec![]).await?;
        }

        let alter_cols = [
            "ALTER TABLE ministry_office_config ADD COLUMN upstream_url TEXT",
            "ALTER TABLE ministry_office_config ADD COLUMN upstream_secret TEXT",
            "ALTER TABLE ministry_office_config ADD COLUMN auto_forward_upstream INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE ministry_incoming_batches ADD COLUMN source_office_code TEXT",
            "ALTER TABLE ministry_incoming_batches ADD COLUMN source_office_name_ar TEXT",
            "ALTER TABLE ministry_incoming_batches ADD COLUMN approval_chain_json TEXT NOT NULL DEFAULT '[]'",
            "ALTER TABLE ministry_incoming_batches ADD COLUMN upstream_status TEXT NOT NULL DEFAULT 'none'",
            "ALTER TABLE ministry_incoming_batches ADD COLUMN upstream_synced_at TEXT",
            "ALTER TABLE ministry_incoming_batches ADD COLUMN upstream_error TEXT",
            "ALTER TABLE ministry_incoming_batches ADD COLUMN idempotency_key TEXT",
            "ALTER TABLE ministry_synced_grades ADD COLUMN source_office_code TEXT",
        ];
        for sql in alter_cols {
            let _ = self.exec(sql, vec![]).await;
        }
        let _ = self
            .exec(
                "CREATE UNIQUE INDEX IF NOT EXISTS idx_ministry_batches_idem ON ministry_incoming_batches (idempotency_key) WHERE idempotency_key IS NOT NULL",
                vec![],
            )
            .await;

        // Seed default office config if missing
        let backend = self.conn.get_database_backend();
        let row = self
            .conn
            .query_one(Statement::from_string(
                backend,
                "SELECT office_code FROM ministry_office_config WHERE id = 1",
            ))
            .await
            .map_err(|e| format!("DB query error: {e}"))?;

        if row.is_none() {
            self.exec(
                "INSERT INTO ministry_office_config (id, office_code, office_name_ar, office_name, listen_port) VALUES (1, '', '', '', 3100)",
                vec![],
            )
            .await?;
        }

        // Seed default trial license if missing
        let lic_row = self
            .conn
            .query_one(Statement::from_string(
                backend,
                "SELECT id FROM ministry_license WHERE id = 1",
            ))
            .await
            .map_err(|e| format!("DB query error: {e}"))?;

        if lic_row.is_none() {
            let now = Utc::now();
            let expires = (now + Duration::days(30)).to_rfc3339();
            self.exec(
                "INSERT INTO ministry_license (id, license_key, office_code, plan, max_schools, status, expires_at, activated_at) VALUES (1, $1, $2, $3, $4, $5, $6, $7)",
                vec![
                    "TRIAL-30D".into(),
                    "".into(),
                    "trial".into(),
                    25i64.into(),
                    "trial".into(),
                    expires.into(),
                    now.to_rfc3339().into(),
                ],
            )
            .await?;
        }

        Ok(())
    }

    pub async fn needs_bootstrap(&self) -> Result<bool, String> {
        let backend = self.conn.get_database_backend();
        let row = self
            .conn
            .query_one(Statement::from_string(
                backend,
                "SELECT COUNT(*) AS cnt FROM ministry_users",
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?;
        let count: i64 = row
            .and_then(|r| r.try_get("", "cnt").ok())
            .unwrap_or(0);
        Ok(count == 0)
    }

    pub async fn bootstrap_director(
        &self,
        username: &str,
        email: Option<&str>,
        password: &str,
        full_name_ar: &str,
        full_name_en: &str,
    ) -> Result<MinistryUserDto, String> {
        if !self.needs_bootstrap().await? {
            return Err("System already initialized".into());
        }
        self.create_user(
            username,
            email,
            password,
            full_name_ar,
            full_name_en,
            MinistryRole::OfficeDirector,
        )
        .await
    }

    pub async fn authenticate_user(
        &self,
        identifier: &str,
        password: &str,
    ) -> Result<MinistryUserDto, String> {
        let backend = self.conn.get_database_backend();
        let row = self
            .conn
            .query_one(Statement::from_sql_and_values(
                backend,
                "SELECT id, username, email, full_name_ar, full_name_en, password_hash, role, is_active, created_at, last_login_at FROM ministry_users WHERE LOWER(username) = LOWER($1) OR LOWER(COALESCE(email, '')) = LOWER($1)",
                vec![identifier.trim().into()],
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?
            .ok_or_else(|| "Invalid username or password".to_string())?;

        let is_active: i64 = row.try_get("", "is_active").unwrap_or(0);
        if is_active == 0 {
            return Err("Account is disabled".into());
        }

        let password_hash: String = row.try_get("", "password_hash").unwrap_or_default();
        if !verify_password(password, &password_hash) {
            return Err("Invalid username or password".into());
        }

        let id: String = row.try_get("", "id").unwrap_or_default();
        let now = Utc::now().to_rfc3339();
        let _ = self
            .exec(
                "UPDATE ministry_users SET last_login_at = $1 WHERE id = $2",
                vec![now.clone().into(), id.clone().into()],
            )
            .await;

        Ok(MinistryUserDto {
            id,
            username: row.try_get("", "username").unwrap_or_default(),
            email: row.try_get("", "email").ok(),
            full_name_ar: row.try_get("", "full_name_ar").unwrap_or_default(),
            full_name_en: row.try_get("", "full_name_en").unwrap_or_default(),
            role: row.try_get("", "role").unwrap_or_default(),
            is_active: true,
            created_at: row.try_get("", "created_at").unwrap_or_default(),
            last_login_at: Some(now),
        })
    }

    pub async fn get_user_by_id(&self, id: &str) -> Result<MinistryUserDto, String> {
        let backend = self.conn.get_database_backend();
        let row = self
            .conn
            .query_one(Statement::from_sql_and_values(
                backend,
                "SELECT id, username, email, full_name_ar, full_name_en, role, is_active, created_at, last_login_at FROM ministry_users WHERE id = $1",
                vec![id.into()],
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?
            .ok_or_else(|| "User not found".to_string())?;

        Ok(MinistryUserDto {
            id: row.try_get("", "id").unwrap_or_default(),
            username: row.try_get("", "username").unwrap_or_default(),
            email: row.try_get("", "email").ok(),
            full_name_ar: row.try_get("", "full_name_ar").unwrap_or_default(),
            full_name_en: row.try_get("", "full_name_en").unwrap_or_default(),
            role: row.try_get("", "role").unwrap_or_default(),
            is_active: row.try_get::<i64>("", "is_active").unwrap_or(1) != 0,
            created_at: row.try_get("", "created_at").unwrap_or_default(),
            last_login_at: row.try_get("", "last_login_at").ok(),
        })
    }

    pub async fn list_users(&self) -> Result<Vec<MinistryUserDto>, String> {
        let backend = self.conn.get_database_backend();
        let rows = self
            .conn
            .query_all(Statement::from_string(
                backend,
                "SELECT id, username, email, full_name_ar, full_name_en, role, is_active, created_at, last_login_at FROM ministry_users ORDER BY created_at DESC",
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?;

        Ok(rows
            .into_iter()
            .map(|row| MinistryUserDto {
                id: row.try_get("", "id").unwrap_or_default(),
                username: row.try_get("", "username").unwrap_or_default(),
                email: row.try_get("", "email").ok(),
                full_name_ar: row.try_get("", "full_name_ar").unwrap_or_default(),
                full_name_en: row.try_get("", "full_name_en").unwrap_or_default(),
                role: row.try_get("", "role").unwrap_or_default(),
                is_active: row.try_get::<i64>("", "is_active").unwrap_or(1) != 0,
                created_at: row.try_get("", "created_at").unwrap_or_default(),
                last_login_at: row.try_get("", "last_login_at").ok(),
            })
            .collect())
    }

    pub async fn create_user(
        &self,
        username: &str,
        email: Option<&str>,
        password: &str,
        full_name_ar: &str,
        full_name_en: &str,
        role: MinistryRole,
    ) -> Result<MinistryUserDto, String> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let pw_hash = hash_password(password)?;
        let clean_email = email
            .map(str::trim)
            .filter(|e| !e.is_empty())
            .map(ToOwned::to_owned)
            .or_else(|| {
                if username.contains('@') {
                    Some(username.trim().to_string())
                } else {
                    None
                }
            });
        self.exec(
            "INSERT INTO ministry_users (id, username, email, full_name_ar, full_name_en, password_hash, role, is_active, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7, 1, $8)",
            vec![
                id.clone().into(),
                username.trim().into(),
                clean_email.clone().into(),
                full_name_ar.trim().into(),
                full_name_en.trim().into(),
                pw_hash.into(),
                role.as_str().into(),
                now.clone().into(),
            ],
        )
        .await?;

        Ok(MinistryUserDto {
            id,
            username: username.trim().to_string(),
            email: clean_email,
            full_name_ar: full_name_ar.trim().to_string(),
            full_name_en: full_name_en.trim().to_string(),
            role: role.as_str().to_string(),
            is_active: true,
            created_at: now,
            last_login_at: None,
        })
    }

    pub async fn update_user_status_and_role(
        &self,
        id: &str,
        full_name_ar: Option<&str>,
        full_name_en: Option<&str>,
        role: MinistryRole,
        is_active: bool,
    ) -> Result<(), String> {
        if let (Some(ar), Some(en)) = (full_name_ar, full_name_en) {
            self.exec(
                "UPDATE ministry_users SET full_name_ar = $1, full_name_en = $2, role = $3, is_active = $4 WHERE id = $5",
                vec![
                    ar.trim().into(),
                    en.trim().into(),
                    role.as_str().into(),
                    if is_active { 1i64 } else { 0i64 }.into(),
                    id.into(),
                ],
            )
            .await
        } else {
            self.exec(
                "UPDATE ministry_users SET role = $1, is_active = $2 WHERE id = $3",
                vec![
                    role.as_str().into(),
                    if is_active { 1i64 } else { 0i64 }.into(),
                    id.into(),
                ],
            )
            .await
        }
    }

    pub async fn record_audit(
        &self,
        user_id: &str,
        username: &str,
        action: &str,
        target_type: &str,
        target_id: &str,
        details_json: serde_json::Value,
    ) {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let _ = self
            .exec(
                "INSERT INTO ministry_audit_logs (id, user_id, username, action, target_type, target_id, details_json, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
                vec![
                    id.into(),
                    user_id.into(),
                    username.into(),
                    action.into(),
                    target_type.into(),
                    target_id.into(),
                    details_json.to_string().into(),
                    now.into(),
                ],
            )
            .await;
    }

    pub async fn list_audit_logs(&self, limit: i64) -> Result<Vec<AuditLogDto>, String> {
        let backend = self.conn.get_database_backend();
        let rows = self
            .conn
            .query_all(Statement::from_sql_and_values(
                backend,
                "SELECT id, user_id, username, action, target_type, target_id, details_json, created_at FROM ministry_audit_logs ORDER BY created_at DESC LIMIT $1",
                vec![limit.clamp(1, 250).into()],
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?;

        Ok(rows
            .into_iter()
            .map(|r| AuditLogDto {
                id: r.try_get("", "id").unwrap_or_default(),
                user_id: r.try_get("", "user_id").unwrap_or_default(),
                username: r.try_get("", "username").unwrap_or_default(),
                action: r.try_get("", "action").unwrap_or_default(),
                target_type: r.try_get("", "target_type").unwrap_or_default(),
                target_id: r.try_get("", "target_id").unwrap_or_default(),
                details_json: r.try_get("", "details_json").unwrap_or_default(),
                created_at: r.try_get("", "created_at").unwrap_or_default(),
            })
            .collect())
    }

    pub async fn get_license_status(&self) -> Result<LicenseStatusDto, String> {
        let backend = self.conn.get_database_backend();
        let row = self
            .conn
            .query_one(Statement::from_string(
                backend,
                "SELECT license_key, office_code, plan, max_schools, status, expires_at, activated_at FROM ministry_license WHERE id = 1",
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?
            .ok_or_else(|| "License record missing".to_string())?;

        let count_row = self
            .conn
            .query_one(Statement::from_string(
                backend,
                "SELECT COUNT(*) AS cnt FROM ministry_registered_schools",
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?;
        let current_schools: i64 = count_row
            .and_then(|r| r.try_get("", "cnt").ok())
            .unwrap_or(0);

        let expires_at: String = row.try_get("", "expires_at").unwrap_or_default();
        let raw_status: String = row.try_get("", "status").unwrap_or_else(|_| "trial".into());
        let is_expired = chrono::DateTime::parse_from_rfc3339(&expires_at)
            .map(|dt| dt < Utc::now())
            .unwrap_or(false);

        Ok(LicenseStatusDto {
            office_code: row.try_get("", "office_code").unwrap_or_default(),
            plan: row.try_get("", "plan").unwrap_or_default(),
            max_schools: row.try_get("", "max_schools").unwrap_or(25),
            current_schools,
            status: if is_expired { "expired".into() } else { raw_status },
            expires_at,
            activated_at: row.try_get("", "activated_at").unwrap_or_default(),
        })
    }

    pub async fn activate_license(&self, license_key: &str) -> Result<LicenseStatusDto, String> {
        let settings = self.get_office_settings().await?;
        let parsed = verify_license_key(license_key, &settings.office_code)?;
        let now = Utc::now().to_rfc3339();
        self.exec(
            "UPDATE ministry_license SET license_key = $1, office_code = $2, plan = $3, max_schools = $4, status = 'active', expires_at = $5, activated_at = $6 WHERE id = 1",
            vec![
                license_key.trim().into(),
                settings.office_code.into(),
                parsed.plan.into(),
                parsed.max_schools.into(),
                parsed.expires_at.into(),
                now.into(),
            ],
        )
        .await?;
        self.get_license_status().await
    }

    pub async fn get_office_settings(&self) -> Result<OfficeSettingsDto, String> {
        let backend = self.conn.get_database_backend();
        let row = self
            .conn
            .query_one(Statement::from_string(
                backend,
                "SELECT office_code, office_name_ar, office_name, listen_port, upstream_url, upstream_secret, auto_forward_upstream FROM ministry_office_config WHERE id = 1",
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?
            .ok_or_else(|| "Office config missing".to_string())?;

        Ok(OfficeSettingsDto {
            office_code: row.try_get("", "office_code").unwrap_or_default(),
            office_name_ar: row.try_get("", "office_name_ar").unwrap_or_default(),
            office_name: row.try_get("", "office_name").unwrap_or_default(),
            listen_port: row.try_get::<i64>("", "listen_port").unwrap_or(3100) as u16,
            upstream_url: row.try_get::<Option<String>>("", "upstream_url").ok().flatten(),
            upstream_secret: row.try_get::<Option<String>>("", "upstream_secret").ok().flatten(),
            auto_forward_upstream: row.try_get::<i64>("", "auto_forward_upstream").unwrap_or(0) != 0,
        })
    }

    pub async fn save_office_settings(&self, dto: &OfficeSettingsDto) -> Result<(), String> {
        self.exec(
            "UPDATE ministry_office_config SET office_code = $1, office_name_ar = $2, office_name = $3, listen_port = $4, upstream_url = $5, upstream_secret = $6, auto_forward_upstream = $7 WHERE id = 1",
            vec![
                dto.office_code.clone().into(),
                dto.office_name_ar.clone().into(),
                dto.office_name.clone().into(),
                (dto.listen_port as i64).into(),
                dto.upstream_url.clone().into(),
                dto.upstream_secret.clone().into(),
                (if dto.auto_forward_upstream { 1i64 } else { 0i64 }).into(),
            ],
        )
        .await
    }

    pub async fn register_office(
        &self,
        office_code: &str,
        name_ar: &str,
        name: &str,
    ) -> Result<RegisteredOfficeDto, String> {
        let id = Uuid::new_v4().to_string();
        let sync_secret = format!("orb_off_{}", Uuid::new_v4().simple());
        let now = Utc::now().to_rfc3339();

        self.exec(
            "INSERT INTO ministry_registered_offices (id, office_code, name_ar, name, sync_secret, status, created_at) VALUES ($1, $2, $3, $4, $5, 'active', $6)",
            vec![
                id.clone().into(),
                office_code.trim().into(),
                name_ar.trim().into(),
                name.trim().into(),
                sync_secret.clone().into(),
                now.clone().into(),
            ],
        )
        .await?;

        Ok(RegisteredOfficeDto {
            id,
            office_code: office_code.trim().to_string(),
            name_ar: name_ar.trim().to_string(),
            name: name.trim().to_string(),
            sync_secret,
            status: "active".to_string(),
            last_sync_at: None,
            created_at: now,
        })
    }

    pub async fn rotate_office_secret(&self, office_id: &str) -> Result<String, String> {
        let new_secret = format!("orb_off_{}", Uuid::new_v4().simple());
        self.exec(
            "UPDATE ministry_registered_offices SET sync_secret = $1 WHERE id = $2",
            vec![new_secret.clone().into(), office_id.into()],
        )
        .await?;
        Ok(new_secret)
    }

    pub async fn list_offices(&self) -> Result<Vec<RegisteredOfficeDto>, String> {
        let backend = self.conn.get_database_backend();
        let rows = self
            .conn
            .query_all(Statement::from_string(
                backend,
                "SELECT id, office_code, name_ar, name, sync_secret, status, last_sync_at, created_at FROM ministry_registered_offices ORDER BY created_at DESC",
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?;

        Ok(rows
            .into_iter()
            .map(|r| RegisteredOfficeDto {
                id: r.try_get("", "id").unwrap_or_default(),
                office_code: r.try_get("", "office_code").unwrap_or_default(),
                name_ar: r.try_get("", "name_ar").unwrap_or_default(),
                name: r.try_get("", "name").unwrap_or_default(),
                sync_secret: r.try_get("", "sync_secret").unwrap_or_default(),
                status: r.try_get("", "status").unwrap_or_default(),
                last_sync_at: r.try_get("", "last_sync_at").ok(),
                created_at: r.try_get("", "created_at").unwrap_or_default(),
            })
            .collect())
    }

    pub async fn register_school(
        &self,
        school_code: &str,
        name_ar: &str,
        name: &str,
    ) -> Result<RegisteredSchoolDto, String> {
        let license = self.get_license_status().await?;
        if license.status == "expired" {
            return Err("Ministry license expired".into());
        }
        if license.current_schools >= license.max_schools {
            return Err(format!(
                "School registration limit reached ({}/{})",
                license.current_schools, license.max_schools
            ));
        }

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let mut secret_bytes = [0u8; 24];
        rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut secret_bytes);
        let sync_secret = format!("orbis_sec_{}", hex::encode(secret_bytes));

        self.exec(
            "INSERT INTO ministry_registered_schools (id, school_code, name_ar, name, sync_secret, status, created_at) VALUES ($1, $2, $3, $4, $5, 'active', $6)",
            vec![
                id.clone().into(),
                school_code.trim().into(),
                name_ar.trim().into(),
                name.trim().into(),
                sync_secret.clone().into(),
                now.clone().into(),
            ],
        )
        .await?;

        Ok(RegisteredSchoolDto {
            id,
            school_code: school_code.trim().to_string(),
            name_ar: name_ar.trim().to_string(),
            name: name.trim().to_string(),
            sync_secret,
            status: "active".to_string(),
            last_sync_at: None,
            created_at: now,
        })
    }

    pub async fn rotate_school_secret(&self, school_id: &str) -> Result<String, String> {
        let mut secret_bytes = [0u8; 24];
        rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut secret_bytes);
        let sync_secret = format!("orbis_sec_{}", hex::encode(secret_bytes));
        self.exec(
            "UPDATE ministry_registered_schools SET sync_secret = $1 WHERE id = $2",
            vec![sync_secret.clone().into(), school_id.into()],
        )
        .await?;
        Ok(sync_secret)
    }

    pub async fn update_school(
        &self,
        school_id: &str,
        name_ar: &str,
        name: &str,
        status: &str,
    ) -> Result<(), String> {
        self.exec(
            "UPDATE ministry_registered_schools SET name_ar = $1, name = $2, status = $3 WHERE id = $4",
            vec![
                name_ar.trim().into(),
                name.trim().into(),
                status.trim().into(),
                school_id.into(),
            ],
        )
        .await
    }

    pub async fn list_schools(&self) -> Result<Vec<RegisteredSchoolDto>, String> {
        let backend = self.conn.get_database_backend();
        let rows = self
            .conn
            .query_all(Statement::from_string(
                backend,
                "SELECT id, school_code, name_ar, name, sync_secret, status, last_sync_at, created_at FROM ministry_registered_schools ORDER BY created_at DESC",
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?;

        Ok(rows
            .into_iter()
            .map(|r| RegisteredSchoolDto {
                id: r.try_get("", "id").unwrap_or_default(),
                school_code: r.try_get("", "school_code").unwrap_or_default(),
                name_ar: r.try_get("", "name_ar").unwrap_or_default(),
                name: r.try_get("", "name").unwrap_or_default(),
                sync_secret: r.try_get("", "sync_secret").unwrap_or_default(),
                status: r.try_get("", "status").unwrap_or_default(),
                last_sync_at: r.try_get("", "last_sync_at").ok(),
                created_at: r.try_get("", "created_at").unwrap_or_default(),
            })
            .collect())
    }

    async fn verify_hmac_signature(
        &self,
        entity_code: &str,
        timestamp_str: &str,
        nonce: &str,
        signature_hex: &str,
        secret: &str,
        raw_body: &[u8],
    ) -> Result<(), String> {
        let ts: i64 = timestamp_str
            .parse()
            .map_err(|_| "Invalid X-Orbis-Timestamp".to_string())?;
        let now_ts = Utc::now().timestamp();
        if (now_ts - ts).abs() > 300 {
            return Err("Sync request timestamp expired (replay window)".into());
        }

        let backend = self.conn.get_database_backend();
        let nonce_exists = self
            .conn
            .query_one(Statement::from_sql_and_values(
                backend,
                "SELECT nonce FROM ministry_sync_nonces WHERE nonce = $1",
                vec![nonce.into()],
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?;
        if nonce_exists.is_some() {
            return Err("Duplicate sync nonce detected (replay rejected)".into());
        }

        let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
            .map_err(|e| format!("HMAC init error: {e}"))?;
        mac.update(raw_body);
        let expected = hex::encode(mac.finalize().into_bytes());
        if expected != signature_hex {
            return Err("HMAC-SHA256 signature mismatch".into());
        }

        self.exec(
            "INSERT INTO ministry_sync_nonces (nonce, school_code, received_at) VALUES ($1, $2, $3)",
            vec![nonce.into(), entity_code.into(), Utc::now().to_rfc3339().into()],
        )
        .await
    }

    pub async fn verify_hmac_and_ingest(
        &self,
        school_code: &str,
        timestamp_str: &str,
        nonce: &str,
        signature_hex: &str,
        raw_body: &[u8],
    ) -> Result<IncomingBatchDto, String> {
        let backend = self.conn.get_database_backend();
        let row = self
            .conn
            .query_one(Statement::from_sql_and_values(
                backend,
                "SELECT sync_secret, status FROM ministry_registered_schools WHERE school_code = $1",
                vec![school_code.into()],
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?
            .ok_or_else(|| format!("Unknown school_code: {school_code}"))?;

        let secret: String = row.try_get("", "sync_secret").unwrap_or_default();
        self.verify_hmac_signature(
            school_code,
            timestamp_str,
            nonce,
            signature_hex,
            &secret,
            raw_body,
        )
        .await?;

        let payload: MinistrySyncPayload = serde_json::from_slice(raw_body)
            .map_err(|e| format!("Invalid MinistrySyncPayload JSON: {e}"))?;

        self.ingest_payload(payload, "direct_api", None, None, "pending_review", "[]", None)
            .await
    }

    pub async fn verify_upstream_hmac_and_ingest(
        &self,
        office_code: &str,
        timestamp_str: &str,
        nonce: &str,
        signature_hex: &str,
        raw_body: &[u8],
    ) -> Result<IncomingBatchDto, String> {
        let backend = self.conn.get_database_backend();
        let row = self
            .conn
            .query_one(Statement::from_sql_and_values(
                backend,
                "SELECT sync_secret, status FROM ministry_registered_offices WHERE office_code = $1",
                vec![office_code.into()],
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?
            .ok_or_else(|| format!("Unknown office_code: {office_code}"))?;

        let status: String = row.try_get("", "status").unwrap_or_default();
        if status != "active" {
            return Err(format!("Office {office_code} is not active"));
        }
        let secret: String = row.try_get("", "sync_secret").unwrap_or_default();
        self.verify_hmac_signature(
            office_code,
            timestamp_str,
            nonce,
            signature_hex,
            &secret,
            raw_body,
        )
        .await?;

        let envelope: UpstreamSyncEnvelope = serde_json::from_slice(raw_body)
            .map_err(|e| format!("Invalid UpstreamSyncEnvelope JSON: {e}"))?;

        self.ingest_upstream_envelope(envelope, "upstream_office").await
    }

    pub async fn ingest_upstream_envelope(
        &self,
        envelope: UpstreamSyncEnvelope,
        source_mode: &str,
    ) -> Result<IncomingBatchDto, String> {
        if envelope.approval_chain.is_empty() {
            return Err("Upstream batch must contain at least one office approval in approval_chain".into());
        }
        let chain_json =
            serde_json::to_string(&envelope.approval_chain).unwrap_or_else(|_| "[]".to_string());
        let batch = self
            .ingest_payload(
                envelope.payload,
                source_mode,
                Some(envelope.source_office_code.clone()),
                Some(envelope.source_office_name_ar.clone()),
                "office_approved",
                &chain_json,
                Some(envelope.idempotency_key),
            )
            .await?;

        let _ = self
            .exec(
                "UPDATE ministry_registered_offices SET last_sync_at = $1 WHERE office_code = $2",
                vec![Utc::now().to_rfc3339().into(), envelope.source_office_code.into()],
            )
            .await;

        Ok(batch)
    }

    pub async fn ingest_offline_bundle(&self, zip_bytes: &[u8]) -> Result<IncomingBatchDto, String> {
        let reader = std::io::Cursor::new(zip_bytes);
        let mut archive =
            zip::ZipArchive::new(reader).map_err(|e| format!("Invalid .orbis-sync archive: {e}"))?;
        let mut file = archive
            .by_name("payload.json")
            .map_err(|_| "Missing payload.json in .orbis-sync archive".to_string())?;
        let mut buf = Vec::new();
        std::io::Read::read_to_end(&mut file, &mut buf)
            .map_err(|e| format!("Failed reading payload.json: {e}"))?;

        if let Ok(envelope) = serde_json::from_slice::<UpstreamSyncEnvelope>(&buf) {
            return self.ingest_upstream_envelope(envelope, "offline_upstream_bundle").await;
        }

        let payload: MinistrySyncPayload =
            serde_json::from_slice(&buf).map_err(|e| format!("Invalid payload.json: {e}"))?;
        self.ingest_payload(payload, "offline_bundle", None, None, "pending_review", "[]", None)
            .await
    }

    fn row_to_batch(r: &sea_orm::QueryResult) -> IncomingBatchDto {
        IncomingBatchDto {
            id: r.try_get("", "id").unwrap_or_default(),
            school_code: r.try_get("", "school_code").unwrap_or_default(),
            school_name_ar: r.try_get("", "school_name_ar").unwrap_or_default(),
            period_name: r.try_get("", "period_name").unwrap_or_default(),
            academic_year_name: r.try_get("", "academic_year_name").ok(),
            grades_count: r.try_get("", "grades_count").unwrap_or(0),
            reports_count: r.try_get("", "reports_count").unwrap_or(0),
            payload_hash: r.try_get("", "payload_hash").unwrap_or_default(),
            status: r.try_get("", "status").unwrap_or_default(),
            review_notes: r.try_get("", "review_notes").ok(),
            source_mode: r.try_get("", "source_mode").unwrap_or_default(),
            received_at: r.try_get("", "received_at").unwrap_or_default(),
            reviewed_at: r.try_get("", "reviewed_at").ok(),
            source_office_code: r.try_get::<Option<String>>("", "source_office_code").ok().flatten(),
            source_office_name_ar: r.try_get::<Option<String>>("", "source_office_name_ar").ok().flatten(),
            approval_chain_json: r
                .try_get("", "approval_chain_json")
                .unwrap_or_else(|_| "[]".to_string()),
            upstream_status: r
                .try_get("", "upstream_status")
                .unwrap_or_else(|_| "none".to_string()),
            upstream_synced_at: r.try_get::<Option<String>>("", "upstream_synced_at").ok().flatten(),
            upstream_error: r.try_get::<Option<String>>("", "upstream_error").ok().flatten(),
            idempotency_key: r.try_get::<Option<String>>("", "idempotency_key").ok().flatten(),
        }
    }

    pub async fn ingest_payload(
        &self,
        payload: MinistrySyncPayload,
        source_mode: &str,
        source_office_code: Option<String>,
        source_office_name_ar: Option<String>,
        initial_status: &str,
        approval_chain_json: &str,
        explicit_idem_key: Option<String>,
    ) -> Result<IncomingBatchDto, String> {
        let grades_json = serde_json::to_vec(&payload.grades).unwrap_or_default();
        let mut hasher = Sha256::new();
        hasher.update(&grades_json);
        let computed_hash = hex::encode(hasher.finalize());
        if !payload.payload_hash.is_empty() && computed_hash != payload.payload_hash {
            return Err("Payload SHA-256 checksum mismatch".into());
        }

        let idem_key = explicit_idem_key.unwrap_or_else(|| {
            format!(
                "{}:{}:{}",
                payload.school_code.trim(),
                payload.period_name.trim(),
                computed_hash
            )
        });

        // Idempotent check: return existing batch if identical payload already ingested
        let backend = self.conn.get_database_backend();
        if let Some(existing) = self
            .conn
            .query_one(Statement::from_sql_and_values(
                backend,
                "SELECT id, school_code, school_name_ar, period_name, academic_year_name, grades_count, reports_count, payload_hash, status, review_notes, source_mode, received_at, reviewed_at, source_office_code, source_office_name_ar, approval_chain_json, upstream_status, upstream_synced_at, upstream_error, idempotency_key FROM ministry_incoming_batches WHERE idempotency_key = $1",
                vec![idem_key.clone().into()],
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?
        {
            return Ok(Self::row_to_batch(&existing));
        }

        let batch_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let reviewed_at = if initial_status == "office_approved" {
            Some(now.clone())
        } else {
            None
        };
        let grades_count = payload.grades.len() as i64;
        let reports_count = payload.reports.len() as i64;

        self.exec(
            "INSERT INTO ministry_incoming_batches (id, school_code, school_name_ar, period_name, academic_year_name, grades_count, reports_count, payload_hash, status, source_mode, received_at, reviewed_at, source_office_code, source_office_name_ar, approval_chain_json, upstream_status, idempotency_key) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, 'none', $16)",
            vec![
                batch_id.clone().into(),
                payload.school_code.clone().into(),
                payload.school_name_ar.clone().into(),
                payload.period_name.clone().into(),
                payload.academic_year_name.clone().into(),
                grades_count.into(),
                reports_count.into(),
                computed_hash.clone().into(),
                initial_status.into(),
                source_mode.into(),
                now.clone().into(),
                reviewed_at.clone().into(),
                source_office_code.clone().into(),
                source_office_name_ar.clone().into(),
                approval_chain_json.into(),
                idem_key.clone().into(),
            ],
        )
        .await?;

        for g in &payload.grades {
            self.insert_grade(
                &batch_id,
                &payload.school_code,
                &payload.school_name_ar,
                &payload.period_name,
                source_office_code.as_deref(),
                g,
            )
            .await?;
        }

        for r in &payload.reports {
            self.exec(
                "INSERT INTO ministry_synced_reports (id, batch_id, report_code, title_ar, format, sha256, content_base64) VALUES ($1, $2, $3, $4, $5, $6, $7)",
                vec![
                    Uuid::new_v4().to_string().into(),
                    batch_id.clone().into(),
                    r.report_code.clone().into(),
                    r.title_ar.clone().into(),
                    r.format.clone().into(),
                    r.sha256.clone().into(),
                    r.content_base64.clone().into(),
                ],
            )
            .await?;
        }

        let _ = self
            .exec(
                "UPDATE ministry_registered_schools SET last_sync_at = $1 WHERE school_code = $2",
                vec![now.clone().into(), payload.school_code.clone().into()],
            )
            .await;

        Ok(IncomingBatchDto {
            id: batch_id,
            school_code: payload.school_code,
            school_name_ar: payload.school_name_ar,
            period_name: payload.period_name,
            academic_year_name: payload.academic_year_name,
            grades_count,
            reports_count,
            payload_hash: computed_hash,
            status: initial_status.to_string(),
            review_notes: None,
            source_mode: source_mode.to_string(),
            received_at: now,
            reviewed_at,
            source_office_code,
            source_office_name_ar,
            approval_chain_json: approval_chain_json.to_string(),
            upstream_status: "none".to_string(),
            upstream_synced_at: None,
            upstream_error: None,
            idempotency_key: Some(idem_key),
        })
    }

    async fn insert_grade(
        &self,
        batch_id: &str,
        school_code: &str,
        school_name_ar: &str,
        period_name: &str,
        source_office_code: Option<&str>,
        g: &GradeSyncRecord,
    ) -> Result<(), String> {
        self.exec(
            "INSERT INTO ministry_synced_grades (id, batch_id, school_code, school_name_ar, period_name, student_number, seat_number, student_name_ar, grade_level, section_name, subject_name, score, max_score, percentage, outcome, source_office_code) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)",
            vec![
                Uuid::new_v4().to_string().into(),
                batch_id.into(),
                school_code.into(),
                school_name_ar.into(),
                period_name.into(),
                g.student_number.clone().into(),
                g.seat_number.clone().into(),
                g.student_name_ar.clone().into(),
                g.grade_level.clone().into(),
                g.section_name.clone().into(),
                g.subject_name.clone().into(),
                g.score.into(),
                g.max_score.into(),
                g.percentage.into(),
                g.outcome.clone().into(),
                source_office_code.map(|s| s.to_string()).into(),
            ],
        )
        .await
    }

    pub async fn list_batches(&self) -> Result<Vec<IncomingBatchDto>, String> {
        let backend = self.conn.get_database_backend();
        let rows = self
            .conn
            .query_all(Statement::from_string(
                backend,
                "SELECT id, school_code, school_name_ar, period_name, academic_year_name, grades_count, reports_count, payload_hash, status, review_notes, source_mode, received_at, reviewed_at, source_office_code, source_office_name_ar, approval_chain_json, upstream_status, upstream_synced_at, upstream_error, idempotency_key FROM ministry_incoming_batches ORDER BY received_at DESC",
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?;

        Ok(rows.iter().map(Self::row_to_batch).collect())
    }

    pub async fn get_batch_details(&self, batch_id: &str) -> Result<BatchDetailsDto, String> {
        let backend = self.conn.get_database_backend();
        let row = self
            .conn
            .query_one(Statement::from_sql_and_values(
                backend,
                "SELECT id, school_code, school_name_ar, period_name, academic_year_name, grades_count, reports_count, payload_hash, status, review_notes, source_mode, received_at, reviewed_at, source_office_code, source_office_name_ar, approval_chain_json, upstream_status, upstream_synced_at, upstream_error, idempotency_key FROM ministry_incoming_batches WHERE id = $1",
                vec![batch_id.into()],
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?
            .ok_or_else(|| "Batch not found".to_string())?;

        let batch = Self::row_to_batch(&row);

        let grade_rows = self
            .conn
            .query_all(Statement::from_sql_and_values(
                backend,
                "SELECT id, batch_id, school_code, school_name_ar, period_name, student_number, seat_number, student_name_ar, grade_level, section_name, subject_name, score, max_score, percentage, outcome FROM ministry_synced_grades WHERE batch_id = $1 LIMIT 500",
                vec![batch_id.into()],
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?;

        let grades = grade_rows
            .into_iter()
            .map(|r| SyncedGradeRowDto {
                id: r.try_get("", "id").unwrap_or_default(),
                batch_id: r.try_get("", "batch_id").unwrap_or_default(),
                school_code: r.try_get("", "school_code").unwrap_or_default(),
                school_name_ar: r.try_get("", "school_name_ar").unwrap_or_default(),
                period_name: r.try_get("", "period_name").unwrap_or_default(),
                student_number: r.try_get("", "student_number").unwrap_or_default(),
                seat_number: r.try_get("", "seat_number").ok(),
                student_name_ar: r.try_get("", "student_name_ar").unwrap_or_default(),
                grade_level: r.try_get("", "grade_level").ok(),
                section_name: r.try_get("", "section_name").ok(),
                subject_name: r.try_get("", "subject_name").ok(),
                score: r.try_get("", "score").ok(),
                max_score: r.try_get("", "max_score").ok(),
                percentage: r.try_get("", "percentage").ok(),
                outcome: r.try_get("", "outcome").ok(),
            })
            .collect();

        let report_rows = self
            .conn
            .query_all(Statement::from_sql_and_values(
                backend,
                "SELECT id, batch_id, report_code, title_ar, format, sha256, content_base64 FROM ministry_synced_reports WHERE batch_id = $1",
                vec![batch_id.into()],
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?;

        let reports = report_rows
            .into_iter()
            .map(|r| SyncedReportDto {
                id: r.try_get("", "id").unwrap_or_default(),
                batch_id: r.try_get("", "batch_id").unwrap_or_default(),
                report_code: r.try_get("", "report_code").unwrap_or_default(),
                title_ar: r.try_get("", "title_ar").unwrap_or_default(),
                format: r.try_get("", "format").unwrap_or_default(),
                sha256: r.try_get("", "sha256").unwrap_or_default(),
                content_base64: r.try_get("", "content_base64").unwrap_or_default(),
            })
            .collect();

        Ok(BatchDetailsDto {
            batch,
            grades,
            reports,
        })
    }

    pub async fn review_batch(
        &self,
        batch_id: &str,
        status: &str,
        notes: Option<String>,
        reviewer_username: &str,
    ) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let details = self.get_batch_details(batch_id).await?;
        let mut chain: Vec<ApprovalStepDto> =
            serde_json::from_str(&details.batch.approval_chain_json).unwrap_or_default();

        if status == "approved" {
            let settings = self.get_office_settings().await?;
            chain.push(ApprovalStepDto {
                office_code: settings.office_code,
                office_name_ar: settings.office_name_ar,
                approved_by: reviewer_username.to_string(),
                approved_at: now.clone(),
                role: "office_approver".to_string(),
            });
            let chain_json = serde_json::to_string(&chain).unwrap_or_else(|_| "[]".to_string());
            self.exec(
                "UPDATE ministry_incoming_batches SET status = $1, review_notes = $2, reviewed_at = $3, approval_chain_json = $4 WHERE id = $5",
                vec![
                    status.into(),
                    notes.into(),
                    now.into(),
                    chain_json.into(),
                    batch_id.into(),
                ],
            )
            .await?;

            if settings.auto_forward_upstream
                && settings
                    .upstream_url
                    .as_deref()
                    .map(|u| !u.trim().is_empty())
                    .unwrap_or(false)
            {
                let _ = self.queue_upstream_forward(batch_id).await;
            }
            return Ok(());
        }

        self.exec(
            "UPDATE ministry_incoming_batches SET status = $1, review_notes = $2, reviewed_at = $3 WHERE id = $4",
            vec![
                status.into(),
                notes.into(),
                now.into(),
                batch_id.into(),
            ],
        )
        .await
    }

    pub async fn queue_upstream_forward(&self, batch_id: &str) -> Result<(), String> {
        let details = self.get_batch_details(batch_id).await?;
        if details.batch.status != "approved" && details.batch.status != "office_approved" {
            return Err("Only approved batches can be forwarded upstream".into());
        }
        let settings = self.get_office_settings().await?;
        if settings
            .upstream_url
            .as_deref()
            .map(|u| u.trim().is_empty())
            .unwrap_or(true)
        {
            return Err("Upstream server URL is not configured".into());
        }
        let now = Utc::now().to_rfc3339();
        let outbox_id = Uuid::new_v4().to_string();
        self.exec(
            "INSERT INTO ministry_sync_outbox (id, batch_id, status, attempts, last_error, next_retry_at, created_at) VALUES ($1, $2, 'queued', 0, NULL, $3, $3) ON CONFLICT(batch_id) DO UPDATE SET status = 'queued', last_error = NULL, next_retry_at = $3",
            vec![outbox_id.into(), batch_id.into(), now.into()],
        )
        .await?;
        self.exec(
            "UPDATE ministry_incoming_batches SET upstream_status = 'queued', upstream_error = NULL WHERE id = $1",
            vec![batch_id.into()],
        )
        .await
    }

    pub async fn build_upstream_envelope(&self, batch_id: &str) -> Result<UpstreamSyncEnvelope, String> {
        let details = self.get_batch_details(batch_id).await?;
        if details.batch.status != "approved" && details.batch.status != "office_approved" {
            return Err("Batch must be approved before building upstream envelope".into());
        }
        let settings = self.get_office_settings().await?;
        let mut chain: Vec<ApprovalStepDto> =
            serde_json::from_str(&details.batch.approval_chain_json).unwrap_or_default();
        if chain.is_empty() {
            chain.push(ApprovalStepDto {
                office_code: settings.office_code.clone(),
                office_name_ar: settings.office_name_ar.clone(),
                approved_by: "office".to_string(),
                approved_at: details
                    .batch
                    .reviewed_at
                    .clone()
                    .unwrap_or_else(|| Utc::now().to_rfc3339()),
                role: "office_approver".to_string(),
            });
        }

        let grades: Vec<GradeSyncRecord> = details
            .grades
            .into_iter()
            .map(|g| GradeSyncRecord {
                snapshot_id: Uuid::parse_str(&g.id).unwrap_or_else(|_| Uuid::new_v4()),
                student_id: Uuid::new_v4(),
                student_number: g.student_number,
                national_id: None,
                seat_number: g.seat_number,
                student_name: g.student_name_ar.clone(),
                student_name_ar: g.student_name_ar,
                section_name: g.section_name,
                grade_level: g.grade_level,
                subject_name: g.subject_name,
                result_type: "final".to_string(),
                result_key: "final".to_string(),
                score: g.score,
                max_score: g.max_score,
                percentage: g.percentage,
                grade_label: None,
                outcome: g.outcome,
                policy_version: 1,
                revision: 1,
                approved_at: None,
                payload: serde_json::json!({}),
            })
            .collect();

        let reports = details
            .reports
            .into_iter()
            .map(|r| orbis_domain::entities::ministry_sync::ReportSyncAttachment {
                report_code: r.report_code,
                title: r.title_ar.clone(),
                title_ar: r.title_ar,
                format: r.format,
                sha256: r.sha256,
                content_base64: r.content_base64,
            })
            .collect();

        let grades_json = serde_json::to_vec(&grades).unwrap_or_default();
        let mut hasher = Sha256::new();
        hasher.update(&grades_json);
        let computed_hash = hex::encode(hasher.finalize());

        let payload = MinistrySyncPayload {
            schema_version: "1.0".to_string(),
            batch_id: Uuid::parse_str(&details.batch.id).unwrap_or_else(|_| Uuid::new_v4()),
            school_code: details.batch.school_code.clone(),
            school_name: details.batch.school_name_ar.clone(),
            school_name_ar: details.batch.school_name_ar.clone(),
            country_code: None,
            region_name: None,
            license_number: None,
            office_code: settings.office_code.clone(),
            period_id: Uuid::new_v4(),
            period_name: details.batch.period_name.clone(),
            academic_year_name: details.batch.academic_year_name.clone(),
            generated_at: Utc::now(),
            grades,
            reports,
            payload_hash: computed_hash,
        };

        let idempotency_key = details.batch.idempotency_key.unwrap_or_else(|| {
            format!(
                "{}:{}:{}",
                details.batch.school_code, details.batch.period_name, details.batch.payload_hash
            )
        });

        Ok(UpstreamSyncEnvelope {
            source_office_code: settings.office_code,
            source_office_name_ar: settings.office_name_ar,
            idempotency_key,
            approval_chain: chain,
            payload,
        })
    }

    pub async fn export_upstream_bundle(&self, batch_id: &str) -> Result<Vec<u8>, String> {
        let envelope = self.build_upstream_envelope(batch_id).await?;
        let json_bytes = serde_json::to_vec_pretty(&envelope)
            .map_err(|e| format!("Failed serializing upstream bundle: {e}"))?;
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let mut zip_writer = zip::ZipWriter::new(&mut cursor);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            zip_writer
                .start_file("payload.json", options)
                .map_err(|e| format!("Zip start_file error: {e}"))?;
            std::io::Write::write_all(&mut zip_writer, &json_bytes)
                .map_err(|e| format!("Zip write error: {e}"))?;
            zip_writer
                .finish()
                .map_err(|e| format!("Zip finish error: {e}"))?;
        }
        Ok(cursor.into_inner())
    }

    pub async fn list_due_outbox_batch_ids(&self) -> Result<Vec<(String, i64)>, String> {
        let backend = self.conn.get_database_backend();
        let now = Utc::now().to_rfc3339();
        let rows = self
            .conn
            .query_all(Statement::from_sql_and_values(
                backend,
                "SELECT batch_id, attempts FROM ministry_sync_outbox WHERE status = 'queued' AND next_retry_at <= $1 ORDER BY created_at ASC LIMIT 20",
                vec![now.into()],
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?;

        Ok(rows
            .into_iter()
            .filter_map(|r| {
                let bid: String = r.try_get("", "batch_id").ok()?;
                let attempts: i64 = r.try_get("", "attempts").unwrap_or(0);
                Some((bid, attempts))
            })
            .collect())
    }

    pub async fn mark_outbox_synced(&self, batch_id: &str) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        self.exec(
            "UPDATE ministry_sync_outbox SET status = 'synced', synced_at = $1, last_error = NULL WHERE batch_id = $2",
            vec![now.clone().into(), batch_id.into()],
        )
        .await?;
        self.exec(
            "UPDATE ministry_incoming_batches SET upstream_status = 'synced', upstream_synced_at = $1, upstream_error = NULL WHERE id = $2",
            vec![now.into(), batch_id.into()],
        )
        .await
    }

    pub async fn mark_outbox_failed(&self, batch_id: &str, err: &str, prev_attempts: i64) -> Result<(), String> {
        let next_attempts = prev_attempts + 1;
        let backoff_secs = (30 * (1i64 << next_attempts.min(5))).min(1800);
        let next_retry = (Utc::now() + Duration::seconds(backoff_secs)).to_rfc3339();
        let next_status = if next_attempts >= 8 { "failed" } else { "queued" };
        self.exec(
            "UPDATE ministry_sync_outbox SET status = $1, attempts = $2, last_error = $3, next_retry_at = $4 WHERE batch_id = $5",
            vec![
                next_status.into(),
                next_attempts.into(),
                err.into(),
                next_retry.into(),
                batch_id.into(),
            ],
        )
        .await?;
        self.exec(
            "UPDATE ministry_incoming_batches SET upstream_status = $1, upstream_error = $2 WHERE id = $3",
            vec![next_status.into(), err.into(), batch_id.into()],
        )
        .await
    }

    pub async fn search_grades(&self, query: &str) -> Result<Vec<SyncedGradeRowDto>, String> {
        let backend = self.conn.get_database_backend();
        let pattern = format!("%{}%", query.trim());
        let rows = self
            .conn
            .query_all(Statement::from_sql_and_values(
                backend,
                "SELECT id, batch_id, school_code, school_name_ar, period_name, student_number, seat_number, student_name_ar, grade_level, section_name, subject_name, score, max_score, percentage, outcome FROM ministry_synced_grades WHERE student_name_ar LIKE $1 OR student_number LIKE $1 OR seat_number LIKE $1 OR school_name_ar LIKE $1 LIMIT 100",
                vec![pattern.into()],
            ))
            .await
            .map_err(|e| format!("DB error: {e}"))?;

        Ok(rows
            .into_iter()
            .map(|r| SyncedGradeRowDto {
                id: r.try_get("", "id").unwrap_or_default(),
                batch_id: r.try_get("", "batch_id").unwrap_or_default(),
                school_code: r.try_get("", "school_code").unwrap_or_default(),
                school_name_ar: r.try_get("", "school_name_ar").unwrap_or_default(),
                period_name: r.try_get("", "period_name").unwrap_or_default(),
                student_number: r.try_get("", "student_number").unwrap_or_default(),
                seat_number: r.try_get("", "seat_number").ok(),
                student_name_ar: r.try_get("", "student_name_ar").unwrap_or_default(),
                grade_level: r.try_get("", "grade_level").ok(),
                section_name: r.try_get("", "section_name").ok(),
                subject_name: r.try_get("", "subject_name").ok(),
                score: r.try_get("", "score").ok(),
                max_score: r.try_get("", "max_score").ok(),
                percentage: r.try_get("", "percentage").ok(),
                outcome: r.try_get("", "outcome").ok(),
            })
            .collect())
    }

    pub async fn export_backup(&self) -> Result<serde_json::Value, String> {
        let settings = self.get_office_settings().await?;
        let schools = self.list_schools().await?;
        let batches = self.list_batches().await?;
        let mut all_grades = Vec::new();
        let mut all_reports = Vec::new();
        for b in &batches {
            if let Ok(details) = self.get_batch_details(&b.id).await {
                all_grades.extend(details.grades);
                all_reports.extend(details.reports);
            }
        }
        let audit_logs = self.list_audit_logs(250).await?;
        let license = self.get_license_status().await.ok();

        Ok(serde_json::json!({
            "format": "orbis-ministry-backup-v1",
            "exported_at": Utc::now().to_rfc3339(),
            "office_settings": settings,
            "schools": schools,
            "batches": batches,
            "grades": all_grades,
            "reports": all_reports,
            "audit_logs": audit_logs,
            "license": license,
        }))
    }

    pub async fn restore_backup(&self, snapshot: serde_json::Value) -> Result<(), String> {
        let fmt = snapshot
            .get("format")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        if fmt != "orbis-ministry-backup-v1" {
            return Err("Invalid backup file format".into());
        }

        if let Some(settings_val) = snapshot.get("office_settings") {
            let dto: OfficeSettingsDto = serde_json::from_value(settings_val.clone())
                .map_err(|e| format!("Invalid office_settings in backup: {e}"))?;
            self.save_office_settings(&dto).await?;
        }

        self.exec("DELETE FROM ministry_synced_reports", vec![]).await?;
        self.exec("DELETE FROM ministry_synced_grades", vec![]).await?;
        self.exec("DELETE FROM ministry_incoming_batches", vec![]).await?;
        self.exec("DELETE FROM ministry_registered_schools", vec![]).await?;

        if let Some(schools_val) = snapshot.get("schools") {
            let schools: Vec<RegisteredSchoolDto> = serde_json::from_value(schools_val.clone())
                .map_err(|e| format!("Invalid schools in backup: {e}"))?;
            for s in schools {
                self.exec(
                    "INSERT INTO ministry_registered_schools (id, school_code, name_ar, name, sync_secret, status, last_sync_at, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
                    vec![
                        s.id.into(),
                        s.school_code.into(),
                        s.name_ar.into(),
                        s.name.into(),
                        s.sync_secret.into(),
                        s.status.into(),
                        s.last_sync_at.into(),
                        s.created_at.into(),
                    ],
                )
                .await?;
            }
        }

        if let Some(batches_val) = snapshot.get("batches") {
            let batches: Vec<IncomingBatchDto> = serde_json::from_value(batches_val.clone())
                .map_err(|e| format!("Invalid batches in backup: {e}"))?;
            for b in batches {
                self.exec(
                    "INSERT INTO ministry_incoming_batches (id, school_code, school_name_ar, period_name, academic_year_name, grades_count, reports_count, payload_hash, status, review_notes, source_mode, received_at, reviewed_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
                    vec![
                        b.id.into(),
                        b.school_code.into(),
                        b.school_name_ar.into(),
                        b.period_name.into(),
                        b.academic_year_name.into(),
                        b.grades_count.into(),
                        b.reports_count.into(),
                        b.payload_hash.into(),
                        b.status.into(),
                        b.review_notes.into(),
                        b.source_mode.into(),
                        b.received_at.into(),
                        b.reviewed_at.into(),
                    ],
                )
                .await?;
            }
        }

        if let Some(grades_val) = snapshot.get("grades") {
            let grades: Vec<SyncedGradeRowDto> = serde_json::from_value(grades_val.clone())
                .map_err(|e| format!("Invalid grades in backup: {e}"))?;
            for g in grades {
                self.exec(
                    "INSERT INTO ministry_synced_grades (id, batch_id, school_code, school_name_ar, period_name, student_number, seat_number, student_name_ar, grade_level, section_name, subject_name, score, max_score, percentage, outcome) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
                    vec![
                        g.id.into(),
                        g.batch_id.into(),
                        g.school_code.into(),
                        g.school_name_ar.into(),
                        g.period_name.into(),
                        g.student_number.into(),
                        g.seat_number.into(),
                        g.student_name_ar.into(),
                        g.grade_level.into(),
                        g.section_name.into(),
                        g.subject_name.into(),
                        g.score.into(),
                        g.max_score.into(),
                        g.percentage.into(),
                        g.outcome.into(),
                    ],
                )
                .await?;
            }
        }

        if let Some(reports_val) = snapshot.get("reports") {
            let reports: Vec<SyncedReportDto> = serde_json::from_value(reports_val.clone())
                .map_err(|e| format!("Invalid reports in backup: {e}"))?;
            for r in reports {
                self.exec(
                    "INSERT INTO ministry_synced_reports (id, batch_id, report_code, title_ar, format, sha256, content_base64) VALUES ($1, $2, $3, $4, $5, $6, $7)",
                    vec![
                        r.id.into(),
                        r.batch_id.into(),
                        r.report_code.into(),
                        r.title_ar.into(),
                        r.format.into(),
                        r.sha256.into(),
                        r.content_base64.into(),
                    ],
                )
                .await?;
            }
        }

        Ok(())
    }

    pub async fn get_analytics_overview(
        &self,
        school_code: Option<&str>,
        office_code: Option<&str>,
        period_name: Option<&str>,
        grade_level: Option<&str>,
        subject_name: Option<&str>,
    ) -> Result<AnalyticsOverviewDto, String> {
        let backend = self.conn.get_database_backend();

        let sc = school_code.unwrap_or("").trim().to_string();
        let oc = office_code.unwrap_or("").trim().to_string();
        let pn = period_name.unwrap_or("").trim().to_string();
        let gl = grade_level.unwrap_or("").trim().to_string();
        let sn = subject_name.unwrap_or("").trim().to_string();

        let where_clause = "WHERE ($1 = '' OR school_code = $1) AND ($2 = '' OR COALESCE(source_office_code, '') = $2) AND ($3 = '' OR period_name = $3) AND ($4 = '' OR COALESCE(grade_level, '') = $4) AND ($5 = '' OR COALESCE(subject_name, '') = $5)";
        let filter_vals: Vec<sea_orm::Value> =
            vec![sc.clone().into(), oc.clone().into(), pn.clone().into(), gl.clone().into(), sn.clone().into()];

        let summary_sql = format!(
            "SELECT
                COUNT(DISTINCT student_number) AS total_students,
                COUNT(*) AS total_records,
                COALESCE(AVG(COALESCE(percentage, CASE WHEN max_score > 0 THEN (score * 100.0 / max_score) ELSE score END)), 0.0) AS avg_pct,
                COALESCE(AVG(CASE WHEN COALESCE(percentage, CASE WHEN max_score > 0 THEN (score * 100.0 / max_score) ELSE score END) >= 50.0 THEN 100.0 ELSE 0.0 END), 0.0) AS pass_rate,
                COALESCE(AVG(CASE WHEN COALESCE(percentage, CASE WHEN max_score > 0 THEN (score * 100.0 / max_score) ELSE score END) >= 90.0 THEN 100.0 ELSE 0.0 END), 0.0) AS excellence_rate,
                COALESCE(AVG(CASE WHEN COALESCE(percentage, CASE WHEN max_score > 0 THEN (score * 100.0 / max_score) ELSE score END) < 50.0 THEN 100.0 ELSE 0.0 END), 0.0) AS at_risk_rate
            FROM ministry_synced_grades {where_clause}"
        );
        let summary_row = self
            .conn
            .query_one(Statement::from_sql_and_values(backend, &summary_sql, filter_vals.clone()))
            .await
            .map_err(|e| format!("Analytics summary error: {e}"))?;

        let total_students: i64 = summary_row.as_ref().and_then(|r| r.try_get("", "total_students").ok()).unwrap_or(0);
        let total_records: i64 = summary_row.as_ref().and_then(|r| r.try_get("", "total_records").ok()).unwrap_or(0);
        let avg_percentage: f64 = summary_row.as_ref().and_then(|r| r.try_get("", "avg_pct").ok()).unwrap_or(0.0);
        let pass_rate: f64 = summary_row.as_ref().and_then(|r| r.try_get("", "pass_rate").ok()).unwrap_or(0.0);
        let excellence_rate: f64 = summary_row.as_ref().and_then(|r| r.try_get("", "excellence_rate").ok()).unwrap_or(0.0);
        let at_risk_rate: f64 = summary_row.as_ref().and_then(|r| r.try_get("", "at_risk_rate").ok()).unwrap_or(0.0);
        let intelligence_index = if total_records == 0 {
            0.0
        } else {
            (avg_percentage * 0.45 + pass_rate * 0.35 + excellence_rate * 0.20).min(100.0)
        };

        let counts_row = self
            .conn
            .query_one(Statement::from_string(
                backend,
                "SELECT
                    (SELECT COUNT(*) FROM ministry_registered_schools) AS total_schools,
                    (SELECT COUNT(*) FROM ministry_incoming_batches) AS total_batches,
                    (SELECT COUNT(*) FROM ministry_incoming_batches WHERE status = 'approved') AS approved_batches,
                    (SELECT COUNT(*) FROM ministry_incoming_batches WHERE status != 'approved' AND status != 'rejected') AS pending_batches",
            ))
            .await
            .map_err(|e| format!("Analytics counts error: {e}"))?;

        let total_schools: i64 = counts_row.as_ref().and_then(|r| r.try_get("", "total_schools").ok()).unwrap_or(0);
        let total_batches: i64 = counts_row.as_ref().and_then(|r| r.try_get("", "total_batches").ok()).unwrap_or(0);
        let approved_batches: i64 = counts_row.as_ref().and_then(|r| r.try_get("", "approved_batches").ok()).unwrap_or(0);
        let pending_batches: i64 = counts_row.as_ref().and_then(|r| r.try_get("", "pending_batches").ok()).unwrap_or(0);

        let school_sql = format!(
            "SELECT
                school_code,
                MAX(school_name_ar) AS school_name_ar,
                COUNT(DISTINCT student_number) AS students_count,
                COUNT(*) AS records_count,
                COALESCE(AVG(COALESCE(percentage, CASE WHEN max_score > 0 THEN (score * 100.0 / max_score) ELSE score END)), 0.0) AS avg_pct,
                COALESCE(AVG(CASE WHEN COALESCE(percentage, CASE WHEN max_score > 0 THEN (score * 100.0 / max_score) ELSE score END) >= 50.0 THEN 100.0 ELSE 0.0 END), 0.0) AS pass_rate,
                COALESCE(AVG(CASE WHEN COALESCE(percentage, CASE WHEN max_score > 0 THEN (score * 100.0 / max_score) ELSE score END) >= 90.0 THEN 100.0 ELSE 0.0 END), 0.0) AS excellence_rate
            FROM ministry_synced_grades {where_clause}
            GROUP BY school_code
            ORDER BY avg_pct DESC
            LIMIT 100"
        );
        let school_rows = self
            .conn
            .query_all(Statement::from_sql_and_values(backend, &school_sql, filter_vals.clone()))
            .await
            .map_err(|e| format!("Analytics school ranking error: {e}"))?;

        let school_rankings = school_rows
            .into_iter()
            .map(|r| {
                let code: String = r.try_get("", "school_code").unwrap_or_default();
                SchoolRankingRowDto {
                    id: code.clone(),
                    school_code: code,
                    school_name_ar: r.try_get("", "school_name_ar").unwrap_or_default(),
                    students_count: r.try_get("", "students_count").unwrap_or(0),
                    records_count: r.try_get("", "records_count").unwrap_or(0),
                    avg_percentage: r.try_get("", "avg_pct").unwrap_or(0.0),
                    pass_rate: r.try_get("", "pass_rate").unwrap_or(0.0),
                    excellence_rate: r.try_get("", "excellence_rate").unwrap_or(0.0),
                }
            })
            .collect();

        let subject_sql = format!(
            "SELECT
                COALESCE(NULLIF(subject_name, ''), '—') AS subj,
                COUNT(*) AS records_count,
                COALESCE(AVG(COALESCE(percentage, CASE WHEN max_score > 0 THEN (score * 100.0 / max_score) ELSE score END)), 0.0) AS avg_pct,
                COALESCE(AVG(CASE WHEN COALESCE(percentage, CASE WHEN max_score > 0 THEN (score * 100.0 / max_score) ELSE score END) >= 50.0 THEN 100.0 ELSE 0.0 END), 0.0) AS pass_rate,
                COALESCE(AVG(CASE WHEN COALESCE(percentage, CASE WHEN max_score > 0 THEN (score * 100.0 / max_score) ELSE score END) >= 90.0 THEN 100.0 ELSE 0.0 END), 0.0) AS excellence_rate
            FROM ministry_synced_grades {where_clause}
            GROUP BY subj
            ORDER BY avg_pct DESC
            LIMIT 100"
        );
        let subject_rows = self
            .conn
            .query_all(Statement::from_sql_and_values(backend, &subject_sql, filter_vals))
            .await
            .map_err(|e| format!("Analytics subject breakdown error: {e}"))?;

        let subject_breakdown = subject_rows
            .into_iter()
            .map(|r| {
                let subj: String = r.try_get("", "subj").unwrap_or_default();
                SubjectBreakdownRowDto {
                    id: subj.clone(),
                    subject_name: subj,
                    records_count: r.try_get("", "records_count").unwrap_or(0),
                    avg_percentage: r.try_get("", "avg_pct").unwrap_or(0.0),
                    pass_rate: r.try_get("", "pass_rate").unwrap_or(0.0),
                    excellence_rate: r.try_get("", "excellence_rate").unwrap_or(0.0),
                }
            })
            .collect();

        let distinct_list = |col: &str| {
            let sql = format!("SELECT DISTINCT {col} AS val FROM ministry_synced_grades WHERE {col} IS NOT NULL AND {col} != '' ORDER BY {col} LIMIT 200");
            async move {
                self.conn
                    .query_all(Statement::from_string(backend, sql))
                    .await
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|r| r.try_get::<String>("", "val").ok())
                    .collect::<Vec<_>>()
            }
        };

        let (filter_schools, filter_offices, filter_periods, filter_levels, filter_subjects) = tokio::join!(
            distinct_list("school_code"),
            distinct_list("source_office_code"),
            distinct_list("period_name"),
            distinct_list("grade_level"),
            distinct_list("subject_name"),
        );

        Ok(AnalyticsOverviewDto {
            total_schools,
            total_batches,
            approved_batches,
            pending_batches,
            total_students,
            total_records,
            avg_percentage,
            pass_rate,
            excellence_rate,
            at_risk_rate,
            intelligence_index,
            filter_schools,
            filter_offices,
            filter_periods,
            filter_levels,
            filter_subjects,
            school_rankings,
            subject_breakdown,
        })
    }
}
