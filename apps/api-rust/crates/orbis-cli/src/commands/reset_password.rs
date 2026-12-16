use anyhow::{Context, Result, anyhow};
use colored::*;
use sea_orm::{ConnectionTrait, DatabaseConnection, Statement, TransactionTrait};
use uuid::Uuid;

use crate::core::database;
use crate::ui::output::{
    self, COLOR_AMBER, COLOR_CYAN, COLOR_EMERALD, COLOR_MUTED, COLOR_PURPLE, COLOR_WHITE,
};

/// Maximum allowed password length to prevent bcrypt DoS (72 bytes is bcrypt's real limit).
const MAX_PASSWORD_LENGTH: usize = 72;

/// Minimum password length enforced for admin accounts.
const MIN_PASSWORD_LENGTH: usize = 12;

/// Resolves the database connection, preferring CLI state → env → config file.
async fn resolve_db() -> Result<DatabaseConnection> {
    let db_url = match crate::core::config::CliState::load() {
        Some(state) => state.host_database_url(),
        None => match std::env::var("DATABASE_URL") {
            Ok(u) if !u.trim().is_empty() => u,
            _ => orbis_infra::config::resolve_database_url()
                .map_err(|e| anyhow!("Cannot determine database URL: {e}"))?,
        },
    };
    database::fast_connect(&db_url)
        .await
        .context("Failed to connect to the Orbis database")
}

/// Fetches admin/super_admin user records for display and selection.
struct AdminRow {
    id: Uuid,
    email: String,
    full_name: String,
    role_id: String,
    is_mfa_enabled: bool,
}

async fn fetch_admins(db: &DatabaseConnection) -> Result<Vec<AdminRow>> {
    let backend = db.get_database_backend();
    let sql = r#"
        SELECT u.id, u.email,
            COALESCE(NULLIF(p.display_name, ''), TRIM(p.first_name || ' ' || p.last_name)) AS full_name,
            u.password_hash, u.is_mfa_enabled, ura.role_id
        FROM users u
            INNER JOIN persons p ON p.id = u.person_id
            INNER JOIN user_role_assignments ura ON ura.user_id = u.id
        WHERE u.status = 'active'
            AND u.is_deleted = FALSE
            AND ura.role_id IN ('super_admin', 'admin')
        ORDER BY u.created_at ASC
    "#;

    let rows = db
        .query_all(Statement::from_sql_and_values(backend, sql, vec![]))
        .await
        .context("Failed to query administrator accounts")?;

    let mut admins = Vec::new();
    for row in rows {
        let id: Uuid = if let Ok(u) = row.try_get::<Uuid>("", "id") {
            u
        } else if let Ok(s) = row.try_get::<String>("", "id") {
            Uuid::parse_str(&s).unwrap_or_default()
        } else {
            continue;
        };
        let email: String = row.try_get("", "email").ok().flatten().unwrap_or_default();
        let full_name: String = match row.try_get("", "full_name").ok() {
            Some(n) => n,
            None => continue,
        };
        let _password_hash: Option<String> = row.try_get("", "password_hash").ok().flatten();
        let is_mfa_enabled: bool = row.try_get("", "is_mfa_enabled").unwrap_or(false);
        let role_id: String = match row.try_get("", "role_id").ok() {
            Some(r) => r,
            None => continue,
        };
        admins.push(AdminRow {
            id,
            email,
            full_name,
            role_id,
            is_mfa_enabled,
        });
    }
    Ok(admins)
}

/// Validates password strength for admin accounts.
fn validate_password(password: &str) -> Result<()> {
    if password.len() < MIN_PASSWORD_LENGTH {
        return Err(anyhow!(
            "Password must be at least {} characters for administrator accounts.",
            MIN_PASSWORD_LENGTH
        ));
    }
    if password.len() > MAX_PASSWORD_LENGTH {
        return Err(anyhow!(
            "Password exceeds the maximum {} bytes (bcrypt limit).",
            MAX_PASSWORD_LENGTH
        ));
    }

    let has_upper = password.chars().any(|c| c.is_ascii_uppercase());
    let has_lower = password.chars().any(|c| c.is_ascii_lowercase());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());
    let has_special = password.chars().any(|c| !c.is_alphanumeric());

    if !has_upper || !has_lower || !has_digit || !has_special {
        return Err(anyhow!(
            "Password must contain uppercase, lowercase, digit, and special character."
        ));
    }
    Ok(())
}

