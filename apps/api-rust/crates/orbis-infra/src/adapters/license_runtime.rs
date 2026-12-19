//! License runtime — Mulverse Platform license verification, activation, and local state management.
//!
//! This is the core implementation of the `LicenseRuntime` port.
//! It handles:
//! - Ed25519 signature verification of signed entitlements
//! - Local license state persistence
//! - Trial management
//! - Clock rollback detection
//! - Background sync scheduling
//!
//! The runtime operates offline-first: network failures never cause license failures.

use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use async_trait::async_trait;
use base64::Engine;
use chrono::Utc;
use ed25519_dalek::{Signature, Signer, Verifier, VerifyingKey};
use orbis_app::ports::license::LicenseRuntime;
use orbis_domain::entities::license::*;
use orbis_domain::errors::DomainError;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, RwLock};
use tokio::sync::{Mutex, Notify};
use tracing::{debug, error, info, warn};
use uuid::Uuid;
use zeroize::Zeroizing;

use super::mulverse_client::MulverseClient;
use super::mulverse_client::{
    ClaimProductKeyRequest, MulverseApiError, RefreshTrialRequest, RegisterTrialRequest,
    TrialChallenge, TrialCustomerProfile as MulverseTrialCustomerProfile,
    TrialRegistrationResponse,
};
use super::trial_device_identity;

// ═══════════════════════════════════════════════════════════════
// EMBEDDED PUBLIC KEY — Compile-time Ed25519 verification key
// ═══════════════════════════════════════════════════════════════

/// Current production verification key; release builds must override it explicitly.
const DEFAULT_PUBLIC_KEY_B64: &str = "AVyDbeWL6/4Dwl4LwuqeyaXigGwKEyAMbxFk1swPwQo=";
const BUILD_PUBLIC_KEY_B64: Option<&str> = option_env!("MULVERSE_LICENSE_PUBLIC_KEY_B64");

/// Key ID for the current production public key.
const DEFAULT_KEY_ID: &str = "c1208ae1-6d8f-49bf-adb0-5c639c47c3a5";
const BUILD_KEY_ID: Option<&str> = option_env!("MULVERSE_LICENSE_KEY_ID");

// ═══════════════════════════════════════════════════════════════
// LICENSE FILE PATHS
// ═══════════════════════════════════════════════════════════════

/// Neutral internal storage filename for encrypted license state.
pub const LICENSE_SNAPSHOT_FILE: &str = ".orbis.dat";
const SNAPSHOT_ENVELOPE_VERSION: u32 = 1;
const SNAPSHOT_ENVELOPE_ALG: &str = "AES-256-GCM";
const SNAPSHOT_AAD: &[u8] = b"orbis-license-snapshot-v1";

#[derive(Debug, Serialize, Deserialize)]
struct EncryptedSnapshotEnvelope {
    v: u32,
    alg: String,
    nonce: String,
    ciphertext: String,
}

fn current_machine_label() -> Option<String> {
    let platform_arch = format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH);
    match hostname::get()
        .ok()
        .and_then(|value| value.into_string().ok())
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
    {
        Some(host) => Some(format!("{host} ({platform_arch})")),
        None => Some(platform_arch),
    }
}

enum TrialSyncError {
    Api(MulverseApiError),
    Domain(DomainError),
}

// ═══════════════════════════════════════════════════════════════
// OFFLINE CRYPTOGRAPHIC VERIFICATION (Contract Section 7)
// ═══════════════════════════════════════════════════════════════

/// يتحقق من صحة الترخيص محلياً بدون إنترنت
pub fn verify_offline_license(
    signed_doc: &SignedEntitlement,
    public_key_base64: &str,
    current_installation_id: &str,
) -> Result<bool, LicenseVerificationError> {
    if signed_doc.v != 1 || signed_doc.alg != "Ed25519" {
        return Err(LicenseVerificationError::InvalidPayload);
    }

    // 1. فحص تطابق معرف التثبيت للجهاز
    if signed_doc.payload.installation_id != current_installation_id {
        return Err(LicenseVerificationError::InstallationIdMismatch);
    }

    // 2. فحص تطابق معرف المنتج
    if signed_doc.payload.product_id != CANONICAL_PRODUCT_ID {
        return Err(LicenseVerificationError::ProductMismatch);
    }

    // 3. التحقق من التوقيع التشفيري Ed25519
    let pub_key_bytes = base64::engine::general_purpose::STANDARD
        .decode(public_key_base64)
        .map_err(|_| LicenseVerificationError::InvalidPublicKey)?;

    let verifying_key = VerifyingKey::from_bytes(
        pub_key_bytes
            .as_slice()
            .try_into()
            .map_err(|_| LicenseVerificationError::InvalidPublicKey)?,
    )
    .map_err(|_| LicenseVerificationError::InvalidPublicKey)?;

    let serialized_payload = serde_json::to_string(&signed_doc.payload)
        .map_err(|_| LicenseVerificationError::InvalidPayload)?;

    let sig_bytes = base64::engine::general_purpose::STANDARD
        .decode(&signed_doc.sig)
        .map_err(|_| LicenseVerificationError::InvalidSignatureEncoding)?;

    let signature = Signature::from_slice(&sig_bytes)
        .map_err(|_| LicenseVerificationError::InvalidSignatureEncoding)?;

    if verifying_key
        .verify(serialized_payload.as_bytes(), &signature)
        .is_err()
    {
        let legacy_payload = signed_doc
            .payload
            .serialize_legacy_signature_payload()
            .map_err(|_| LicenseVerificationError::InvalidPayload)?;
        verifying_key
            .verify(legacy_payload.as_bytes(), &signature)
            .map_err(|_| LicenseVerificationError::TamperedLicenseSignature)?;
    }

    Ok(true)
}

// ═══════════════════════════════════════════════════════════════
// MULVERSE LICENSE RUNTIME
// ═══════════════════════════════════════════════════════════════

/// The Mulverse license runtime — implements the `LicenseRuntime` port.
pub struct MulverseLicenseRuntime {
    /// Application data directory for persisting license state.
    app_data_dir: PathBuf,
    /// The current license snapshot (thread-safe mutable state).
    snapshot: RwLock<LicenseSnapshot>,
    /// Application version string.
    app_version: String,
    /// Mulverse Platform HTTP client.
    mulverse_client: MulverseClient,
    /// Trial policy configuration.
    trial_policy: TrialPolicy,
    /// Public keys pinned into the application build (kid → base64 public key).
    trusted_keys: Vec<(String, String)>,
    /// OS-keyring-backed 256-bit key for encrypting the persisted license snapshot.
    snapshot_key: Zeroizing<[u8; 32]>,
    use_headless_file_store: bool,
    lifecycle_lock: Mutex<()>,
    boot_utc: chrono::DateTime<Utc>,
    boot_instant: std::time::Instant,
    sync_notify: Arc<Notify>,
    last_online_wake_epoch: AtomicI64,
}

impl MulverseLicenseRuntime {
    /// Create a new license runtime using the OS keyring when available.
    pub fn new(
        app_data_dir: &Path,
        app_version: &str,
        mulverse_base_url: Option<&str>,
    ) -> Result<Self, String> {
        trial_device_identity::migrate_legacy_license_store(app_data_dir);
        let installation_id = trial_device_identity::load_or_create_installation_id(app_data_dir)?;
        Self::build(
            app_data_dir,
            app_version,
            mulverse_base_url,
            installation_id,
            false,
        )
    }

    /// Create a new license runtime that strictly reads/writes identity and snapshot
    /// encryption keys inside `app_data_dir` (for CLI management of Docker/systemd targets).
    pub fn new_headless(
        app_data_dir: &Path,
        app_version: &str,
        mulverse_base_url: Option<&str>,
    ) -> Result<Self, String> {
        trial_device_identity::migrate_legacy_license_store(app_data_dir);
        let installation_id =
            trial_device_identity::load_or_create_installation_id_headless(app_data_dir)?;
        Self::build(
            app_data_dir,
            app_version,
            mulverse_base_url,
            installation_id,
            true,
        )
    }

