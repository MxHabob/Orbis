use anyhow::{Result, anyhow};
use futures_util::StreamExt;
use indicatif::{ProgressBar, ProgressStyle};
use reqwest::Client;
use reqwest::header::USER_AGENT;
use serde::Deserialize;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::core::config::CliState;
use crate::ui::output;

pub const DEFAULT_R2_BASE_URL: &str = "https://updates.mulverse.com/orbis";

#[derive(Deserialize, Debug)]
struct R2ComponentManifest {
    pub version: String,
    #[serde(default)]
    pub tag: String,
    #[serde(default)]
    pub platforms: HashMap<String, R2PlatformAsset>,
}

#[derive(Deserialize, Debug)]
struct R2PlatformAsset {
    pub filename: String,
    pub url: String,
}

fn r2_base_url() -> String {
    std::env::var("ORBIS_RELEASES_BASE_URL")
        .ok()
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_R2_BASE_URL.to_string())
}

fn current_platform_keys() -> Vec<&'static str> {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        vec!["windows-x86_64", "windows"]
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        vec!["windows-aarch64", "windows-arm64", "windows"]
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        vec!["darwin-aarch64", "macos-aarch64", "macos"]
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        vec!["darwin-x86_64", "macos-x86_64", "macos"]
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        vec!["linux-aarch64", "linux-arm64", "linux"]
    } else {
        vec!["linux-x86_64", "linux"]
    }
}

/// Downloads and installs `orbis-server` for the current platform from Cloudflare R2
/// (`https://updates.mulverse.com/orbis/api/latest.json`).
/// Returns `Ok(Some(binary_path))` when installed, or `Ok(None)` if no native API binary
/// is published for this OS/architecture (for example Windows, which uses Docker).
pub async fn download_and_install_server_binary() -> Result<Option<PathBuf>> {
    let client = Client::new();
    let manifest_url = format!("{}/api/latest.json", r2_base_url());
    output::print_progress_pending(&format!(
        "Checking latest Orbis API release on R2 ({manifest_url})..."
    ));

    let res = client
        .get(&manifest_url)
        .header(
            USER_AGENT,
            format!("orbis-cli/{}", env!("CARGO_PKG_VERSION")),
        )
        .send()
        .await?;

    if !res.status().is_success() {
        return Err(anyhow!(
            "Failed to fetch Orbis API manifest from R2 ({}): HTTP {}",
            manifest_url,
            res.status()
        ));
    }

    let manifest: R2ComponentManifest = res.json().await?;
    let label = if manifest.tag.is_empty() {
        format!("v{}", manifest.version)
    } else {
        manifest.tag.clone()
    };
    output::print_progress_ok(&format!("Found R2 release {label}"));

    let asset = find_matching_api_asset(&manifest.platforms);
    let Some(asset) = asset else {
        return Ok(None);
    };

    let bin_dir = CliState::bin_dir();
    fs::create_dir_all(&bin_dir)?;

    let target_bin_name = if cfg!(windows) {
        "orbis-server.exe"
    } else {
        "orbis-server"
    };
    let installed_bin = bin_dir.join(target_bin_name);
    let archive_path = bin_dir.join(&asset.filename);

    output::print_step(&format!("Downloading {} from R2...", asset.filename));
    download_file_to(&client, &asset.url, &archive_path).await?;

    if asset.filename.ends_with(".tar.gz") || asset.filename.ends_with(".tgz") {
        let status = Command::new("tar")
            .args([
                "-xzf",
                &archive_path.to_string_lossy(),
                "-C",
                &bin_dir.to_string_lossy(),
            ])
            .status()?;
        let _ = fs::remove_file(&archive_path);
        if !status.success() {
            return Err(anyhow!("Failed to extract {}", asset.filename));
        }
    } else if asset.filename.ends_with(".zip") {
        #[cfg(target_os = "windows")]
        {
            let status = Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-Command",
                    &format!(
                        "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
                        archive_path.display(),
                        bin_dir.display()
                    ),
                ])
                .status()?;
            let _ = fs::remove_file(&archive_path);
            if !status.success() {
                return Err(anyhow!("Failed to extract {}", asset.filename));
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let status = Command::new("unzip")
                .args([
                    "-o",
                    &archive_path.to_string_lossy(),
                    "-d",
                    &bin_dir.to_string_lossy(),
                ])
                .status()?;
            let _ = fs::remove_file(&archive_path);
            if !status.success() {
                return Err(anyhow!("Failed to extract {}", asset.filename));
            }
        }
    } else if archive_path != installed_bin {
        fs::rename(&archive_path, &installed_bin)?;
    }

    if !installed_bin.exists() {
        return Err(anyhow!(
            "Downloaded {} but `{}` was not found after extraction.",
            asset.filename,
            installed_bin.display()
        ));
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&installed_bin)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&installed_bin, perms)?;
    }

    output::print_success(&format!(
        "Installed Orbis API binary at {}",
        installed_bin.display()
    ));
    Ok(Some(installed_bin))
}

fn find_matching_api_asset(
    platforms: &HashMap<String, R2PlatformAsset>,
) -> Option<&R2PlatformAsset> {
    for key in current_platform_keys() {
        if let Some(asset) = platforms.get(key) {
            let lower = asset.filename.to_lowercase();
            // Skip docker deployment bundle (.tar.gz / .yml) if a docker bundle slipped into platforms
            if !lower.contains("docker") {
                return Some(asset);
            }
        }
    }

    let os_token = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };

    platforms.values().find(|a| {
        let lower = a.filename.to_lowercase();
        !lower.contains("docker")
            && ((lower.contains("orbis-api") && lower.contains(os_token))
                || (cfg!(target_os = "windows") && lower == "orbis-server.exe")
                || (cfg!(target_os = "linux") && lower == "orbis-server"))
    })
}

async fn download_file_to(client: &Client, url: &str, dest_path: &Path) -> Result<()> {
    let res = client
        .get(url)
        .header(
            USER_AGENT,
            format!("orbis-cli/{}", env!("CARGO_PKG_VERSION")),
        )
        .send()
        .await?;

    if !res.status().is_success() {
        return Err(anyhow!(
            "Failed to download from R2 ({}): HTTP {}",
            url,
            res.status()
        ));
    }

    let total_size = res.content_length().unwrap_or(0);
    let pb = ProgressBar::new(total_size);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{spinner:.green} [{elapsed_precise}] [{wide_bar:.cyan/blue}] {bytes}/{total_bytes} ({eta})")
            .unwrap()
            .progress_chars("#>-"),
    );

    let mut file = File::create(dest_path)?;
    let mut downloaded: u64 = 0;
    let mut stream = res.bytes_stream();

    while let Some(item) = stream.next().await {
        let chunk = item?;
        file.write_all(&chunk)?;
        let new = std::cmp::min(downloaded + (chunk.len() as u64), total_size);
        downloaded = new;
        pb.set_position(new);
    }

    pb.finish_with_message("Download complete");
    Ok(())
}
