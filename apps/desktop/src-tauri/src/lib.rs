use image;
#[cfg(target_os = "macos")]
use tauri::TitleBarStyle;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Listener, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_dialog;
use tauri_plugin_process;
use tauri_plugin_updater;
pub mod commands;
pub mod connection;
pub mod events;
pub mod features;
pub mod state;
use connection::ConnectionConfig;
use state::{AppState, BackendState};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
        if let Some(main_window) = app.get_webview_window("main") {
            let _ = main_window.show();
            let _ = main_window.unminimize();
            let _ = main_window.set_focus();
        }

        let deep_links = args
            .into_iter()
            .filter(|argument| argument.starts_with("orbis://"))
            .collect::<Vec<_>>();
        if !deep_links.is_empty() {
            features::deep_link::handle_deep_link(app, deep_links);
        }
    }));
    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_fs::init())
        .on_page_load(|webview, payload| {
            if payload.event() == tauri::webview::PageLoadEvent::Finished
                && webview.label() == "main"
            {
                let _ = webview.show();
                let _ = webview.set_focus();
            }
        })
        .invoke_handler(crate::commands::generate_handlers())
        .setup(move |app| {
            // Add updater plugin conditionally for desktop
            #[cfg(desktop)]
            app.handle()
                .plugin(tauri_plugin_updater::Builder::new().build())?;
            app.manage(commands::system_cmds::PendingUpdateState::default());
            app.manage(BackendState::default());
            // 1. Initialize local AppData directory
            let app_data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("Failed to resolve app data dir: {e}"))?;
            std::fs::create_dir_all(&app_data_dir)
                .map_err(|e| format!("Failed to create app data dir {:?}: {e}", app_data_dir))?;

            // 2. Load connection configuration (works before database is connected)
            let conn_config = ConnectionConfig::load(&app_data_dir);
            let conn_state = commands::connection_cmds::ConnectionState {
                app_data_dir: app_data_dir.clone(),
                config: std::sync::Arc::new(std::sync::RwLock::new(conn_config.clone())),
            };
            app.manage(conn_state);

            // 3. Auto-connect in background if a valid local config exists (non-blocking boot).
            let validation = conn_config.validate(&app_data_dir);
            if connection::ConnectionConfig::config_path(&app_data_dir).exists()
                && validation.is_valid
                && conn_config.mode == connection::ConnectionMode::Local
            {
                let bg_app = app.handle().clone();
                let bg_data_dir = app_data_dir.clone();
                let database_url = conn_config.resolve_database_url(&app_data_dir);
                tauri::async_runtime::spawn(async move {
                    let _lock = crate::features::database_manager::OPERATION_LOCK
                        .lock()
                        .await;
                    if bg_app
                        .try_state::<BackendState>()
                        .is_some_and(|backend| backend.is_initialized())
                    {
                        return;
                    }
                    let init_result = async {
                        let database_url = database_url?;
                        let database_url = database_url
                            .ok_or_else(|| "Database URL is not configured".to_string())?;
                        AppState::init(&bg_data_dir, &database_url, true).await
                    }
                    .await;
                    match init_result {
                        Ok(app_state) => {
                            if let Some(backend) = bg_app.try_state::<BackendState>() {
                                if let Err(err) = backend.replace(Some(app_state)).await {
                                    tracing::warn!("Auto-connect backend swap failed: {err}");
                                }
                            }
                        }
                        Err(e) => {
                            tracing::warn!("Auto-connect failed (user will see setup): {e}");
                        }
                    }
                });
            }
            tauri::async_runtime::spawn(features::database_manager::run_auto_backup_scheduler(
                app.handle().clone(),
            ));

            let app_handle = app.handle().clone();
            let initial_url = WebviewUrl::App("index.html".into());
            // Clone app_handle before it gets moved into closures
            let app_handle_for_deep_links = app_handle.clone();
            let app_handle_for_navigation = app_handle.clone();
            // Register deep links at runtime for development
            #[cfg(debug_assertions)]
            {
                let _ = app_handle.deep_link().register_all();
            }
            // Handle deep link events
            app_handle.deep_link().on_open_url(move |event| {
                let url_strings: Vec<String> =
                    event.urls().iter().map(|url| url.to_string()).collect();
                features::deep_link::handle_deep_link(&app_handle_for_deep_links, url_strings);
            });
            let (width, height, min_width, min_height) =
                if let Ok(Some(monitor)) = app.primary_monitor() {
                    let area = monitor
                        .work_area()
                        .size
                        .to_logical::<f64>(monitor.scale_factor());
                    let min_width = area.width.min(760.0);
                    let min_height = area.height.min(520.0);
                    (
                        (area.width * 0.8).max(min_width),
                        (area.height * 0.8).max(min_height),
                        min_width,
                        min_height,
                    )
                } else {
                    (1200.0, 750.0, 760.0, 520.0)
                };
            let win_builder = WebviewWindowBuilder::new(app, "main", initial_url)
                .title("Orbis")
                .inner_size(width, height)
                .min_inner_size(min_width, min_height)
                .visible(false)
                .center()
                .shadow(true);
            #[cfg(debug_assertions)]
            let win_builder = win_builder.devtools(true);
            #[cfg(target_os = "macos")]
            let win_builder = win_builder
                .decorations(true)
                .title_bar_style(tauri::TitleBarStyle::Overlay)
                .hidden_title(true)
                .transparent(false);
            #[cfg(not(target_os = "macos"))]
            let win_builder = win_builder.decorations(false).transparent(false);
            let window = win_builder
                .disable_drag_drop_handler()
                .on_download(|_window, _event| {
                    println!("Download triggered!");
                    true
                })
                .on_navigation(move |url: &tauri::Url| {
                    if url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost") {
                        return true;
                    }
                    // Allow Vite dev server during `tauri dev`
                    #[cfg(debug_assertions)]
                    if matches!(url.host_str(), Some("localhost") | Some("127.0.0.1")) {
                        return true;
                    }
                    let is_http_or_https = url.scheme() == "http" || url.scheme() == "https";
                    if is_http_or_https {
                        let url_string = url.as_str().to_string();
                        let app_handle_clone = app_handle_for_navigation.clone();
                        tauri::async_runtime::spawn(async move {
                            let _ = tauri_plugin_opener::OpenerExt::opener(&app_handle_clone)
                                .open_url(url_string, None::<String>);
                        });
                        return false;
                    }
                    true
                })
                .build()
                .unwrap();
            configure_webview_media_permissions(&window);
            let window_for_close = window.clone();
            window.on_window_event(move |event| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    if let Err(error) = window_for_close.hide() {
                        tracing::warn!("Failed to hide window after close request: {error}");
                    }
                }
            });
            // Fallback timer to ensure main window shows on first launch
            let window_clone = window.clone();
            tauri::async_runtime::spawn(async move {
                std::thread::sleep(std::time::Duration::from_secs(2));
                if let Ok(is_visible) = window_clone.is_visible() {
                    if !is_visible {
                        let _ = window_clone.show();
                        let _ = window_clone.set_focus();
                    }
                }
            });
            // Set the default app menu to restore the Orbis menu (macOS only, prevents window menu bar on Windows/Linux)
            #[cfg(target_os = "macos")]
            {
                let app_menu = Menu::default(app.handle())?;
                app.set_menu(app_menu)?;
            }
            // Setup simple system tray for search toggle only
            let tray_icon = {
                let icon_bytes = include_bytes!("../icons/tray-icon.png");
                let img = image::load_from_memory(icon_bytes)
                    .map_err(|e| format!("Failed to load tray icon: {}", e))?;
                let rgba = img.to_rgba8();
                let (width, height) = rgba.dimensions();
                Image::new_owned(rgba.into_raw(), width, height)
            };
            let staging_build = commands::system_cmds::is_staging_build(&app.config().identifier);
            let check_updates_label = if staging_build {
                "Updates unavailable for staging builds"
            } else {
                "Check for Updates..."
            };

            let open_item = MenuItem::with_id(app, "show_main", "Open Orbis", true, None::<&str>)?;
            let stop_sharing_item = MenuItem::with_id(
                app,
                "tray_stop_sharing",
                "Stop Screen Sharing / إيقاف مشاركة الشاشة",
                false,
                None::<&str>,
            )?;
            let search_item = MenuItem::with_id(
                app,
                "tray_search",
                "Toggle Quick Search",
                true,
                Some("CmdOrCtrl+K"),
            )?;
            let ai_item =
                MenuItem::with_id(app, "tray_ai", "Toggle Orbis AI", true, Some("CmdOrCtrl+/"))?;
            let connection_item = MenuItem::with_id(
                app,
                "tray_connection",
                "Connection Manager...",
                true,
                None::<&str>,
            )?;

            let reload_item =
                MenuItem::with_id(app, "tray_reload", "Reload Window", true, None::<&str>)?;
            let clear_cache_item =
                MenuItem::with_id(app, "tray_clear_cache", "Clear Cache", true, None::<&str>)?;
            let check_updates_item = MenuItem::with_id(
                app,
                "check_updates",
                check_updates_label,
                !staging_build,
                None::<&str>,
            )?;
            let troubleshooting_menu = Submenu::with_items(
                app,
                "Troubleshooting",
                true,
                &[&reload_item, &clear_cache_item, &check_updates_item],
            )?;

            let exit_item = MenuItem::with_id(app, "exit", "Quit Orbis", true, None::<&str>)?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let sep3 = PredefinedMenuItem::separator(app)?;

            let tray_menu = Menu::with_items(
                app,
                &[
                    &open_item,
                    &stop_sharing_item,
                    &sep1,
                    &search_item,
                    &ai_item,
                    &connection_item,
                    &sep2,
                    &troubleshooting_menu,
                    &sep3,
                    &exit_item,
                ],
            )?;

            // A lesson can run in the main window or in a standalone page.
            let stop_control = stop_sharing_item.clone();
            let sharing_windows = std::sync::Mutex::new(std::collections::HashSet::new());
            app.listen("live-sharing-state", move |event| {
                let Ok((label, sharing)) = serde_json::from_str::<(String, bool)>(event.payload())
                else {
                    return;
                };
                let Ok(mut active) = sharing_windows.lock() else {
                    return;
                };
                if sharing {
                    active.insert(label);
                } else {
                    active.remove(&label);
                }
                let enabled = !active.is_empty();
                drop(active);
                if let Err(error) = stop_control.set_enabled(enabled) {
                    tracing::warn!("Failed to update screen sharing control: {error}");
                }
            });
            let _tray = TrayIconBuilder::new()
                .icon(tray_icon)
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| {
                    let focus_main = || {
                        if let Some(main_window) = app.get_webview_window("main") {
                            let _ = main_window.show();
                            let _ = main_window.unminimize();
                            let _ = main_window.set_focus();
                        }
                    };

                    match event.id.as_ref() {
                        "show_main" => focus_main(),
                        "tray_stop_sharing" => {
                            if let Err(error) = app.emit("live-stop-sharing", ()) {
                                tracing::warn!("Cannot stop presentation from tray: {error}");
                            }
                        }
                        "tray_search" => {
                            focus_main();
                            let _ = app.emit("tray-open-search", ());
                        }
                        "tray_ai" => {
                            focus_main();
                            let _ = app.emit("tray-toggle-ai", ());
                        }
                        "tray_connection" => {
                            let app_handle = app.clone();
                            tauri::async_runtime::spawn(async move {
                                let _ = commands::window_cmds::do_open_connection_window(&app_handle)
                                    .await;
                            });
                        }
                        "tray_reload" => {
                            if let Some(main_window) = app.get_webview_window("main") {
                                let _ = main_window.eval("window.location.reload()");
                            }
                        }
                        "tray_clear_cache" => {
                            if let Ok(cache_dir) = app.path().app_cache_dir() {
                                if cache_dir.exists() {
                                    let _ = std::fs::remove_dir_all(&cache_dir);
                                    let _ = std::fs::create_dir_all(&cache_dir);
                                }
                            }
                            if let Some(main_window) = app.get_webview_window("main") {
                                let _ = main_window.clear_all_browsing_data();
                                let _ = main_window.eval(
                                    "try { localStorage.clear(); sessionStorage.clear(); if (window.caches) { caches.keys().then(keys => Promise.all(keys.map(k => caches.delete(k)))).finally(() => window.location.reload()); } else { window.location.reload(); } } catch (_) { window.location.reload(); }"
                                );
                            }
                        }
                        "check_updates" => {
                            let app_handle = app.clone();
                            tauri::async_runtime::spawn(async move {
                                let _ = commands::window_cmds::check_for_updates(app_handle).await;
                            });
                        }
                        "exit" => {
                            if let Some(backend) = app.try_state::<BackendState>() {
                                tauri::async_runtime::block_on(async move {
                                    backend.shutdown().await;
                                });
                            }
                            app.exit(0);
                        }
                        _ => {}
                    }
                })
                .on_tray_icon_event(move |tray, event| match event {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } => {
                        let app_handle = tray.app_handle();
                        if let Some(main_window) = app_handle.get_webview_window("main") {
                            if main_window.is_visible().unwrap_or(false)
                                && !main_window.is_minimized().unwrap_or(false)
                            {
                                let _ = main_window.hide();
                            } else {
                                let _ = main_window.show();
                                let _ = main_window.unminimize();
                                let _ = main_window.set_focus();
                            }
                        }
                    }
                    _ => {}
                })
                .build(app)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri app")
        .run(|app_handle, event| match event {
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen { .. } => {
                if let Some(main_window) = app_handle.get_webview_window("main") {
                    let _ = main_window.show();
                    let _ = main_window.unminimize();
                    let _ = main_window.set_focus();
                }
            }
            tauri::RunEvent::ExitRequested { api, code, .. } => {
                if code.is_none() {
                    api.prevent_exit();
                    if let Some(main_window) = app_handle.get_webview_window("main") {
                        let _ = main_window.hide();
                    }
                }
            }
            tauri::RunEvent::Exit => {
                if let Some(backend) = app_handle.try_state::<BackendState>() {
                    tauri::async_runtime::block_on(async move {
                        backend.shutdown().await;
                    });
                }
            }
            _ => {}
        });
}