    fn build(
        app_data_dir: &Path,
        app_version: &str,
        mulverse_base_url: Option<&str>,
        installation_id: String,
        use_headless_file_store: bool,
    ) -> Result<Self, String> {
        let mulverse_client = match mulverse_base_url {
            Some(url) => MulverseClient::with_base_url(url)?,
            None => MulverseClient::new()?,
        };

        let initial_snapshot =
            LicenseSnapshot::new_unavailable(installation_id, app_version.to_string());

        let public_key = BUILD_PUBLIC_KEY_B64
            .filter(|key| !key.trim().is_empty())
            .unwrap_or(DEFAULT_PUBLIC_KEY_B64);
        let key_id = BUILD_KEY_ID
            .filter(|key_id| !key_id.trim().is_empty())
            .unwrap_or(DEFAULT_KEY_ID);
        let trusted_keys = vec![(key_id.to_string(), public_key.to_string())];

        let snapshot_key = if use_headless_file_store {
            trial_device_identity::load_or_create_snapshot_key_headless(app_data_dir)?
        } else {
            trial_device_identity::load_or_create_snapshot_key(app_data_dir)?
        };

        Ok(Self {
            app_data_dir: app_data_dir.to_path_buf(),
            snapshot: RwLock::new(initial_snapshot),
            app_version: app_version.to_string(),
            mulverse_client,
            trial_policy: TrialPolicy::default(),
            trusted_keys,
            snapshot_key,
            use_headless_file_store,
            lifecycle_lock: Mutex::new(()),
            boot_utc: Utc::now(),
            boot_instant: std::time::Instant::now(),
            sync_notify: Arc::new(Notify::new()),
            last_online_wake_epoch: AtomicI64::new(0),
        })
    }

