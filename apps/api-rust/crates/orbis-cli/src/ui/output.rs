use colored::*;

/// Enables ANSI / Virtual Terminal processing on Windows consoles so colors
/// and cursor controls render cleanly instead of raw escape sequences (`←[...m`).
/// Falls back to disabling ANSI colors if the host console does not support VT.
pub fn init_terminal() {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::io::AsRawHandle;

        const ENABLE_PROCESSED_OUTPUT: u32 = 0x0001;
        const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;

        unsafe extern "system" {
            fn GetConsoleMode(hConsoleHandle: *mut std::ffi::c_void, lpMode: *mut u32) -> i32;
            fn SetConsoleMode(hConsoleHandle: *mut std::ffi::c_void, dwMode: u32) -> i32;
        }

        fn enable_vt(handle: *mut std::ffi::c_void) -> bool {
            let mut mode: u32 = 0;
            // SAFETY: handle comes from AsRawHandle on std::io::Stdout / Stderr.
            unsafe {
                if GetConsoleMode(handle, &mut mode) == 0 {
                    return false;
                }
                let desired = mode | ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING;
                SetConsoleMode(handle, desired) != 0
            }
        }

        let stdout_ok = enable_vt(std::io::stdout().as_raw_handle());
        let stderr_ok = enable_vt(std::io::stderr().as_raw_handle());
        if stdout_ok || stderr_ok {
            colored::control::set_override(true);
        } else {
            colored::control::set_override(false);
        }
    }
}

// ── Orbis / Mulverse Brand Color Tokens ───────────────────────────────
pub const COLOR_LIME: (u8, u8, u8) = (163, 230, 53); // Orbis Brand Lime (#A3E635)
pub const COLOR_CYAN: (u8, u8, u8) = (56, 189, 248); // Sky Cyan (#38BDF8)
pub const COLOR_INDIGO: (u8, u8, u8) = (99, 102, 241); // Indigo (#6366F1)
pub const COLOR_PURPLE: (u8, u8, u8) = (168, 85, 247); // Purple (#A855F7)
pub const COLOR_PINK: (u8, u8, u8) = (236, 72, 153); // Pink (#EC4899)
pub const COLOR_DOT: (u8, u8, u8) = (190, 242, 100); // Soft Lime Dot (#BEF264)
pub const COLOR_EMERALD: (u8, u8, u8) = (52, 211, 153); // Green (#34D399)
pub const COLOR_AMBER: (u8, u8, u8) = (251, 191, 36); // Amber (#FBBF24)
pub const COLOR_ROSE: (u8, u8, u8) = (248, 113, 113); // Red (#F87171)
pub const COLOR_WHITE: (u8, u8, u8) = (245, 245, 250); // Crisp White (#F5F5FA)
pub const COLOR_MUTED: (u8, u8, u8) = (115, 115, 130); // Muted Gray (#737382)
pub const COLOR_BORDER: (u8, u8, u8) = (60, 60, 75); // Border (#3C3C4B)

pub fn get_environment() -> (&'static str, colored::ColoredString) {
    let env_var = std::env::var("APP_ENV").unwrap_or_else(|_| "development".to_string());
    match env_var.to_lowercase().as_str() {
        "production" | "prod" => (
            "Production",
            "production".truecolor(COLOR_EMERALD.0, COLOR_EMERALD.1, COLOR_EMERALD.2),
        ),
        "staging" | "stage" => (
            "Staging",
            "staging".truecolor(COLOR_AMBER.0, COLOR_AMBER.1, COLOR_AMBER.2),
        ),
        "testing" | "test" => (
            "Testing",
            "testing".truecolor(COLOR_PURPLE.0, COLOR_PURPLE.1, COLOR_PURPLE.2),
        ),
        _ => (
            "Development",
            "development".truecolor(COLOR_CYAN.0, COLOR_CYAN.1, COLOR_CYAN.2),
        ),
    }
}

fn lerp_rgb(c1: (u8, u8, u8), c2: (u8, u8, u8), factor: f32) -> (u8, u8, u8) {
    let f = factor.clamp(0.0, 1.0);
    let r = (c1.0 as f32 + (c2.0 as f32 - c1.0 as f32) * f).round() as u8;
    let g = (c1.1 as f32 + (c2.1 as f32 - c1.1 as f32) * f).round() as u8;
    let b = (c1.2 as f32 + (c2.2 as f32 - c1.2 as f32) * f).round() as u8;
    (r, g, b)
}

fn color_gradient_row(text: &str, is_shadow: bool) -> String {
    let chars: Vec<char> = text.chars().collect();
    let total_len = chars.len().max(1);
    let mut out = String::new();

    for (i, &ch) in chars.iter().enumerate() {
        if ch == ' ' {
            out.push(' ');
            continue;
        }

        let t = (i as f32) / ((total_len - 1) as f32);
        let (r, g, b) = if t <= 0.55 {
            lerp_rgb(COLOR_LIME, COLOR_EMERALD, t / 0.55)
        } else {
            lerp_rgb(COLOR_EMERALD, COLOR_CYAN, (t - 0.55) / 0.45)
        };

        if is_shadow {
            let sr = (r as f32 * 0.40) as u8;
            let sg = (g as f32 * 0.40) as u8;
            let sb = (b as f32 * 0.40) as u8;
            out.push_str(&ch.to_string().truecolor(sr, sg, sb).to_string());
        } else {
            out.push_str(&ch.to_string().truecolor(r, g, b).bold().to_string());
        }
    }
    out
}