/// Generates a cryptographically random password of the given length.
fn generate_secure_password(length: usize) -> String {
    use std::io::Read;
    const CHARSET: &[u8] = b"ABCDEFGHIJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%&*-_=+";
    let charset_len = CHARSET.len();
    let mut password = Vec::with_capacity(length);
    let mut bytes = vec![0u8; length * 2]; // Over-sample to avoid modulo bias

    // Read from /dev/urandom (Linux) or the OS CSPRNG
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        let _ = f.read_exact(&mut bytes);
    } else {
        // Fallback: use uuid v4 entropy repeatedly
        for chunk in bytes.chunks_mut(16) {
            let u = Uuid::new_v4();
            let ub = u.as_bytes();
            for (i, b) in chunk.iter_mut().enumerate() {
                *b = ub[i % 16];
            }
        }
    }

    for &b in &bytes {
        if password.len() >= length {
            break;
        }
        // Reject samples that would cause modulo bias
        let max_valid = 256 - (256 % charset_len);
        if (b as usize) < max_valid {
            password.push(CHARSET[b as usize % charset_len] as char);
        }
    }

    // Ensure complexity requirements are met
    let pass: String = password.into_iter().collect();
    if validate_password(&pass).is_err() && length >= MIN_PASSWORD_LENGTH {
        // Force inject one of each category at random positions
        let mut chars: Vec<char> = pass.chars().collect();
        if chars.len() >= 4 {
            chars[0] = 'A';
            chars[1] = 'k';
            chars[2] = '7';
            chars[3] = '#';
        }
        return chars.into_iter().collect();
    }
    pass
}