    /// Persist the current snapshot to disk encrypted with AES-256-GCM.
    fn persist_snapshot(&self, snapshot: &LicenseSnapshot) -> Result<(), DomainError> {
        let path = self.app_data_dir.join(LICENSE_SNAPSHOT_FILE);

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                DomainError::Internal(format!("Failed to create license directory: {e}"))
            })?;
        }

        let plaintext = serde_json::to_vec(snapshot).map_err(|e| {
            DomainError::Internal(format!("Failed to serialize license snapshot: {e}"))
        })?;

        let cipher = Aes256Gcm::new_from_slice(&*self.snapshot_key).map_err(|e| {
            DomainError::Internal(format!("Failed to initialize snapshot cipher: {e}"))
        })?;
        let mut nonce_bytes = [0_u8; 12];
        rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(
                nonce,
                Payload {
                    msg: &plaintext,
                    aad: SNAPSHOT_AAD,
                },
            )
            .map_err(|e| {
                DomainError::Internal(format!("Failed to encrypt license snapshot: {e}"))
            })?;

        let envelope = EncryptedSnapshotEnvelope {
            v: SNAPSHOT_ENVELOPE_VERSION,
            alg: SNAPSHOT_ENVELOPE_ALG.to_owned(),
            nonce: base64::engine::general_purpose::STANDARD.encode(nonce_bytes),
            ciphertext: base64::engine::general_purpose::STANDARD.encode(ciphertext),
        };
        let encoded = serde_json::to_string(&envelope).map_err(|e| {
            DomainError::Internal(format!("Failed to encode encrypted license snapshot: {e}"))
        })?;

        let tmp_path = path.with_extension("dat.tmp");
        std::fs::write(&tmp_path, encoded)
            .map_err(|e| DomainError::Internal(format!("Failed to write license snapshot: {e}")))?;
        std::fs::rename(&tmp_path, &path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp_path);
            DomainError::Internal(format!("Failed to finalize license snapshot: {e}"))
        })?;

        debug!("Encrypted license snapshot persisted to {:?}", path);
        Ok(())
    }

    /// Load the persisted snapshot from disk (encrypted AES-256-GCM or plaintext on first upgrade).
    fn load_persisted_snapshot(&self) -> Option<LicenseSnapshot> {
        let path = self.app_data_dir.join(LICENSE_SNAPSHOT_FILE);
        if !path.exists() {
            return None;
        }

        let raw = match std::fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(e) => {
                warn!("Failed to read license snapshot: {e}");
                return None;
            }
        };

        if let Ok(envelope) = serde_json::from_str::<EncryptedSnapshotEnvelope>(&raw) {
            if envelope.v != SNAPSHOT_ENVELOPE_VERSION || envelope.alg != SNAPSHOT_ENVELOPE_ALG {
                warn!(
                    version = envelope.v,
                    alg = %envelope.alg,
                    "Unsupported encrypted license snapshot format"
                );
                return None;
            }

            let nonce_bytes =
                match base64::engine::general_purpose::STANDARD.decode(&envelope.nonce) {
                    Ok(bytes) if bytes.len() == 12 => bytes,
                    _ => {
                        warn!("Encrypted license snapshot has an invalid nonce");
                        return None;
                    }
                };
            let ciphertext =
                match base64::engine::general_purpose::STANDARD.decode(&envelope.ciphertext) {
                    Ok(bytes) => bytes,
                    Err(e) => {
                        warn!("Encrypted license snapshot has invalid ciphertext encoding: {e}");
                        return None;
                    }
                };
            let cipher = match Aes256Gcm::new_from_slice(&*self.snapshot_key) {
                Ok(cipher) => cipher,
                Err(e) => {
                    warn!("Failed to initialize snapshot cipher: {e}");
                    return None;
                }
            };
            let plaintext = match cipher.decrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: &ciphertext,
                    aad: SNAPSHOT_AAD,
                },
            ) {
                Ok(plaintext) => plaintext,
                Err(_) => {
                    warn!(
                        "Failed to decrypt license snapshot (corrupted or bound to another key store)"
                    );
                    return None;
                }
            };

            return match serde_json::from_slice::<LicenseSnapshot>(&plaintext) {
                Ok(snapshot) => {
                    debug!("Loaded and decrypted persisted license snapshot");
                    Some(snapshot)
                }
                Err(e) => {
                    warn!("Failed to parse decrypted license snapshot: {e}");
                    None
                }
            };
        }

        match serde_json::from_str::<LicenseSnapshot>(&raw) {
            Ok(snapshot) => {
                info!("Loaded legacy plaintext license snapshot; it will be encrypted on save");
                Some(snapshot)
            }
            Err(e) => {
                warn!("Failed to parse license snapshot: {e}");
                None
            }
        }
    }

    /// Evaluate the current license state from the snapshot.
    fn evaluate_state(&self, snapshot: &mut LicenseSnapshot) {
        let wall_now = Utc::now();
        let monotonic_now = self.boot_utc
            + chrono::Duration::from_std(self.boot_instant.elapsed()).unwrap_or_default();

        if matches!(
            snapshot.state,
            LicenseState::Suspended
                | LicenseState::Revoked
                | LicenseState::DeactivationPending
                | LicenseState::Invalid
                | LicenseState::Expired
        ) {
            return;
        }

        // 1. Clock rollback detection (persisted watermark + monotonic boot clock)
        let rollback_threshold = chrono::Duration::minutes(5);
        if wall_now < (monotonic_now - rollback_threshold)
            || snapshot.detect_clock_rollback_at(wall_now)
            || snapshot.detect_clock_rollback_at(monotonic_now)
        {
            warn!("Clock rollback detected");
            snapshot.state = LicenseState::Invalid;
            return;
        }

        let now = wall_now.max(monotonic_now).max(snapshot.last_known_time);

        // Update last known time
        snapshot.last_known_time = now;

        // 2. If we have a signed entitlement, evaluate it
        if let Some(ref se) = snapshot.signed_entitlement {
            if now < se.payload.valid_from {
                snapshot.state = LicenseState::Pending;
                return;
            }

            // Check expiration
            if let Some(valid_until) = se.payload.valid_until {
                if now > valid_until {
                    info!(
                        license_id = %se.payload.license_id,
                        "License expired"
                    );
                    snapshot.state = LicenseState::Expired;
                    return;
                }
            }

            if se
                .payload
                .plan_key
                .as_deref()
                .is_some_and(|plan| plan.eq_ignore_ascii_case("TRIAL"))
                && se.payload.organization_id.is_empty()
            {
                snapshot.state = LicenseState::Pending;
                return;
            }

            // `valid_from` controls activation; signed issuance time anchors sync freshness and grace.
            let grace_days = se
                .payload
                .offline_grace_period_days
                .unwrap_or_default()
                .max(0);
            let grace_period_until =
                se.payload.issued_at + chrono::Duration::days(grace_days as i64);
            if now > grace_period_until {
                if !se.payload.offline_allowed {
                    warn!("Offline mode forbidden by license");
                    snapshot.state = LicenseState::Invalid;
                } else {
                    warn!(
                        days_offline = now.signed_duration_since(se.payload.issued_at).num_days(),
                        grace_days, "Offline grace period exceeded"
                    );
                    snapshot.state = LicenseState::Expired;
                }
                return;
            }

            let verification_interval_hours = se
                .payload
                .verification_interval_hours
                .filter(|hours| *hours > 0)
                .map(i64::from)
                .unwrap_or(i64::from(DEFAULT_VERIFICATION_INTERVAL_HOURS));
            let verification_due_at =
                se.payload.issued_at + chrono::Duration::hours(verification_interval_hours);
            if now > verification_due_at {
                snapshot.state = LicenseState::OfflineGrace;
                return;
            }

            if let Some(valid_until) = se.payload.valid_until {
                let days_remaining = valid_until.signed_duration_since(now).num_days();
                if days_remaining <= 14 && days_remaining > 0 {
                    snapshot.state = LicenseState::Expiring;
                    return;
                }
            }

            // All checks passed — license is active
            snapshot.state = LicenseState::Active;
            return;
        }

        // Trial state is authoritative only when backed by a verified signed entitlement.
        snapshot.trial_started_at = None;
        snapshot.state = LicenseState::Unavailable;
    }

    /// Update the internal snapshot and persist.
    fn update_snapshot(&self, snapshot: LicenseSnapshot) -> Result<(), DomainError> {
        self.persist_snapshot(&snapshot)?;
        if let Ok(mut guard) = self.snapshot.write() {
            *guard = snapshot;
        }
        Ok(())
    }

    /// Verify the Ed25519 signature of a signed entitlement.
    fn verify_entitlement_signature(
        &self,
        entitlement: &SignedEntitlement,
    ) -> Result<(), LicenseVerificationError> {
        if self.trusted_keys.is_empty() {
            return Err(LicenseVerificationError::NoTrustedKeysConfigured);
        }

        let key_b64 = self
            .trusted_keys
            .iter()
            .find(|(kid, _)| *kid == entitlement.kid)
            .map(|(_, key)| key.as_str())
            .ok_or(LicenseVerificationError::UnknownKeyId)?;

        let current_id = self.installation_id();
        verify_offline_license(entitlement, key_b64, &current_id)?;

        debug!(kid = %entitlement.kid, "Ed25519 signature verified successfully");
        Ok(())
    }

    async fn sign_trial_challenge(
        &self,
        challenge: &TrialChallenge,
        fields: &[String],
        installation_id: &str,
    ) -> Result<(String, String), DomainError> {
        let app_data_dir = self.app_data_dir.clone();
        let installation_id = installation_id.to_owned();
        let use_headless_file_store = self.use_headless_file_store;
        let key = tokio::task::spawn_blocking(move || {
            if use_headless_file_store {
                trial_device_identity::load_or_create_trial_key_headless(&app_data_dir)
            } else {
                trial_device_identity::load_or_create(&app_data_dir, &installation_id)
            }
        })
        .await
        .map_err(|error| DomainError::Internal(format!("Trial identity worker failed: {error}")))?
        .map_err(DomainError::Internal)?;
        let mut message = String::from("mulverse-trial-v1");
        for field in fields {
            message.push('\n');
            message.push_str(field);
        }
        message.push('\n');
        message.push_str(&challenge.challenge);
        let signature = key.sign(message.as_bytes());
        Ok((
            base64::engine::general_purpose::STANDARD.encode(key.verifying_key().to_bytes()),
            base64::engine::general_purpose::STANDARD.encode(signature.to_bytes()),
        ))
    }

    async fn register_central_trial(
        &self,
        organization: &TrialOrganizationProfile,
    ) -> Result<TrialRegistrationResponse, TrialSyncError> {
        let challenge = self
            .mulverse_client
            .create_trial_challenge()
            .await
            .map_err(TrialSyncError::Api)?;
        let installation_id = self.installation_id();
        let mut fields = vec![
            "register".to_owned(),
            challenge.challenge_id.clone(),
            installation_id.clone(),
            organization.id.to_string(),
            organization.name.clone(),
            organization.slug.clone(),
            organization.name_ar.clone().unwrap_or_default(),
            organization.institution_type.clone(),
            organization.organization_size.clone().unwrap_or_default(),
            organization.educational_track.clone().unwrap_or_default(),
            organization.country_code.clone().unwrap_or_default(),
            organization.country_name.clone().unwrap_or_default(),
            organization.region_name.clone().unwrap_or_default(),
            organization.city.clone().unwrap_or_default(),
        ];
        fields.extend([std::env::consts::OS.to_owned(), self.app_version.clone()]);
        fields.push(CANONICAL_PRODUCT_ID.to_owned());
        let (device_public_key, device_signature) = self
            .sign_trial_challenge(&challenge, &fields, &installation_id)
            .await
            .map_err(TrialSyncError::Domain)?;
        self.mulverse_client
            .register_trial(&RegisterTrialRequest {
                device_public_key,
                device_signature,
                application_id: CANONICAL_PRODUCT_ID.to_owned(),
                challenge_id: challenge.challenge_id,
                challenge: challenge.challenge,
                installation_id,
                customer_id: organization.id.to_string(),
                customer_name: organization.name.clone(),
                customer_slug: organization.slug.clone(),
                customer_profile: MulverseTrialCustomerProfile {
                    name_ar: organization.name_ar.clone(),
                    institution_type: organization.institution_type.clone(),
                    customer_size: organization.organization_size.clone(),
                    educational_track: organization.educational_track.clone(),
                    country_code: organization.country_code.clone(),
                    country_name: organization.country_name.clone(),
                    region_name: organization.region_name.clone(),
                    city: organization.city.clone(),
                    admin_name: organization.admin_name.clone(),
                    admin_email: organization.admin_email.clone(),
                    admin_phone: organization.admin_phone.clone(),
                },
                platform: std::env::consts::OS.to_owned(),
                app_version: self.app_version.clone(),
                machine_label: current_machine_label(),
            })
            .await
            .map_err(TrialSyncError::Api)
    }

    async fn refresh_central_trial(
        &self,
        trial_id: &str,
        organization_id: Uuid,
    ) -> Result<TrialRegistrationResponse, TrialSyncError> {
        let challenge = self
            .mulverse_client
            .create_trial_challenge()
            .await
            .map_err(TrialSyncError::Api)?;
        let installation_id = self.installation_id();
        let fields = vec![
            "refresh".to_owned(),
            challenge.challenge_id.clone(),
            trial_id.to_owned(),
            installation_id.clone(),
            organization_id.to_string(),
            self.app_version.clone(),
            CANONICAL_PRODUCT_ID.to_owned(),
        ];
        let (device_public_key, device_signature) = self
            .sign_trial_challenge(&challenge, &fields, &installation_id)
            .await
            .map_err(TrialSyncError::Domain)?;
        self.mulverse_client
            .refresh_trial(&RefreshTrialRequest {
                trial_id: trial_id.to_owned(),
                device_public_key,
                device_signature,
                application_id: CANONICAL_PRODUCT_ID.to_owned(),
                challenge_id: challenge.challenge_id,
                challenge: challenge.challenge,
                installation_id,
                customer_id: organization_id.to_string(),
                app_version: self.app_version.clone(),
            })
            .await
            .map_err(TrialSyncError::Api)
    }

    fn snapshot_from_trial_response(
        &self,
        current: &LicenseSnapshot,
        response: TrialRegistrationResponse,
        expected_organization_id: Option<Uuid>,
    ) -> Result<LicenseSnapshot, DomainError> {
        if response.trial.status != "active"
            || response.trial.installation_id != current.installation_id
        {
            return Err(DomainError::Forbidden(
                "Mulverse returned an inactive or mismatched trial device".to_owned(),
            ));
        }
        let entitlement = response.signed_entitlement;
        if entitlement.payload.license_id != response.trial.id
            || !entitlement
                .payload
                .plan_key
                .as_deref()
                .is_some_and(|plan| plan.eq_ignore_ascii_case("TRIAL"))
            || entitlement.payload.product_id != CANONICAL_PRODUCT_ID
            || entitlement.payload.installation_id != current.installation_id
            || expected_organization_id.is_some_and(|expected| {
                Uuid::parse_str(&entitlement.payload.organization_id)
                    .map_or(true, |actual| actual != expected)
            })
        {
            return Err(DomainError::Internal(
                "Mulverse returned a trial entitlement bound to different device data".to_owned(),
            ));
        }
        self.verify_entitlement_signature(&entitlement)
            .map_err(|error| {
                DomainError::Internal(format!(
                    "Central trial entitlement signature verification failed: {error}"
                ))
            })?;
        if entitlement
            .payload
            .valid_until
            .map_or(true, |expires_at| expires_at <= Utc::now())
        {
            return Err(DomainError::Forbidden(
                "Mulverse returned an expired trial entitlement".to_owned(),
            ));
        }

        let mut snapshot = LicenseSnapshot::new_unavailable(
            current.installation_id.clone(),
            self.app_version.clone(),
        );
        snapshot.signed_entitlement = Some(entitlement.clone());
        snapshot.trial_started_at = Some(entitlement.payload.valid_from);
        snapshot.trial_policy.duration_days = self.trial_policy.duration_days;
        snapshot.last_sync_at = Some(Utc::now());
        snapshot.last_known_time = Utc::now();
        self.evaluate_state(&mut snapshot);
        Ok(snapshot)
    }
}

