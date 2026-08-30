mod environment;
mod launcher;
mod process_tree;

use std::sync::Arc;

use tauri::Manager;

use launcher::LauncherState;

const DESKTOP_ZH_CN_PATCH: &str = include_str!("desktop_i18n.js");

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() -> tauri::Result<()> {
    let state = Arc::new(LauncherState::default());
    let managed_state = Arc::clone(&state);
    let startup_state = Arc::clone(&state);
    let page_load_state = Arc::clone(&state);
    let shutdown_state = Arc::clone(&state);

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(
            |app, _arguments, _working_directory| {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            },
        ))
        .manage(managed_state)
        .setup(move |app| {
            let window = app.get_webview_window("main").ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::NotFound, "Pi Desktop 主窗口未创建")
            })?;
            let log_path = app.path().app_log_dir()?.join("pi-desktop.log");
            let state_path = app.path().app_config_dir()?.join("state.json");
            launcher::spawn(window, Arc::clone(&startup_state), log_path, state_path)?;
            Ok(())
        })
        .on_page_load(move |webview, payload| {
            if page_load_state.should_patch_chinese(payload.url()) {
                let _ = webview.eval(DESKTOP_ZH_CN_PATCH);
            }
        })
        .on_window_event(move |_window, event| {
            if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                shutdown_state.shutdown();
            }
        })
        .build(tauri::generate_context!())?;

    app.run(|_app_handle, _event| {});
    Ok(())
}
