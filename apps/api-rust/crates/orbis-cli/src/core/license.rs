use anyhow::{Context, Result, anyhow};
use orbis_app::ports::license::LicenseRuntime;
use orbis_domain::entities::license::{LicenseSnapshot, LicenseStateDto, TrialOrganizationProfile};
use orbis_infra::adapters::license_runtime::MulverseLicenseRuntime;
use sea_orm::{ConnectionTrait, Database, Statement};
use std::fs;
use std::path::{Path, PathBuf};

use crate::core::config::{CliState, DeployTarget, native_license_dir};
use crate::core::docker;

const SNAPSHOT_FILE: &str = "license_snapshot.json";
const INSTALLATION_ID_FILE: &str = ".installation-id";

/// Prepares a local staging directory for Docker (pulling existing license files from the volume),
/// or returns the host `ORBIS_LICENSE_DATA_DIR` for Native deployments.
fn resolve_working_license_dir(state: &CliState) -> Result<(PathBuf, bool)> {
    if state.target == DeployTarget::Native {
        let dir = native_license_dir();
        fs::create_dir_all(&dir)?;
        return Ok((dir, false));
    }

    let staging = CliState::state_dir().join("license_staging");
    if staging.exists() {
        let _ = fs::remove_dir_all(&staging);
    }
    fs::create_dir_all(&staging)?;

    let _ = docker::copy_file_from_volume(
        docker::LICENSE_VOLUME,
        "/var/lib/orbis/license",
        SNAPSHOT_FILE,
        &staging.join(SNAPSHOT_FILE),
        &state.api_image,
    );
    let _ = docker::copy_file_from_volume(
        docker::LICENSE_VOLUME,
        "/var/lib/orbis/license",
        INSTALLATION_ID_FILE,
        &staging.join(INSTALLATION_ID_FILE),
        &state.api_image,
    );

    Ok((staging, true))
}

fn push_staging_to_docker(state: &CliState, dir: &Path) -> Result<()> {
    let snapshot_path = dir.join(SNAPSHOT_FILE);
    if snapshot_path.exists() {
        docker::write_file_to_volume(
            docker::LICENSE_VOLUME,
            "/var/lib/orbis/license",
            &snapshot_path,
            SNAPSHOT_FILE,
            &state.api_image,
        )?;
    }

    let id_path = dir.join(INSTALLATION_ID_FILE);
    if id_path.exists() {
        docker::write_file_to_volume(
            docker::LICENSE_VOLUME,
            "/var/lib/orbis/license",
            &id_path,
            INSTALLATION_ID_FILE,
            &state.api_image,
        )?;
    }

    if docker::container_running(&state.container_name) {
        docker::restart_api(&state.container_name)?;
    }
    Ok(())
}

fn build_runtime(dir: &Path) -> Result<MulverseLicenseRuntime> {
    let mulverse_url = std::env::var("MULVERSE_API_URL").ok();
    MulverseLicenseRuntime::new(dir, env!("CARGO_PKG_VERSION"), mulverse_url.as_deref())
        .map_err(|e| anyhow!("Failed to create license runtime: {e}"))
}

pub async fn get_status(state: &CliState) -> Result<LicenseStateDto> {
    let (dir, is_staging) = resolve_working_license_dir(state)?;
    let runtime = build_runtime(&dir)?;
    runtime.initialize().await.map_err(|e| anyhow!("{e}"))?;
    let dto = runtime.current_state_dto();
    if is_staging {
        let _ = fs::remove_dir_all(&dir);
    }
    Ok(dto)
}