#[async_trait]
impl LicenseRuntime for MulverseLicenseRuntime {
    fn current_snapshot(&self) -> LicenseSnapshot {
        let snapshot = match self.snapshot.write() {
            Ok(mut guard) => {
                self.evaluate_state(&mut guard);
                guard.clone()
            }
            Err(_) => {
                LicenseSnapshot::new_unavailable("unknown".to_string(), self.app_version.clone())
            }
        };
        snapshot
    }

    fn current_state_dto(&self) -> LicenseStateDto {
        LicenseStateDto::from(&self.current_snapshot())
    }

    async fn initialize(&self) -> Result<(), DomainError> {
        info!("Initializing Orbis license runtime");

        if let Some(mut snapshot) = self.load_persisted_snapshot() {
            let mut entitlement_invalid = false;
            if let Some(entitlement) = snapshot.signed_entitlement.as_ref() {
                match self.verify_entitlement_signature(entitlement) {
                    Ok(()) => {
                        debug!("Persisted signed entitlement verified");
                    }
                    Err(e) => {
                        warn!("Persisted signed entitlement verification failed: {e}");
                        snapshot.signed_entitlement = None;
                        snapshot.state = LicenseState::Invalid;
                        entitlement_invalid = true;
                    }
                }
            }

            let current_id = self.installation_id();

            if snapshot.installation_id != current_id {
                warn!(
                    expected = %current_id,
                    found = %snapshot.installation_id,
                    "Installation ID mismatch — updating to current installation"
                );
                snapshot.installation_id = current_id;
            }

            if !entitlement_invalid && snapshot.state != LicenseState::Suspended {
                self.evaluate_state(&mut snapshot);
            }
            snapshot.app_version = self.app_version.clone();
            self.update_snapshot(snapshot)?;

            info!(state = ?self.current_snapshot().state, "License runtime initialized from persisted state");
        } else {
            let installation_id = self.installation_id();

            let snapshot =
                LicenseSnapshot::new_unavailable(installation_id, self.app_version.clone());
            self.update_snapshot(snapshot)?;

            info!("License runtime initialized — no existing license found");
        }

        Ok(())
    }

    async fn activate_product_key(
        &self,
        product_key: &str,
        organization_id: Uuid,
    ) -> Result<ActivationResponse, DomainError> {
        let _lifecycle_guard = self.lifecycle_lock.lock().await;
        validate_product_key(product_key).map_err(DomainError::Validation)?;

        let installation_id = self.installation_id();
        let cached_org_profile = self.current_snapshot().organization_profile;

        let request = ActivationRequest {
            product_key: product_key.trim().to_uppercase(),
            product_id: CANONICAL_PRODUCT_ID.to_owned(),
            organization_id,
            installation_id: installation_id.clone(),
            platform: std::env::consts::OS.to_string(),
            app_version: self.app_version.clone(),
            machine_label: current_machine_label(),
            organization_profile: cached_org_profile.clone(),
        };

        info!(
            installation_id = %installation_id,
            "Activating product key with Mulverse Platform"
        );

        let response = self
            .mulverse_client
            .activate(&request)
            .await
            .map_err(|e| {
                if e.requires_application_key_claim() {
                    DomainError::LicenseKeyRequiresClaim
                } else if e.is_network_error() {
                    DomainError::Internal(format!(
                        "Cannot reach Mulverse Platform for activation. Please check your internet connection. ({})",
                        e
                    ))
                } else {
                    DomainError::from(e)
                }
            })?;

        if let Err(e) = self.verify_entitlement_signature(&response.signed_entitlement) {
            error!("Received signed entitlement failed verification: {e}");
            return Err(DomainError::Internal(format!(
                "License verification failed: {e}"
            )));
        }

        if response.signed_entitlement.payload.installation_id != installation_id {
            error!("Activation response installation_id mismatch");
            return Err(DomainError::Internal(
                "Activation response installation ID mismatch".to_string(),
            ));
        }
        if Uuid::parse_str(&response.signed_entitlement.payload.organization_id)
            .map_or(true, |licensed_org| licensed_org != organization_id)
        {
            return Err(DomainError::Forbidden(
                "The product key is not valid for the active organization".to_string(),
            ));
        }

        let mut snapshot = LicenseSnapshot {
            state: LicenseState::Active,
            signed_entitlement: Some(response.signed_entitlement.clone()),
            trial_started_at: None,
            trial_policy: self.trial_policy.clone(),
            last_sync_at: Some(Utc::now()),
            last_known_time: Utc::now(),
            installation_id,
            app_version: self.app_version.clone(),
            organization_profile: cached_org_profile,
        };

        self.evaluate_state(&mut snapshot);
        if response.activation.status.eq_ignore_ascii_case("suspended") {
            snapshot.state = LicenseState::Suspended;
        }
        self.update_snapshot(snapshot)?;

        info!(
            license_id = %response.activation.license_id,
            edition = ?response.signed_entitlement.payload.edition_key,
            plan = ?response.signed_entitlement.payload.plan_key,
            "Product key activated successfully"
        );

        Ok(response)
    }