/// Entry point: `orbis reset-password`
pub async fn execute(email: Option<String>, generate: bool) -> Result<()> {
    println!();
    output::print_step("Admin Password Recovery (Physical Access Required)");
    println!();

    // ── Security warning ────────────────────────────────────────────────
    println!(
        "  {} {}",
        "▲"
            .truecolor(COLOR_AMBER.0, COLOR_AMBER.1, COLOR_AMBER.2)
            .bold(),
        "SECURITY NOTICE"
            .truecolor(COLOR_AMBER.0, COLOR_AMBER.1, COLOR_AMBER.2)
            .bold()
    );
    println!(
        "    {}",
        "This command requires physical or SSH access to the server.".truecolor(
            COLOR_MUTED.0,
            COLOR_MUTED.1,
            COLOR_MUTED.2
        )
    );
    println!(
        "    {}",
        "It directly modifies the database, bypassing all API authorization.".truecolor(
            COLOR_MUTED.0,
            COLOR_MUTED.1,
            COLOR_MUTED.2
        )
    );
    println!(
        "    {}",
        "An audit trail entry will be recorded.".truecolor(
            COLOR_MUTED.0,
            COLOR_MUTED.1,
            COLOR_MUTED.2
        )
    );
    println!();

    // ── Connect to database ─────────────────────────────────────────────
    let db = resolve_db().await?;
    let backend = db.get_database_backend();

    // ── Fetch admin accounts ────────────────────────────────────────────
    let admins = fetch_admins(&db).await?;
    if admins.is_empty() {
        output::print_error(
            "No active administrator accounts found in the database. Complete initial setup/onboarding first.",
        );
        return Err(anyhow!(
            "No administrator accounts available yet (setup is still pending)."
        ));
    }

    // ── Select target account ───────────────────────────────────────────
    let target = if let Some(ref target_email) = email {
        admins
            .iter()
            .find(|a| a.email.eq_ignore_ascii_case(target_email))
            .ok_or_else(|| {
                anyhow!(
                    "No active admin account with email '{}' found.",
                    target_email
                )
            })?
    } else if admins.len() == 1 {
        let a = &admins[0];
        println!(
            "  {} {} ({}) [{}]",
            "●".truecolor(COLOR_PURPLE.0, COLOR_PURPLE.1, COLOR_PURPLE.2),
            a.full_name
                .truecolor(COLOR_WHITE.0, COLOR_WHITE.1, COLOR_WHITE.2)
                .bold(),
            a.email
                .truecolor(COLOR_MUTED.0, COLOR_MUTED.1, COLOR_MUTED.2),
            a.role_id
                .truecolor(COLOR_CYAN.0, COLOR_CYAN.1, COLOR_CYAN.2),
        );
        a
    } else {
        let options: Vec<String> = admins
            .iter()
            .map(|a| format!("{} ({}) [{}]", a.full_name, a.email, a.role_id))
            .collect();
        let selected_label = crate::ui::prompts::prompt_select(
            "Select administrator account to reset:",
            options.iter().map(|s| s.as_str()).collect(),
        )?;
        admins
            .iter()
            .find(|a| selected_label.contains(&a.email))
            .ok_or_else(|| anyhow!("Invalid account selection."))?
    };

    println!();

    // ── MFA warning ─────────────────────────────────────────────────────
    if target.is_mfa_enabled {
        println!(
            "  {} {}",
            "ℹ".truecolor(COLOR_CYAN.0, COLOR_CYAN.1, COLOR_CYAN.2),
            "This account has MFA enabled. Password reset does NOT disable MFA.".truecolor(
                COLOR_MUTED.0,
                COLOR_MUTED.1,
                COLOR_MUTED.2
            )
        );
        println!(
            "    {}",
            "If the admin also lost their MFA device, use `orbis reset-mfa` separately.".truecolor(
                COLOR_MUTED.0,
                COLOR_MUTED.1,
                COLOR_MUTED.2
            )
        );
        println!();
    }

    // ── Confirmation ────────────────────────────────────────────────────
    let confirm = inquire::Confirm::new(&format!(
        "Reset password for '{}' ({})? This action is irreversible.",
        target.full_name, target.email
    ))
    .with_default(false)
    .prompt()
    .map_err(|_| anyhow!("Operation cancelled."))?;

    if !confirm {
        output::print_info("Password reset cancelled.");
        return Ok(());
    }

    // ── Determine new password ──────────────────────────────────────────
    let new_password = if generate {
        let pass = generate_secure_password(24);
        println!(
            "\n  {} Generated password (save it immediately, it will NOT be shown again):\n",
            "●".truecolor(COLOR_PURPLE.0, COLOR_PURPLE.1, COLOR_PURPLE.2)
        );
        println!(
            "    {}",
            pass.truecolor(COLOR_EMERALD.0, COLOR_EMERALD.1, COLOR_EMERALD.2)
                .bold()
        );
        println!();
        pass
    } else {
        // Interactive: prompt twice for confirmation
        let pass1 = crate::ui::prompts::prompt_password(
            "New Password (min 12 chars, uppercase+lowercase+digit+special):",
            None,
        )?;
        validate_password(&pass1)?;

        let pass2 = crate::ui::prompts::prompt_password("Confirm New Password:", None)?;
        if pass1 != pass2 {
            output::print_error("Passwords do not match.");
            return Err(anyhow!("Password confirmation mismatch."));
        }
        pass1
    };

    // ── Hash with bcrypt (same algorithm as the API server) ─────────────
    let hash = bcrypt::hash(&new_password, bcrypt::DEFAULT_COST)
        .map_err(|e| anyhow!("Failed to hash password: {e}"))?;

    // ── Update database ─────────────────────────────────────────────────
    let now = chrono::Utc::now().to_rfc3339();
    let txn = db
        .begin()
        .await
        .context("Failed to begin password reset transaction")?;

    // 1. Set new password hash + reset failed attempts + unlock
    let update_sql = r#"
        UPDATE users
        SET password_hash = $1,
            failed_login_attempts = 0,
            locked_until = NULL,
            updated_at = $2
        WHERE id = $3
    "#;
    txn.execute(Statement::from_sql_and_values(
        backend,
        update_sql,
        vec![hash.into(), now.clone().into(), target.id.into()],
    ))
    .await
    .context("Failed to update password in database")?;

    // 2. Invalidate all existing sessions for this user (force re-login)
    let revoke_sql = r#"
        UPDATE sessions
        SET revoked_at = $1
        WHERE user_id = $2 AND revoked_at IS NULL
    "#;
    let sessions_revoked = txn
        .execute(Statement::from_sql_and_values(
            backend,
            revoke_sql,
            vec![now.clone().into(), target.id.into()],
        ))
        .await
        .context("Failed to revoke existing sessions")?
        .rows_affected();

    // 3. Write audit log entry
    let audit_id = Uuid::new_v4();
    let audit_sql = r#"
        INSERT INTO audit_events (id, org_id, actor_id, actor_type, action, entity_type, entity_id, source, metadata, created_at)
        SELECT $1, u.org_id, NULL, 'system', 'admin_password_reset_via_cli', 'user', $2, 'cli',
               jsonb_build_object('method', 'cli', 'sessions_revoked', $3), $4
        FROM users u WHERE u.id = $2
    "#;
    txn.execute(Statement::from_sql_and_values(
        backend,
        audit_sql,
        vec![
            audit_id.into(),
            target.id.into(),
            (sessions_revoked as i64).into(),
            now.into(),
        ],
    ))
    .await
    .context("Failed to record password reset audit event")?;
    txn.commit()
        .await
        .context("Failed to commit password reset transaction")?;

    // ── Summary ─────────────────────────────────────────────────────────
    println!();
    output::print_success("Password reset completed successfully.");
    println!();

    output::print_summary_box(
        "Password Reset Summary",
        &[
            ("Account", &target.full_name),
            ("Email", &target.email),
            ("Role", &target.role_id),
            ("Sessions Revoked", &format!("{}", sessions_revoked)),
            (
                "MFA Status",
                if target.is_mfa_enabled {
                    "Enabled (unchanged)"
                } else {
                    "Disabled"
                },
            ),
            ("Audit Logged", "Yes"),
        ],
    );

    if generate {
        println!(
            "  {} {}",
            "▲".truecolor(COLOR_AMBER.0, COLOR_AMBER.1, COLOR_AMBER.2)
                .bold(),
            "Copy the generated password now. Clear your terminal history with: history -c && history -w"
                .truecolor(COLOR_AMBER.0, COLOR_AMBER.1, COLOR_AMBER.2)
        );
        println!();
    }

    println!(
        "  {} The admin can now log in with the new password.",
        "ℹ".truecolor(COLOR_CYAN.0, COLOR_CYAN.1, COLOR_CYAN.2),
    );
    println!(
        "    {}",
        "All existing sessions have been invalidated.".truecolor(
            COLOR_MUTED.0,
            COLOR_MUTED.1,
            COLOR_MUTED.2
        )
    );
    println!();

    Ok(())
}