/// Imports an existing `license_snapshot.json` (encrypted or plaintext, e.g. from Desktop)
/// and syncs its `.installation-id` so the target container/host verifies it cleanly.
pub async fn import_snapshot_file(state: &CliState, source_file: &Path) -> Result<LicenseStateDto> {
    let raw = fs::read_to_string(source_file)
        .with_context(|| format!("Cannot read license file {}", source_file.display()))?;

    let (dir, is_staging) = resolve_working_license_dir(state)?;
    write_private_file(&dir.join(SNAPSHOT_FILE), raw.as_bytes())?;

    if let Ok(snapshot) = serde_json::from_str::<LicenseSnapshot>(&raw) {
        if !snapshot.installation_id.trim().is_empty() {
            write_private_file(
                &dir.join(INSTALLATION_ID_FILE),
                snapshot.installation_id.trim().as_bytes(),
            )?;
        }
    } else if let Some(parent) = source_file.parent() {
        let sibling_install_id = parent.join(INSTALLATION_ID_FILE);
        if sibling_install_id.exists() {
            let install_id = fs::read_to_string(&sibling_install_id)
                .with_context(|| format!("Cannot read {}", sibling_install_id.display()))?;
            if !install_id.trim().is_empty() {
                write_private_file(
                    &dir.join(INSTALLATION_ID_FILE),
                    install_id.trim().as_bytes(),
                )?;
            }
        }
    }

    let runtime = build_runtime(&dir)?;
    runtime
        .initialize()
        .await
        .map_err(|e| anyhow!("Invalid or unreadable license_snapshot.json: {e}"))?;
    let dto = runtime.current_state_dto();

    if is_staging {
        push_staging_to_docker(state, &dir)?;
        let _ = fs::remove_dir_all(&dir);
    }

    Ok(dto)
}

fn default_trial_profile(org_id: uuid::Uuid, name: String) -> TrialOrganizationProfile {
    TrialOrganizationProfile {
        id: org_id,
        name,
        name_ar: None,
        slug: "orbis".to_string(),
        institution_type: "school".to_string(),
        organization_size: None,
        educational_track: None,
        country_code: None,
        country_name: None,
        region_name: None,
        city: None,
        admin_name: None,
        admin_email: None,
        admin_phone: None,
    }
}

pub async fn activate_key(
    state: &CliState,
    product_key: &str,
    org_id: uuid::Uuid,
    org_profile: Option<TrialOrganizationProfile>,
) -> Result<LicenseStateDto> {
    let (dir, is_staging) = resolve_working_license_dir(state)?;
    let runtime = build_runtime(&dir)?;
    runtime.initialize().await.map_err(|e| anyhow!("{e}"))?;

    match runtime.activate_product_key(product_key, org_id).await {
        Ok(_) => {}
        Err(orbis_domain::errors::DomainError::LicenseKeyRequiresClaim) => {
            let profile = org_profile
                .unwrap_or_else(|| default_trial_profile(org_id, "Orbis Organization".to_string()));
            runtime
                .redeem_product_key(product_key, profile)
                .await
                .map_err(|e| anyhow!("{e}"))?;
        }
        Err(e) => return Err(anyhow!("{e}")),
    }

    let dto = runtime.current_state_dto();
    if is_staging {
        push_staging_to_docker(state, &dir)?;
        let _ = fs::remove_dir_all(&dir);
    }
    Ok(dto)
}

pub async fn start_trial(
    state: &CliState,
    org_id: uuid::Uuid,
    org_name: &str,
) -> Result<LicenseStateDto> {
    let (dir, is_staging) = resolve_working_license_dir(state)?;
    let runtime = build_runtime(&dir)?;
    runtime.initialize().await.map_err(|e| anyhow!("{e}"))?;

    let profile = default_trial_profile(org_id, org_name.to_string());
    runtime
        .start_trial(profile)
        .await
        .map_err(|e| anyhow!("{e}"))?;
    let dto = runtime.current_state_dto();

    if is_staging {
        push_staging_to_docker(state, &dir)?;
        let _ = fs::remove_dir_all(&dir);
    }
    Ok(dto)
}

pub async fn refresh(state: &CliState, org_id: Option<uuid::Uuid>) -> Result<LicenseStateDto> {
    let (dir, is_staging) = resolve_working_license_dir(state)?;
    let runtime = build_runtime(&dir)?;
    runtime.initialize().await.map_err(|e| anyhow!("{e}"))?;
    runtime.refresh(org_id).await.map_err(|e| anyhow!("{e}"))?;
    let dto = runtime.current_state_dto();

    if is_staging {
        push_staging_to_docker(state, &dir)?;
        let _ = fs::remove_dir_all(&dir);
    }
    Ok(dto)
}

pub async fn deactivate(state: &CliState) -> Result<LicenseStateDto> {
    let (dir, is_staging) = resolve_working_license_dir(state)?;
    let runtime = build_runtime(&dir)?;
    runtime.initialize().await.map_err(|e| anyhow!("{e}"))?;
    runtime.deactivate().await.map_err(|e| anyhow!("{e}"))?;
    let dto = runtime.current_state_dto();

    if is_staging {
        push_staging_to_docker(state, &dir)?;
        let _ = fs::remove_dir_all(&dir);
    }
    Ok(dto)
}

