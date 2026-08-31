mod environment;
mod launcher;
mod process_tree;

use std::sync::Arc;

use tauri::Manager;

use launcher::LauncherState;

const DESKTOP_ZH_CN_PATCH: &str = include_str!("desktop_i18n.js");

fn authorize_startup_command(window: &tauri::WebviewWindow) -> Result<(), String> {
    let url = window
        .url()
        .map_err(|error| format!("无法读取当前页面地址：{error}"))?;
    if launcher::startup_page_is_trusted(&url) {
        Ok(())
    } else {
        Err("当前页面无权执行安装或启动操作".to_owned())
    }
}

fn action_paths(
    app: &tauri::AppHandle,
) -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
    let log_path = app
        .path()
        .app_log_dir()
        .map_err(|error| format!("无法确定日志目录：{error}"))?
        .join("pi-desktop.log");
    let state_path = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("无法确定配置目录：{error}"))?
        .join("state.json");
    Ok((log_path, state_path))
}

#[tauri::command]
fn install_components(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    state: tauri::State<'_, Arc<LauncherState>>,
) -> Result<(), String> {
    authorize_startup_command(&window)?;
    let (log_path, state_path) = action_paths(&app)?;
    launcher::spawn_install_components(window, Arc::clone(state.inner()), log_path, state_path)
        .map_err(|error| format!("无法开始安装：{error:#}"))
}

#[tauri::command]
fn continue_to_workspace(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    state: tauri::State<'_, Arc<LauncherState>>,
) -> Result<(), String> {
    authorize_startup_command(&window)?;
    let (log_path, state_path) = action_paths(&app)?;
    launcher::spawn_continue_to_workspace(window, Arc::clone(state.inner()), log_path, state_path)
        .map_err(|error| format!("无法进入工作台：{error:#}"))
}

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
        .invoke_handler(tauri::generate_handler![
            install_components,
            continue_to_workspace
        ])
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
