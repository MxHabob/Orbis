// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "linux")]
fn configure_linux_webkit_environment() {
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        // SAFETY: Called once at the very start of `main` on a single thread
        // before Tokio, GTK, or WebKitGTK initializes any background threads.
        // WebKitGTK 2.42+ DMABUF rendering frequently produces a black/blank
        // window on Linux across Wayland, X11, NVIDIA, AMD, and Intel drivers.
        unsafe {
            std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    configure_linux_webkit_environment();

    orbis_desktop_lib::run();
}