/// Read `(license_id, installation_id, mulverse_base_url)` from the active Orbis license state.
pub async fn read_active_license_credentials(state: &CliState) -> Result<(String, String, String)> {
    let (dir, is_staging) = resolve_working_license_dir(state)?;
    let runtime = build_runtime(&dir)?;
    let init_res = runtime.initialize().await;
    let snapshot = runtime.current_snapshot();
    if is_staging {
        let _ = fs::remove_dir_all(&dir);
    }
    init_res.map_err(|e| anyhow!("{e}"))?;

    let license_id = snapshot
        .license_id()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            anyhow!(
                "No active Mulverse license ID found. Activate a product key first before provisioning Let's Encrypt TLS."
            )
        })?
        .to_string();
    let installation_id = snapshot.installation_id.trim().to_string();
    if installation_id.is_empty() {
        return Err(anyhow!("Installation ID is missing from license state."));
    }
    let mulverse_url = std::env::var("MULVERSE_API_URL")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| {
            std::env::var("MULVERSE_BASE_URL")
                .ok()
                .filter(|v| !v.trim().is_empty())
        })
        .unwrap_or_else(|| orbis_infra::adapters::mulverse_client::DEFAULT_BASE_URL.to_string());

    Ok((license_id, installation_id, mulverse_url))
}

fn write_private_file(path: &Path, contents: &[u8]) -> Result<()> {
    use std::io::Write;
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .with_context(|| format!("Failed to open {}", path.display()))?;
    file.write_all(contents)
        .with_context(|| format!("Failed to write {}", path.display()))?;
    Ok(())
}

fn metadata_text(metadata: Option<&serde_json::Value>, key: &str) -> Option<String> {
    metadata
        .and_then(|value| value.get(key))
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

/// Automatically discover the primary organization profile from the configured Orbis database
/// so product-key redemption (`claim_key`) sends the exact organization identity (`id`, `name`, `slug`).
pub async fn detect_primary_organization_profile(
    state: &CliState,
) -> Option<TrialOrganizationProfile> {
    let db_url = state.host_database_url();
    if db_url.trim().is_empty() {
        return None;
    }
    let db = Database::connect(db_url.replace("mode=rwc", "mode=ro"))
        .await
        .ok()?;
    let stmt = Statement::from_string(
        db.get_database_backend(),
        "SELECT id, name, name_ar, slug, institution_type, metadata FROM organizations ORDER BY created_at ASC LIMIT 1",
    );
    let row = db.query_one(stmt).await.ok()??;
    let id = row.try_get::<uuid::Uuid>("", "id").ok().or_else(|| {
        row.try_get::<String>("", "id")
            .ok()
            .and_then(|s| uuid::Uuid::parse_str(s.trim()).ok())
    })?;
    let name: String = row.try_get("", "name").ok()?;
    let name_ar: Option<String> = row.try_get("", "name_ar").ok().flatten();
    let slug: String = row
        .try_get("", "slug")
        .ok()
        .filter(|s: &String| !s.trim().is_empty())
        .unwrap_or_else(|| default_trial_profile(id, name.clone()).slug);
    let institution_type: String = row
        .try_get("", "institution_type")
        .ok()
        .filter(|s: &String| !s.trim().is_empty())
        .unwrap_or_else(|| "school".to_string());
    let metadata: Option<serde_json::Value> = row
        .try_get::<serde_json::Value>("", "metadata")
        .ok()
        .or_else(|| {
            row.try_get::<String>("", "metadata")
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
        });

    Some(TrialOrganizationProfile {
        id,
        name,
        name_ar,
        slug,
        institution_type,
        organization_size: metadata_text(metadata.as_ref(), "organization_size"),
        educational_track: metadata_text(metadata.as_ref(), "educational_track"),
        country_code: metadata_text(metadata.as_ref(), "country_code"),
        country_name: metadata_text(metadata.as_ref(), "country_name"),
        region_name: metadata_text(metadata.as_ref(), "region_name"),
        city: metadata_text(metadata.as_ref(), "city"),
        admin_name: None,
        admin_email: None,
        admin_phone: None,
    })
}