    async fn redeem_product_key(
        &self,
        product_key: &str,
        organization: TrialOrganizationProfile,
    ) -> Result<ActivationResponse, DomainError> {
        let claim = self
            .mulverse_client
            .claim_product_key(&ClaimProductKeyRequest {
                application_key: product_key.trim().to_uppercase(),
                customer_id: organization.id.to_string(),
                customer_name: organization.name.clone(),
                customer_slug: organization.slug.clone(),
                customer_profile: MulverseTrialCustomerProfile {
                    name_ar: organization.name_ar.clone(),
                    institution_type: organization.institution_type.clone(),
                    customer_size: organization.organization_size.clone(),
                    educational_track: organization.educational_track.clone(),
                    country_code: organization.country_code.clone(),
                    country_name: organization.country_name.clone(),
                    region_name: organization.region_name.clone(),
                    city: organization.city.clone(),
                    admin_name: organization.admin_name.clone(),
                    admin_email: organization.admin_email.clone(),
                    admin_phone: organization.admin_phone.clone(),
                },
            })
            .await
            .map_err(DomainError::from)?;
        if claim.customer_id != organization.id.to_string() {
            return Err(DomainError::Internal(
                "Mulverse claimed the product key for a different organization".to_owned(),
            ));
        }
        if let Ok(mut guard) = self.snapshot.write() {
            guard.organization_profile = Some(organization.clone());
        }
        self.activate_product_key(product_key, organization.id)
            .await
    }

    async fn start_trial(
        &self,
        organization: TrialOrganizationProfile,
    ) -> Result<LicenseSnapshot, DomainError> {
        let _lifecycle_guard = self.lifecycle_lock.lock().await;
        let current = self.current_snapshot();

        let existing_trial = current
            .signed_entitlement
            .as_ref()
            .is_some_and(|entitlement| {
                entitlement
                    .payload
                    .plan_key
                    .as_deref()
                    .is_some_and(|plan| plan.eq_ignore_ascii_case("TRIAL"))
            });
        if current.signed_entitlement.is_some() && !existing_trial {
            return Err(DomainError::Conflict(
                "Cannot start trial — a valid license is already active".to_string(),
            ));
        }

        match self.register_central_trial(&organization).await {
            Ok(response) => {
                let mut snapshot =
                    self.snapshot_from_trial_response(&current, response, Some(organization.id))?;
                snapshot.organization_profile = Some(organization);
                self.update_snapshot(snapshot.clone())?;
                info!("Centralized trial registration succeeded");
                Ok(snapshot)
            }
            Err(TrialSyncError::Api(error)) => Err(DomainError::from(error)),
            Err(TrialSyncError::Domain(error)) => Err(error),
        }
    }

    async fn refresh(&self, organization_id: Option<Uuid>) -> Result<(), DomainError> {
        let _lifecycle_guard = self.lifecycle_lock.lock().await;
        let current = self.current_snapshot();

        if current.state == LicenseState::DeactivationPending {
            return Err(DomainError::Conflict(
                "License deactivation is pending; retry deactivation before refreshing".to_string(),
            ));
        }

        let se = match &current.signed_entitlement {
            Some(se) => se.clone(),
            None => {
                debug!("No signed entitlement to refresh");
                return Ok(());
            }
        };

        if let Some(expected_organization_id) = organization_id {
            let licensed_organization_id =
                Uuid::parse_str(&se.payload.organization_id).map_err(|_| {
                    DomainError::Forbidden(
                        "The license is not bound to a valid organization".to_string(),
                    )
                })?;
            if licensed_organization_id != expected_organization_id {
                return Err(DomainError::Forbidden(
                    "The license is not valid for the active organization".to_string(),
                ));
            }
        }

        if se
            .payload
            .plan_key
            .as_deref()
            .is_some_and(|plan| plan.eq_ignore_ascii_case("TRIAL"))
        {
            let expected_organization_id =
                organization_id.or_else(|| Uuid::parse_str(&se.payload.organization_id).ok());
            let Some(expected_organization_id) = expected_organization_id else {
                return Err(DomainError::LicenseRequired(
                    "An active organization is required to bind this trial".to_string(),
                ));
            };
            return match self
                .refresh_central_trial(&se.payload.license_id, expected_organization_id)
                .await
            {
                Ok(response) => {
                    let snapshot = self.snapshot_from_trial_response(
                        &current,
                        response,
                        Some(expected_organization_id),
                    )?;
                    self.update_snapshot(snapshot)?;
                    Ok(())
                }
                Err(TrialSyncError::Api(error)) if error.is_network_error() => {
                    let mut snapshot = current;
                    self.evaluate_state(&mut snapshot);
                    self.update_snapshot(snapshot)?;
                    Ok(())
                }
                Err(TrialSyncError::Api(error)) if error.is_trial_revoked() => {
                    let mut snapshot = current;
                    snapshot.state = LicenseState::Revoked;
                    snapshot.last_known_time = Utc::now();
                    self.update_snapshot(snapshot)?;
                    warn!(error = %error, "Central trial was denied by Mulverse");
                    Ok(())
                }
                Err(TrialSyncError::Api(error)) => Err(DomainError::from(error)),
                Err(TrialSyncError::Domain(error)) => Err(error),
            };
        }

        let request = RefreshRequest {
            license_id: se.payload.license_id.clone(),
            installation_id: current.installation_id.clone(),
            app_version: self.app_version.clone(),
            organization_profile: current.organization_profile.clone(),
        };

        match self.mulverse_client.refresh(&request).await {
            Ok(response) => {
                if let Err(e) = self.verify_entitlement_signature(&response.signed_entitlement) {
                    warn!("Refreshed entitlement failed verification: {e}");
                    return Ok(());
                }
                if organization_id.is_some_and(|expected| {
                    Uuid::parse_str(&response.signed_entitlement.payload.organization_id)
                        .map_or(true, |actual| actual != expected)
                }) {
                    return Err(DomainError::Forbidden(
                        "The refreshed license is not valid for the active organization"
                            .to_string(),
                    ));
                }

                if response.activation.revoked_at.is_some() {
                    warn!(
                        license_id = %se.payload.license_id,
                        "License has been revoked by Mulverse Platform"
                    );
                    let mut snapshot = current;
                    snapshot.state = LicenseState::Revoked;
                    snapshot.last_sync_at = Some(Utc::now());
                    snapshot.last_known_time = Utc::now();
                    self.update_snapshot(snapshot)?;
                    return Ok(());
                }

                let mut snapshot = current;
                snapshot.signed_entitlement = Some(response.signed_entitlement);
                snapshot.last_sync_at = Some(Utc::now());
                snapshot.last_known_time = Utc::now();
                snapshot.state = LicenseState::Active;
                self.evaluate_state(&mut snapshot);
                if response.activation.status.eq_ignore_ascii_case("suspended") {
                    snapshot.state = LicenseState::Suspended;
                }
                self.update_snapshot(snapshot)?;

                debug!("License refreshed successfully");
            }
            Err(e) => {
                if e.is_network_error() {
                    debug!("License refresh failed (network): {e}");
                    let mut snapshot = current;
                    self.evaluate_state(&mut snapshot);
                    let _ = self.update_snapshot(snapshot);
                    return Err(DomainError::Internal(format!(
                        "License refresh network error: {e}"
                    )));
                } else if e.is_license_error() {
                    warn!("License refresh denied by Mulverse: {e}");
                    let mut snapshot = current;
                    snapshot.state = LicenseState::Revoked;
                    snapshot.last_known_time = Utc::now();
                    self.update_snapshot(snapshot)?;
                } else {
                    debug!("License refresh failed: {e}");
                }
            }
        }

        Ok(())
    }