#[cfg(target_os = "linux")]
fn configure_webview_media_permissions(window: &tauri::WebviewWindow) {
    use webkit2gtk::glib::ObjectExt;
    use webkit2gtk::{
        DeviceInfoPermissionRequest, PermissionRequestExt, SecurityManagerExt, SettingsExt,
        UserMediaPermissionRequest, WebContextExt, WebViewExt,
    };

    let _ = window.with_webview(|webview| {
        let wk = webview.inner();
        if let Some(ctx) = WebViewExt::context(&wk)
            && let Some(sec) = ctx.security_manager()
        {
            sec.register_uri_scheme_as_secure("tauri");
            sec.register_uri_scheme_as_cors_enabled("tauri");
        }
        if let Some(settings) = WebViewExt::settings(&wk) {
            settings.set_enable_webrtc(true);
            settings.set_enable_media_stream(true);
            settings.set_enable_mediasource(true);
        }
        wk.connect_permission_request(|_, request| {
            if request.is::<UserMediaPermissionRequest>()
                || request.is::<DeviceInfoPermissionRequest>()
            {
                request.allow();
                return true;
            }
            false
        });
    });
}

#[cfg(not(target_os = "linux"))]
fn configure_webview_media_permissions(_window: &tauri::WebviewWindow) {}