/// Renders the Orbis CLI Header Layout using pure ASCII for identical rendering on Windows and Linux.
pub fn print_banner(db_exists: bool, setup_completed: bool, available_update: Option<&str>) {
    // Clear screen cleanly
    print!("{}[2J{}[1;1H", 27 as char, 27 as char);

    let status_text = if setup_completed {
        "[READY]"
            .truecolor(COLOR_LIME.0, COLOR_LIME.1, COLOR_LIME.2)
            .bold()
    } else if db_exists {
        "[PENDING SETUP]"
            .truecolor(COLOR_AMBER.0, COLOR_AMBER.1, COLOR_AMBER.2)
            .bold()
    } else {
        "[UNINITIALIZED]"
            .truecolor(COLOR_ROSE.0, COLOR_ROSE.1, COLOR_ROSE.2)
            .bold()
    };

    let c_lime = |s: &str| s.truecolor(COLOR_LIME.0, COLOR_LIME.1, COLOR_LIME.2).bold();
    let c_emerald = |s: &str| {
        s.truecolor(COLOR_EMERALD.0, COLOR_EMERALD.1, COLOR_EMERALD.2)
            .bold()
    };
    let w = |s: &str| s.truecolor(COLOR_WHITE.0, COLOR_WHITE.1, COLOR_WHITE.2);
    let m = |s: &str| s.truecolor(COLOR_MUTED.0, COLOR_MUTED.1, COLOR_MUTED.2);

    // Pure-ASCII Slant Banner — renders identically on Windows cmd/PowerShell and Linux/macOS.
    let raw_rows = [
        r"   ____  _____  ____  _____  _____     _____ _      _____ ",
        r"  / __ \|  __ \|  _ \|_   _|/ ____|   / ____| |    |_   _|",
        r" | |  | | |__) | |_) | | | | (___    | |    | |      | |  ",
        r" | |  | |  _  /|  _ <  | |  \___ \   | |    | |      | |  ",
        r" | |__| | | \ \| |_) |_| |_ ____) |  | |____| |____ _| |_ ",
        r"  \____/|_|  \_\____/|_____|_____/    \_____|______|_____|",
    ];

    println!();
    for row in &raw_rows {
        println!("  {}", color_gradient_row(row, false));
    }
    println!();

    let version_label = format!("Orbis CLI v{}", env!("CARGO_PKG_VERSION"));
    println!(
        "  {}  {}  {}  {}  {}  {}",
        w(&version_label).bold(),
        status_text,
        m("|"),
        c_lime("by Mulverse"),
        m("|"),
        m("https://www.mulverse.com")
    );
    println!(
        "  {}",
        m("Enterprise Educational Platform - Core, Learning, Live & Autopilot")
    );
    println!(
        "  {}",
        m("--------------------------------------------------------------------")
    );
    println!();

    println!("  {}", w("Quick Start:").bold());
    println!(
        "  1. {}   Configure Docker/Native API, database, and license",
        c_lime("orbis init  ")
    );
    println!(
        "  2. {}   Start Orbis API server, Web UI, or LiveKit SFU",
        c_emerald("orbis start ")
    );
    println!(
        "  3. {}   Verify Docker, database, and TLS readiness",
        c_emerald("orbis doctor")
    );
    println!(
        "  4. {}   Manage LiveKit SFU, or run {} for all commands",
        c_emerald("orbis live  "),
        c_lime("orbis --help")
    );
    println!();

    // Bottom status bar (Gemini CLI Style)
    let config_dir_display = crate::core::config::CliState::state_dir()
        .display()
        .to_string();
    let db_summary = crate::core::config::describe_active_database();
    let update_note = available_update
        .map(|v| {
            format!("  ↑ v{v} available (self-update)")
                .truecolor(COLOR_AMBER.0, COLOR_AMBER.1, COLOR_AMBER.2)
                .to_string()
        })
        .unwrap_or_default();
    println!(
        "  {} ({})    {}    {}{}",
        m(&config_dir_display),
        db_summary.truecolor(COLOR_WHITE.0, COLOR_WHITE.1, COLOR_WHITE.2),
        status_text,
        "https://www.mulverse.com".truecolor(COLOR_MUTED.0, COLOR_MUTED.1, COLOR_MUTED.2),
        update_note
    );
    println!(
        "  {}\n",
        "────────────────────────────────────────────────────────────────────────────────────────"
            .truecolor(COLOR_BORDER.0, COLOR_BORDER.1, COLOR_BORDER.2)
    );
}

// ── Antigravity / Gemini Output Primitives ─────────────────────────────