    async fn deactivate(&self) -> Result<(), DomainError> {
        let _lifecycle_guard = self.lifecycle_lock.lock().await;
        let current = self.current_snapshot();

        if let Some(ref se) = current.signed_entitlement
            && !se
                .payload
                .plan_key
                .as_deref()
                .is_some_and(|plan| plan.eq_ignore_ascii_case("TRIAL"))
        {
            let request = DeactivationRequest {
                license_id: se.payload.license_id.clone(),
                installation_id: current.installation_id.clone(),
            };

            match self.mulverse_client.deactivate(&request).await {
                Ok(()) => {
                    info!(
                        license_id = %se.payload.license_id,
                        "Installation deactivated with Mulverse Platform"
                    );
                }
                Err(e) => {
                    warn!("Failed to deactivate with Mulverse; preserving state for retry: {e}");
                    let mut pending = current.clone();
                    pending.state = LicenseState::DeactivationPending;
                    self.update_snapshot(pending)?;
                    return Err(DomainError::Internal(format!(
                        "License deactivation is pending because Mulverse could not confirm it: {e}"
                    )));
                }
            }
        }

        let mut snapshot = LicenseSnapshot::new_unavailable(
            current.installation_id.clone(),
            self.app_version.clone(),
        );
        snapshot.trial_started_at = current.trial_started_at;
        snapshot.trial_policy = current.trial_policy;
        self.update_snapshot(snapshot)?;

        info!("License deactivation confirmed and local state cleared");
        Ok(())
    }

    fn is_feature_enabled(&self, key: &str) -> bool {
        self.current_snapshot().is_feature_enabled(key)
    }

    fn get_limit(&self, key: &str) -> Option<u64> {
        self.current_snapshot()
            .get_limit(key)
            .filter(|value| *value >= 0)
            .map(|value| value as u64)
    }

    fn check_limit(&self, key: &str, current_count: u64, amount: u64) -> Result<(), DomainError> {
        self.current_snapshot()
            .check_limit(key, current_count, amount)
            .map_err(DomainError::Forbidden)
    }

    fn verify_signature(&self) -> Result<(), LicenseVerificationError> {
        let snapshot = self.current_snapshot();
        match &snapshot.signed_entitlement {
            Some(se) => self.verify_entitlement_signature(se),
            None => Ok(()),
        }
    }

    fn installation_id(&self) -> String {
        self.current_snapshot().installation_id.clone()
    }

    fn trigger_online_sync(&self) {
        let now_epoch = Utc::now().timestamp();
        let prev = self.last_online_wake_epoch.load(Ordering::Relaxed);
        if now_epoch.saturating_sub(prev) >= 60 {
            self.last_online_wake_epoch
                .store(now_epoch, Ordering::Relaxed);
            self.sync_notify.notify_one();
        }
    }

    async fn wait_for_sync_signal(&self) {
        self.sync_notify.notified().await;
    }
}

// ═══════════════════════════════════════════════════════════════
// BRIDGE — EntitlementProvider implementation
// ═══════════════════════════════════════════════════════════════

/// Bridge adapter: exposes `LicenseRuntime` as an `EntitlementProvider`.
pub struct LicenseEntitlementBridge {
    runtime: std::sync::Arc<dyn LicenseRuntime>,
}

impl LicenseEntitlementBridge {
    pub fn new(runtime: std::sync::Arc<dyn LicenseRuntime>) -> Self {
        Self { runtime }
    }
}

#[async_trait]
impl orbis_app::ports::entitlement::EntitlementProvider for LicenseEntitlementBridge {
    async fn check_entitlement(
        &self,
        _product_id: &str,
        _org_id: &str,
    ) -> Result<orbis_domain::entities::entitlement::EntitlementResult, DomainError> {
        let snapshot = self.runtime.current_snapshot();

        let status = match snapshot.state {
            LicenseState::Active | LicenseState::Expiring => {
                orbis_domain::entities::entitlement::EntitlementStatus::Active
            }
            LicenseState::Trial => orbis_domain::entities::entitlement::EntitlementStatus::Trial,
            LicenseState::Pending => {
                orbis_domain::entities::entitlement::EntitlementStatus::Pending
            }
            LicenseState::OfflineGrace => {
                orbis_domain::entities::entitlement::EntitlementStatus::GracePeriod
            }
            LicenseState::Expired | LicenseState::Revoked | LicenseState::Invalid => {
                orbis_domain::entities::entitlement::EntitlementStatus::Expired
            }
            LicenseState::Suspended => {
                orbis_domain::entities::entitlement::EntitlementStatus::Suspended
            }
            LicenseState::DeactivationPending => {
                orbis_domain::entities::entitlement::EntitlementStatus::Suspended
            }
            LicenseState::Unavailable => {
                orbis_domain::entities::entitlement::EntitlementStatus::Unlicensed
            }
        };

        let plan = snapshot.plan_key().map(String::from);
        let max_users = snapshot
            .get_limit(LIMIT_STAFF_MAX)
            .or_else(|| snapshot.get_limit("users.max"))
            .and_then(finite_entitlement_limit);
        let max_students = snapshot
            .get_limit(LIMIT_STUDENTS_MAX)
            .and_then(finite_entitlement_limit);

        let features = match &snapshot.signed_entitlement {
            Some(se) => se
                .payload
                .entitlements
                .iter()
                .filter(|e| e.granted)
                .map(|e| e.key.clone())
                .collect(),
            None if snapshot.state == LicenseState::Trial => {
                snapshot.trial_policy.trial_features.clone()
            }
            _ => vec![],
        };

        let expires_at = snapshot
            .valid_until()
            .or_else(|| {
                snapshot.trial_started_at.map(|started| {
                    started + chrono::Duration::days(snapshot.trial_policy.duration_days as i64)
                })
            })
            .map(|dt| dt.to_rfc3339());

        let grace_period_until = snapshot.signed_entitlement.as_ref().map(|se| {
            let grace_days = se
                .payload
                .offline_grace_period_days
                .unwrap_or_default()
                .max(0);
            (se.payload.issued_at + chrono::Duration::days(grace_days as i64)).to_rfc3339()
        });

        Ok(orbis_domain::entities::entitlement::EntitlementResult {
            status,
            plan,
            max_users,
            max_students,
            features,
            expires_at,
            grace_period_until,
        })
    }
}

fn finite_entitlement_limit(limit: i64) -> Option<u32> {
    (limit >= 0).then(|| limit.min(i64::from(u32::MAX)) as u32)
}

// ═══════════════════════════════════════════════════════════════
// INSTALLATION IDENTITY HELPERS
// ═══════════════════════════════════════════════════════════════

// ═══════════════════════════════════════════════════════════════
// BACKGROUND SYNC TASK
// ═══════════════════════════════════════════════════════════════

pub fn spawn_background_sync(
    runtime: std::sync::Arc<dyn LicenseRuntime>,
    initial_delay_secs: u64,
) -> tokio::task::JoinHandle<()> {
    const OFFLINE_BACKOFF_SECS: [u64; 4] = [60, 300, 900, 1800];

    tokio::spawn(async move {
        tokio::select! {
            _ = tokio::time::sleep(std::time::Duration::from_secs(initial_delay_secs)) => {}
            _ = runtime.wait_for_sync_signal() => {}
        }

        let mut offline_streak: usize = 0;

        loop {
            let sync_ok = match runtime.refresh(None).await {
                Ok(()) => {
                    debug!("Background license sync completed");
                    offline_streak = 0;
                    true
                }
                Err(e) => {
                    debug!("Background license sync failed (non-fatal): {e}");
                    offline_streak = offline_streak.saturating_add(1);
                    false
                }
            };

            let wait_duration = if sync_ok {
                let interval_hours = {
                    let snapshot = runtime.current_snapshot();
                    snapshot
                        .signed_entitlement
                        .as_ref()
                        .and_then(|se| se.payload.verification_interval_hours)
                        .filter(|hours| *hours > 0)
                        .map(|hours| hours as u64)
                        .unwrap_or(DEFAULT_VERIFICATION_INTERVAL_HOURS as u64)
                };
                std::time::Duration::from_secs(interval_hours * 3600)
            } else {
                let idx = (offline_streak.saturating_sub(1)).min(OFFLINE_BACKOFF_SECS.len() - 1);
                std::time::Duration::from_secs(OFFLINE_BACKOFF_SECS[idx])
            };

            tokio::select! {
                _ = tokio::time::sleep(wait_duration) => {}
                _ = runtime.wait_for_sync_signal() => {
                    debug!("Background license sync woken by connectivity signal");
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_entitlements_verify_with_current_and_legacy_field_names() {
        let signing_key = ed25519_dalek::SigningKey::from_bytes(&[7_u8; 32]);
        let public_key = base64::engine::general_purpose::STANDARD
            .encode(signing_key.verifying_key().to_bytes());
        let now = Utc::now();

        for legacy_names in [false, true] {
            let payload = EntitlementPayload {
                license_id: "license-test".to_owned(),
                product_key: "ORBIS-ABCDE-FGHIJ-KLMNO-PQRST".to_owned(),
                product_id: CANONICAL_PRODUCT_ID.to_owned(),
                organization_id: "customer-test".to_owned(),
                edition_key: Some("SCHOOL".to_owned()),
                plan_key: Some("SCHOOL_PRO".to_owned()),
                plan_name: None,
                entitlements: vec![],
                limits: vec![],
                activation_id: "activation-test".to_owned(),
                installation_id: "installation-test".to_owned(),
                issued_at: now.clone(),
                valid_from: now,
                valid_until: None,
                offline_allowed: true,
                offline_grace_period_days: Some(7),
                verification_interval_hours: Some(24),
            };
            let serialized = if legacy_names {
                payload
                    .serialize_legacy_signature_payload()
                    .expect("legacy payload should serialize")
            } else {
                serde_json::to_string(&payload).expect("current payload should serialize")
            };
            let signature = signing_key.sign(serialized.as_bytes());
            let entitlement = SignedEntitlement {
                v: 1,
                kid: "test-key".to_owned(),
                alg: "Ed25519".to_owned(),
                payload,
                sig: base64::engine::general_purpose::STANDARD.encode(signature.to_bytes()),
            };

            verify_offline_license(&entitlement, &public_key, "installation-test")
                .expect("current and existing offline signatures should verify");
        }
    }

    #[test]
    fn negative_entitlement_limits_are_unlimited() {
        assert_eq!(finite_entitlement_limit(-1), None);
        assert_eq!(finite_entitlement_limit(0), Some(0));
        assert_eq!(finite_entitlement_limit(42), Some(42));
        assert_eq!(finite_entitlement_limit(i64::MAX), Some(u32::MAX));
    }

    fn signed_entitlement(
        installation_id: &str,
        valid_from: chrono::DateTime<Utc>,
    ) -> SignedEntitlement {
        SignedEntitlement {
            v: 1,
            kid: DEFAULT_KEY_ID.to_string(),
            alg: "Ed25519".to_string(),
            payload: EntitlementPayload {
                license_id: "license-test".to_string(),
                product_key: "ORBIS-ABCDE-FGHIJ-KLMNO-PQRST".to_string(),
                product_id: CANONICAL_PRODUCT_ID.to_string(),
                organization_id: "org-test".to_string(),
                edition_key: Some("SCHOOL".to_string()),
                plan_key: Some("SCHOOL_PRO".to_string()),
                plan_name: Some("School Professional".to_string()),
                entitlements: vec![],
                limits: vec![],
                activation_id: "activation-test".to_string(),
                installation_id: installation_id.to_string(),
                issued_at: Utc::now(),
                valid_from,
                valid_until: Some(Utc::now() + chrono::Duration::days(30)),
                offline_allowed: true,
                offline_grace_period_days: Some(30),
                verification_interval_hours: Some(24),
            },
            sig: String::new(),
        }
    }

    fn test_runtime() -> (MulverseLicenseRuntime, PathBuf) {
        let app_data_dir = std::env::temp_dir().join(format!(
            "orbis-license-runtime-test-{}",
            uuid::Uuid::new_v4()
        ));
        let runtime = MulverseLicenseRuntime::build(
            &app_data_dir,
            "test",
            Some("http://127.0.0.1"),
            generate_installation_id(),
            false,
        )
        .expect("test runtime should initialize");
        (runtime, app_data_dir)
    }

    fn cleanup_test_data(app_data_dir: PathBuf) {
        if app_data_dir.exists() {
            std::fs::remove_dir_all(app_data_dir).expect("test data should be cleaned up");
        }
    }

    #[test]
    fn missing_pinned_key_fails_license_verification_closed() {
        let (mut runtime, app_data_dir) = test_runtime();
        runtime.trusted_keys.clear();

        let entitlement = signed_entitlement(
            &runtime.installation_id(),
            Utc::now() + chrono::Duration::days(1),
        );
        assert_eq!(
            runtime.verify_entitlement_signature(&entitlement),
            Err(LicenseVerificationError::NoTrustedKeysConfigured)
        );

        cleanup_test_data(app_data_dir);
    }

    #[test]
    fn production_verification_key_is_a_valid_ed25519_key() {
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(DEFAULT_PUBLIC_KEY_B64)
            .expect("default public key should be valid base64");
        assert_eq!(decoded.len(), 32);
        assert_eq!(DEFAULT_KEY_ID, "c1208ae1-6d8f-49bf-adb0-5c639c47c3a5");
    }

    #[test]
    fn entitlement_timestamp_serialization_matches_mulverse_wire_format() {
        let timestamp = chrono::DateTime::parse_from_rfc3339("2026-10-10T00:53:49.435+00:00")
            .expect("timestamp should be valid")
            .with_timezone(&Utc);

        let serialized_timestamp =
            serde_json::to_string(&timestamp).expect("DateTime should serialize");
        let legacy_string_timestamp =
            serde_json::to_string(&timestamp.to_rfc3339()).expect("String should serialize");

        assert_eq!(serialized_timestamp, r#""2026-10-10T00:53:49.435Z""#);
        assert_eq!(
            legacy_string_timestamp,
            r#""2026-10-10T00:53:49.435+00:00""#
        );
        assert_ne!(serialized_timestamp, legacy_string_timestamp);
    }

    #[test]
    fn entitlement_outside_validity_window_is_pending() {
        let (runtime, app_data_dir) = test_runtime();
        let mut snapshot = runtime.current_snapshot();
        snapshot.signed_entitlement = Some(signed_entitlement(
            &snapshot.installation_id,
            Utc::now() + chrono::Duration::days(1),
        ));

        runtime.evaluate_state(&mut snapshot);

        assert_eq!(snapshot.state, LicenseState::Pending);
        cleanup_test_data(app_data_dir);
    }

    #[test]
    fn future_issued_at_does_not_delay_an_entitlement_past_valid_from() {
        let (runtime, app_data_dir) = test_runtime();
        let mut snapshot = runtime.current_snapshot();
        let mut entitlement = signed_entitlement(
            &snapshot.installation_id,
            Utc::now() - chrono::Duration::seconds(1),
        );
        entitlement.payload.issued_at = Utc::now() + chrono::Duration::seconds(5);
        snapshot.signed_entitlement = Some(entitlement);

        runtime.evaluate_state(&mut snapshot);

        assert_eq!(snapshot.state, LicenseState::Active);
        cleanup_test_data(app_data_dir);
    }

    #[test]
    fn offline_grace_begins_after_the_signed_verification_interval() {
        let (runtime, app_data_dir) = test_runtime();
        let now = Utc::now();
        let mut snapshot = runtime.current_snapshot();
        let mut entitlement =
            signed_entitlement(&snapshot.installation_id, now - chrono::Duration::days(1));
        entitlement.payload.issued_at = now - chrono::Duration::hours(23);
        entitlement.payload.verification_interval_hours = Some(24);
        snapshot.signed_entitlement = Some(entitlement);

        runtime.evaluate_state(&mut snapshot);

        assert_eq!(snapshot.state, LicenseState::Active);

        let mut entitlement = snapshot.signed_entitlement.clone().unwrap();
        entitlement.payload.issued_at = now - chrono::Duration::hours(25);
        let mut stale_snapshot = snapshot;
        stale_snapshot.signed_entitlement = Some(entitlement);

        runtime.evaluate_state(&mut stale_snapshot);

        assert_eq!(stale_snapshot.state, LicenseState::OfflineGrace);
        cleanup_test_data(app_data_dir);
    }

    #[test]
    fn unsupported_signature_algorithm_is_rejected() {
        let entitlement = signed_entitlement("inst_test", Utc::now() + chrono::Duration::days(1));
        let mut entitlement = entitlement;
        entitlement.alg = "RS256".to_string();

        assert_eq!(
            verify_offline_license(&entitlement, "", "inst_test"),
            Err(LicenseVerificationError::InvalidPayload)
        );
    }

    #[test]
    fn unsigned_local_trial_snapshot_does_not_grant_access() {
        let (runtime, app_data_dir) = test_runtime();
        let mut snapshot = runtime.current_snapshot();
        snapshot.trial_started_at = Some(Utc::now() - chrono::Duration::days(1));
        snapshot.state = LicenseState::Trial;
        runtime
            .update_snapshot(snapshot)
            .expect("test snapshot should persist");

        let current = runtime.current_snapshot();
        assert_eq!(current.trial_started_at, None);
        assert_eq!(current.state, LicenseState::Unavailable);
        cleanup_test_data(app_data_dir);
    }

    #[test]
    fn editing_local_sync_time_cannot_extend_signed_offline_grace() {
        let (runtime, app_data_dir) = test_runtime();
        let mut snapshot = runtime.current_snapshot();
        let mut entitlement = signed_entitlement(
            &snapshot.installation_id,
            Utc::now() - chrono::Duration::days(40),
        );
        entitlement.payload.issued_at = Utc::now() - chrono::Duration::days(31);
        entitlement.payload.offline_grace_period_days = Some(30);
        entitlement.payload.valid_until = Some(Utc::now() + chrono::Duration::days(10));
        snapshot.signed_entitlement = Some(entitlement);
        snapshot.last_sync_at = Some(Utc::now());

        runtime.evaluate_state(&mut snapshot);

        assert_eq!(snapshot.state, LicenseState::Expired);
        cleanup_test_data(app_data_dir);
    }

    #[test]
    fn unbound_central_trial_waits_for_organization_assignment() {
        let (runtime, app_data_dir) = test_runtime();
        let mut snapshot = runtime.current_snapshot();
        let mut entitlement = signed_entitlement(
            &snapshot.installation_id,
            Utc::now() - chrono::Duration::days(1),
        );
        entitlement.payload.plan_key = Some("TRIAL".to_owned());
        entitlement.payload.organization_id.clear();
        entitlement.payload.offline_grace_period_days = Some(7);
        snapshot.signed_entitlement = Some(entitlement);
        snapshot.last_sync_at = Some(Utc::now());
        snapshot.state = LicenseState::Active;

        runtime.evaluate_state(&mut snapshot);

        assert_eq!(snapshot.state, LicenseState::Pending);
        cleanup_test_data(app_data_dir);
    }

    #[test]
    fn persisted_snapshot_is_encrypted_and_migrates_legacy_plaintext() {
        let (runtime, app_data_dir) = test_runtime();
        let mut snapshot = runtime.current_snapshot();
        snapshot.signed_entitlement =
            Some(signed_entitlement(&snapshot.installation_id, Utc::now()));
        snapshot.state = LicenseState::Active;

        runtime
            .persist_snapshot(&snapshot)
            .expect("snapshot should encrypt and persist");

        let path = app_data_dir.join(LICENSE_SNAPSHOT_FILE);
        let stored_raw = std::fs::read_to_string(&path).expect("encrypted file should exist");
        assert!(
            !stored_raw.contains("signed_entitlement"),
            "persisted snapshot must not contain plaintext entitlement fields"
        );
        assert!(stored_raw.contains("AES-256-GCM"));

        let loaded = runtime
            .load_persisted_snapshot()
            .expect("encrypted snapshot should decrypt cleanly");
        assert_eq!(loaded.state, LicenseState::Active);
        assert_eq!(loaded.signed_entitlement, snapshot.signed_entitlement);

        // Tampering with ciphertext must fail gracefully without panicking.
        let mut tampered: EncryptedSnapshotEnvelope =
            serde_json::from_str(&stored_raw).expect("envelope should parse");
        tampered.ciphertext = base64::engine::general_purpose::STANDARD.encode(b"tampered-bytes");
        std::fs::write(
            &path,
            serde_json::to_string(&tampered).expect("tampered envelope should serialize"),
        )
        .expect("tampered file should write");
        assert!(runtime.load_persisted_snapshot().is_none());

        // Legacy plaintext snapshot should still load for transparent migration.
        let legacy_json =
            serde_json::to_string_pretty(&snapshot).expect("legacy snapshot should serialize");
        std::fs::write(&path, legacy_json).expect("legacy file should write");
        let migrated = runtime
            .load_persisted_snapshot()
            .expect("legacy plaintext snapshot should load");
        assert_eq!(migrated.signed_entitlement, snapshot.signed_entitlement);

        cleanup_test_data(app_data_dir);
    }

    #[test]
    fn headless_runtime_migrates_legacy_files_and_reloads_active_license() {
        let app_data_dir = std::env::temp_dir().join(format!(
            "orbis-license-migration-test-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&app_data_dir).expect("temp dir should exist");

        let installation_id = generate_installation_id();
        std::fs::write(app_data_dir.join(".installation-id"), &installation_id)
            .expect("legacy installation id should write");

        let mut key_bytes = [0_u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut key_bytes);
        std::fs::write(
            app_data_dir.join(".license-snapshot-key"),
            base64::engine::general_purpose::STANDARD.encode(key_bytes),
        )
        .expect("legacy snapshot key should write");

        let mut snapshot = LicenseSnapshot::new_unavailable(installation_id.clone(), "test".into());
        snapshot.signed_entitlement = Some(signed_entitlement(&installation_id, Utc::now()));
        snapshot.state = LicenseState::Active;
        std::fs::write(
            app_data_dir.join("license_snapshot.json"),
            serde_json::to_string(&snapshot).expect("legacy snapshot should serialize"),
        )
        .expect("legacy snapshot should write");

        let runtime = MulverseLicenseRuntime::new_headless(
            &app_data_dir,
            "test",
            Some("http://127.0.0.1"),
        )
        .expect("headless runtime should migrate legacy store");
        let loaded = runtime
            .load_persisted_snapshot()
            .expect("migrated snapshot should load");
        assert_eq!(loaded.installation_id, installation_id);
        assert_eq!(loaded.state, LicenseState::Active);
        assert!(app_data_dir.join(".orbis.dat").exists());
        assert!(app_data_dir.join(".orbis.id").exists());
        assert!(app_data_dir.join(".orbis.k1").exists());
        assert!(!app_data_dir.join("license_snapshot.json").exists());
        assert!(!app_data_dir.join(".installation-id").exists());
        assert!(!app_data_dir.join(".license-snapshot-key").exists());

        cleanup_test_data(app_data_dir);
    }
}