pub fn print_step(message: &str) {
    println!(
        "  {} {}",
        "▸"
            .truecolor(COLOR_PURPLE.0, COLOR_PURPLE.1, COLOR_PURPLE.2)
            .bold(),
        message
            .truecolor(COLOR_WHITE.0, COLOR_WHITE.1, COLOR_WHITE.2)
            .bold()
    );
}

pub fn print_success(message: &str) {
    println!(
        "  {} {}",
        "✔"
            .truecolor(COLOR_EMERALD.0, COLOR_EMERALD.1, COLOR_EMERALD.2)
            .bold(),
        message.truecolor(COLOR_WHITE.0, COLOR_WHITE.1, COLOR_WHITE.2)
    );
}

pub fn print_warning(message: &str) {
    println!(
        "  {} {}",
        "▲"
            .truecolor(COLOR_AMBER.0, COLOR_AMBER.1, COLOR_AMBER.2)
            .bold(),
        message.truecolor(COLOR_AMBER.0, COLOR_AMBER.1, COLOR_AMBER.2)
    );
}

pub fn print_error(message: &str) {
    println!(
        "  {} {}",
        "✖"
            .truecolor(COLOR_ROSE.0, COLOR_ROSE.1, COLOR_ROSE.2)
            .bold(),
        message.truecolor(COLOR_ROSE.0, COLOR_ROSE.1, COLOR_ROSE.2)
    );
}

pub fn print_info(message: &str) {
    println!(
        "  {} {}",
        "ℹ".truecolor(COLOR_CYAN.0, COLOR_CYAN.1, COLOR_CYAN.2),
        message.truecolor(COLOR_MUTED.0, COLOR_MUTED.1, COLOR_MUTED.2)
    );
}

pub fn print_divider() {
    println!(
        "  {}",
        "────────────────────────────────────────────────────────────────────────────────────────"
            .truecolor(COLOR_BORDER.0, COLOR_BORDER.1, COLOR_BORDER.2)
    );
}

pub fn print_phase_header(phase: u8, total: u8, title: &str) {
    println!();
    println!(
        "  {} {}",
        format!("[ Phase {}/{} ]", phase, total)
            .truecolor(COLOR_CYAN.0, COLOR_CYAN.1, COLOR_CYAN.2)
            .bold(),
        title
            .truecolor(COLOR_WHITE.0, COLOR_WHITE.1, COLOR_WHITE.2)
            .bold()
    );
    println!(
        "  {}",
        "────────────────────────────────────────────────────────────────────────".truecolor(
            COLOR_BORDER.0,
            COLOR_BORDER.1,
            COLOR_BORDER.2
        )
    );
    println!();
}

pub fn print_progress_ok(message: &str) {
    println!(
        "    {} {}",
        "✔".truecolor(COLOR_EMERALD.0, COLOR_EMERALD.1, COLOR_EMERALD.2),
        message
    );
}

pub fn print_progress_fail(message: &str) {
    println!(
        "    {} {}",
        "✖".truecolor(COLOR_ROSE.0, COLOR_ROSE.1, COLOR_ROSE.2),
        message.truecolor(COLOR_ROSE.0, COLOR_ROSE.1, COLOR_ROSE.2)
    );
}

pub fn print_progress_pending(message: &str) {
    println!(
        "    {} {}",
        "◐".truecolor(COLOR_AMBER.0, COLOR_AMBER.1, COLOR_AMBER.2),
        message.truecolor(COLOR_MUTED.0, COLOR_MUTED.1, COLOR_MUTED.2)
    );
}

/// Renders a Gemini-style action card
pub fn print_summary_box(title: &str, items: &[(&str, &str)]) {
    let border = |s: &str| s.truecolor(COLOR_BORDER.0, COLOR_BORDER.1, COLOR_BORDER.2);
    let box_width: usize = 68;

    println!();
    println!(
        "  {}",
        border(&format!(
            "╭─ {} {}",
            title,
            "─".repeat(box_width.saturating_sub(title.len() + 4)) + "╮"
        ))
    );
    for (label, value) in items {
        let content = format!(
            "  {:<22} {}",
            label.truecolor(COLOR_MUTED.0, COLOR_MUTED.1, COLOR_MUTED.2),
            value
                .truecolor(COLOR_WHITE.0, COLOR_WHITE.1, COLOR_WHITE.2)
                .bold()
        );
        let raw_len = 2 + 22 + 1 + value.len();
        let padding = box_width.saturating_sub(raw_len);
        println!(
            "  {} {}{} {}",
            border("│"),
            content,
            " ".repeat(padding),
            border("│")
        );
    }
    println!("  {}", border(&format!("╰{}╯", "─".repeat(box_width))));
    println!();
}

pub fn with_spinner<F, T>(message: &str, f: F) -> T
where
    F: FnOnce() -> T,
{
    use indicatif::{ProgressBar, ProgressStyle};
    use std::time::Duration;

    let pb = ProgressBar::new_spinner();
    pb.set_style(
        ProgressStyle::default_spinner()
            .tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏")
            .template("  {spinner:.magenta} {msg}")
            .unwrap(),
    );
    pb.set_message(message.to_string());
    pb.enable_steady_tick(Duration::from_millis(70));

    let result = f();

    pb.finish_and_clear();
    result
}
