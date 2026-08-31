use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use tauri::WebviewWindow;

use crate::environment::{self, EnvironmentReport, PiWebInstall};
use crate::process_tree::{hide_console, ServerProcess};

const LOOPBACK_HOST: &str = "127.0.0.1";
const PREFERRED_PORT: u16 = 30_141;
const STARTUP_TIMEOUT: Duration = Duration::from_secs(90);
const POLL_INTERVAL: Duration = Duration::from_millis(150);
const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Default)]
pub(crate) struct LauncherState {
    server: Mutex<Option<ServerProcess>>,
    workspace_port: Mutex<Option<u16>>,
    user_action_running: AtomicBool,
    shutting_down: AtomicBool,
}

impl LauncherState {
    fn install_server(&self, server: ServerProcess) -> Result<()> {
        let mut current = self
            .server
            .lock()
            .map_err(|_| anyhow!("Pi Web 进程状态锁已损坏"))?;

        if self.is_shutting_down() {
            bail!("Pi Desktop 正在退出");
        }
        if current.is_some() {
            bail!("Pi Web 进程已经启动");
        }

        *current = Some(server);
        Ok(())
    }

    fn poll_server(&self) -> Result<Option<ExitStatus>> {
        let mut current = self
            .server
            .lock()
            .map_err(|_| anyhow!("Pi Web 进程状态锁已损坏"))?;
        let server = current
            .as_mut()
            .ok_or_else(|| anyhow!("Pi Web 进程不存在"))?;
        server.try_wait()
    }

    fn stop_server(&self) {
        let server = self
            .server
            .lock()
            .ok()
            .and_then(|mut current| current.take());
        if let Ok(mut port) = self.workspace_port.lock() {
            *port = None;
        }
        drop(server);
    }

    fn set_workspace_port(&self, port: u16) -> Result<()> {
        let mut current = self
            .workspace_port
            .lock()
            .map_err(|_| anyhow!("Pi Web 地址状态锁已损坏"))?;
        *current = Some(port);
        Ok(())
    }

    pub(crate) fn should_patch_chinese(&self, url: &tauri::Url) -> bool {
        if url.scheme() != "http" || url.host_str() != Some(LOOPBACK_HOST) {
            return false;
        }
        self.workspace_port
            .lock()
            .is_ok_and(|port| *port == url.port())
    }

    pub(crate) fn shutdown(&self) {
        self.shutting_down.store(true, Ordering::Release);
        self.stop_server();
    }

    fn begin_user_action(&self) -> Result<()> {
        self.user_action_running
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| ())
            .map_err(|_| anyhow!("已有安装或启动操作正在进行"))
    }

    fn finish_user_action(&self) {
        self.user_action_running.store(false, Ordering::Release);
    }

    fn is_shutting_down(&self) -> bool {
        self.shutting_down.load(Ordering::Acquire)
    }
}

#[derive(Clone, Copy)]
enum UserAction {
    InstallComponents,
    ContinueToWorkspace,
}

pub(crate) fn spawn(
    window: WebviewWindow,
    state: Arc<LauncherState>,
    log_path: PathBuf,
    state_path: PathBuf,
) -> Result<()> {
    thread::Builder::new()
        .name("pi-web-launcher".to_owned())
        .spawn(move || {
            let result = launch(&window, &state, &log_path, &state_path);
            if let Err(error) = result {
                state.stop_server();
                let message = "Pi Desktop 没有成功启动";
                let details = format!("{error:#}\n\n日志：{}", log_path.display());
                let _ = append_log(&log_path, &format!("启动失败: {error:#}"));

                if !state.is_shutting_down() {
                    let _ = show_error(&window, message, &details);
                }
            }
        })
        .context("无法创建 Pi Web 启动线程")?;

    Ok(())
}

fn launch(
    window: &WebviewWindow,
    state: &LauncherState,
    log_path: &Path,
    state_path: &Path,
) -> Result<()> {
    prepare_log(log_path)?;
    append_log(log_path, "Pi Desktop 正在启动")?;

    show_status(window, "正在检查 Node.js、Pi、Pi Web 与可用更新")?;
    let inspection = environment::inspect(state_path);
    for diagnostic in &inspection.diagnostics {
        append_log(log_path, diagnostic)?;
    }

    if inspection.should_pause {
        show_environment(window, &inspection.report)?;
        append_log(log_path, "检测到待处理组件，等待用户确认")?;
        return Ok(());
    }

    open_workspace(window, state, log_path, &inspection)
}

pub(crate) fn startup_page_is_trusted(url: &tauri::Url) -> bool {
    let trusted_origin = matches!(
        (url.scheme(), url.host_str()),
        ("tauri", Some("localhost")) | ("http" | "https", Some("tauri.localhost"))
    );
    trusted_origin
        && matches!(url.path(), "/" | "/index.html")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
}

pub(crate) fn spawn_install_components(
    window: WebviewWindow,
    state: Arc<LauncherState>,
    log_path: PathBuf,
    state_path: PathBuf,
) -> Result<()> {
    spawn_user_action(
        window,
        state,
        log_path,
        state_path,
        UserAction::InstallComponents,
    )
}

pub(crate) fn spawn_continue_to_workspace(
    window: WebviewWindow,
    state: Arc<LauncherState>,
    log_path: PathBuf,
    state_path: PathBuf,
) -> Result<()> {
    spawn_user_action(
        window,
        state,
        log_path,
        state_path,
        UserAction::ContinueToWorkspace,
    )
}

fn spawn_user_action(
    window: WebviewWindow,
    state: Arc<LauncherState>,
    log_path: PathBuf,
    state_path: PathBuf,
    action: UserAction,
) -> Result<()> {
    state.begin_user_action()?;
    let thread_state = Arc::clone(&state);
    let spawn_result = thread::Builder::new()
        .name("pi-desktop-user-action".to_owned())
        .spawn(move || {
            let result = match action {
                UserAction::InstallComponents => {
                    install_components(&window, &thread_state, &log_path, &state_path)
                }
                UserAction::ContinueToWorkspace => {
                    continue_to_workspace(&window, &thread_state, &log_path, &state_path)
                }
            };

            if let Err(error) = result {
                thread_state.stop_server();
                let details = format!("{error:#}\n\n日志：{}", log_path.display());
                let _ = append_log(&log_path, &format!("用户操作失败: {error:#}"));
                if !thread_state.is_shutting_down() {
                    let _ = show_error(&window, "操作未能完成", &details);
                }
            }
            thread_state.finish_user_action();
        });

    if let Err(error) = spawn_result {
        state.finish_user_action();
        return Err(error).context("无法创建用户确认操作线程");
    }
    Ok(())
}

fn install_components(
    window: &WebviewWindow,
    state: &LauncherState,
    log_path: &Path,
    state_path: &Path,
) -> Result<()> {
    append_log(log_path, "用户已确认安装或更新组件")?;
    let inspection = environment::inspect(state_path);
    for diagnostic in &inspection.diagnostics {
        append_log(log_path, diagnostic)?;
    }

    let mut failed_maintenance = None;
    for action in inspection.maintenance_actions.iter().copied() {
        if state.is_shutting_down() {
            return Ok(());
        }

        show_status(window, action.status_message())?;
        append_log(log_path, action.status_message())?;
        match environment::run_maintenance(action) {
            Ok(output) => append_log(log_path, &format!("{}: {output}", action.label()))?,
            Err(error) => {
                append_log(log_path, &format!("{}失败: {error:#}", action.label()))?;
                failed_maintenance = Some(action);
                break;
            }
        }
    }

    show_status(window, "正在重新检查本机环境与版本")?;
    let mut inspection = environment::inspect(state_path);
    for diagnostic in &inspection.diagnostics {
        append_log(log_path, diagnostic)?;
    }

    if inspection.should_pause {
        inspection.report.title = "安装或更新未完成".to_owned();
        inspection.report.message = failed_maintenance.map_or_else(
            || "仍有组件需要处理，可以重试或使用下方备用命令。".to_owned(),
            |action| format!("{}未能完成，可以重试或使用下方备用命令。", action.label()),
        );
        show_environment(window, &inspection.report)?;
        return Ok(());
    }

    open_workspace(window, state, log_path, &inspection)
}

fn continue_to_workspace(
    window: &WebviewWindow,
    state: &LauncherState,
    log_path: &Path,
    state_path: &Path,
) -> Result<()> {
    append_log(log_path, "用户选择暂时跳过安装或更新")?;
    show_status(window, "正在启动本地工作台")?;
    let mut inspection = environment::inspect(state_path);
    for diagnostic in &inspection.diagnostics {
        append_log(log_path, diagnostic)?;
    }

    if !inspection.report.can_continue {
        inspection.report.title = "暂时无法进入工作台".to_owned();
        inspection.report.message = "请先点击安装按钮补齐必要组件。".to_owned();
        show_environment(window, &inspection.report)?;
        return Ok(());
    }

    open_workspace(window, state, log_path, &inspection)
}

fn open_workspace(
    window: &WebviewWindow,
    state: &LauncherState,
    log_path: &Path,
    inspection: &environment::Inspection,
) -> Result<()> {
    let node = inspection
        .node
        .as_deref()
        .ok_or_else(|| anyhow!("未找到可用的 Node.js"))?;
    let pi_web = inspection
        .pi_web
        .as_ref()
        .ok_or_else(|| anyhow!("未找到可用的 Pi Web"))?;

    append_log(
        log_path,
        &format!("Pi Web {}: {}", pi_web.version, pi_web.root.display()),
    )?;
    show_status(window, "环境检查完成，正在启动本地工作台")?;
    let url = start_server(node, pi_web, state, log_path)?;
    navigate_to_workspace(window, &url)?;
    append_log(log_path, "Pi Web 已在桌面窗口中打开")?;
    Ok(())
}

fn start_server(
    node: &Path,
    pi_web: &PiWebInstall,
    state: &LauncherState,
    log_path: &Path,
) -> Result<String> {
    let port = select_port()?;
    append_log(log_path, &format!("使用本地地址 {LOOPBACK_HOST}:{port}"))?;

    let log_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
        .with_context(|| format!("无法打开日志文件 {}", log_path.display()))?;
    let log_stderr = log_file
        .try_clone()
        .context("无法为 Pi Web 复制日志文件句柄")?;

    let mut command = Command::new(node);
    command
        .arg(&pi_web.next_cli)
        .args(["start", "-p"])
        .arg(port.to_string())
        .args(["-H", LOOPBACK_HOST])
        .current_dir(&pi_web.root)
        .env("NODE_ENV", "production")
        .env("PI_WEB_HOSTNAME", LOOPBACK_HOST)
        .env("PI_WEB_NO_OPEN", "1")
        .env("NO_COLOR", "1")
        .env_remove("PI_WEB_PASSWORD")
        .stdin(Stdio::null())
        .stdout(Stdio::from(log_file))
        .stderr(Stdio::from(log_stderr));
    hide_console(&mut command);

    let server = ServerProcess::spawn(&mut command)?;
    state.install_server(server)?;
    wait_until_ready(state, port)?;
    state.set_workspace_port(port)?;

    Ok(format!("http://{LOOPBACK_HOST}:{port}"))
}

fn wait_until_ready(state: &LauncherState, port: u16) -> Result<()> {
    let started = Instant::now();

    while started.elapsed() < STARTUP_TIMEOUT {
        if state.is_shutting_down() {
            return Ok(());
        }

        if let Some(status) = state.poll_server()? {
            bail!("Pi Web 进程提前退出（{status}）");
        }

        if http_server_is_ready(port) {
            return Ok(());
        }

        thread::sleep(POLL_INTERVAL);
    }

    bail!("等待 Pi Web 启动超时（{} 秒）", STARTUP_TIMEOUT.as_secs())
}

fn http_server_is_ready(port: u16) -> bool {
    let address = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port));
    let Ok(mut stream) = TcpStream::connect_timeout(&address, Duration::from_millis(300)) else {
        return false;
    };

    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
    let request = format!(
        "GET / HTTP/1.1\r\nHost: {LOOPBACK_HOST}:{port}\r\nConnection: close\r\nUser-Agent: Pi-Desktop\r\n\r\n"
    );
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }

    let mut response = [0_u8; 512];
    let Ok(bytes_read) = stream.read(&mut response) else {
        return false;
    };
    let response = String::from_utf8_lossy(&response[..bytes_read]);

    parse_http_status(&response).is_some_and(|status| (200..400).contains(&status))
}

fn parse_http_status(response: &str) -> Option<u16> {
    response
        .lines()
        .next()?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

fn select_port() -> Result<u16> {
    for port in PREFERRED_PORT..PREFERRED_PORT.saturating_add(10) {
        if TcpListener::bind((LOOPBACK_HOST, port)).is_ok() {
            return Ok(port);
        }
    }

    let listener =
        TcpListener::bind((LOOPBACK_HOST, 0)).context("无法在本机回环地址上分配 Pi Web 端口")?;
    let port = listener
        .local_addr()
        .context("无法读取 Pi Web 本地端口")?
        .port();
    Ok(port)
}

fn prepare_log(log_path: &Path) -> Result<()> {
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("无法创建日志目录 {}", parent.display()))?;
    }

    if fs::metadata(log_path).is_ok_and(|metadata| metadata.len() > MAX_LOG_BYTES) {
        let previous = log_path.with_file_name("pi-desktop.previous.log");
        let _ = fs::remove_file(&previous);
        fs::rename(log_path, &previous).with_context(|| {
            format!(
                "无法轮换日志文件 {} 到 {}",
                log_path.display(),
                previous.display()
            )
        })?;
    }

    Ok(())
}

fn append_log(log_path: &Path, message: &str) -> Result<()> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
        .with_context(|| format!("无法写入日志文件 {}", log_path.display()))?;
    writeln!(file, "[Pi Desktop] {message}").context("无法写入 Pi Desktop 日志")
}

fn navigate_to_workspace(window: &WebviewWindow, url: &str) -> Result<()> {
    let encoded_url = serde_json::to_string(url).context("无法编码 Pi Web 地址")?;
    window
        .eval(format!("window.location.replace({encoded_url});"))
        .context("无法在桌面窗口中打开 Pi Web")
}

fn show_status(window: &WebviewWindow, message: &str) -> Result<()> {
    let message = serde_json::to_string(message).context("无法编码启动状态")?;
    window
        .eval(format!(
            "window.__piDesktopPendingStatus={message};if(window.piDesktop){{window.piDesktop.setStatus({message});delete window.__piDesktopPendingStatus;}}"
        ))
        .context("无法更新 Pi Desktop 启动状态")
}

fn show_environment(window: &WebviewWindow, report: &EnvironmentReport) -> Result<()> {
    let report = serde_json::to_string(report).context("无法编码环境检查结果")?;
    window
        .eval(format!(
            "window.__piDesktopPendingEnvironment={report};if(window.piDesktop){{window.piDesktop.showEnvironment({report});delete window.__piDesktopPendingEnvironment;}}"
        ))
        .context("无法显示环境检查结果")
}

fn show_error(window: &WebviewWindow, message: &str, details: &str) -> Result<()> {
    let message = serde_json::to_string(message).context("无法编码错误消息")?;
    let details = serde_json::to_string(details).context("无法编码错误详情")?;
    window
        .eval(format!(
            "window.__piDesktopPendingError=[{message},{details}];if(window.piDesktop){{window.piDesktop.showError({message},{details});delete window.__piDesktopPendingError;}}"
        ))
        .context("无法显示 Pi Desktop 启动错误")
}

#[cfg(test)]
mod tests {
    use super::{parse_http_status, startup_page_is_trusted};

    #[test]
    fn startup_page_should_trust_tauri_asset_origin() {
        let url = tauri::Url::parse("tauri://localhost/index.html").unwrap();

        assert!(startup_page_is_trusted(&url));
    }

    #[test]
    fn startup_page_should_trust_windows_asset_origin() {
        let url = tauri::Url::parse("http://tauri.localhost/").unwrap();

        assert!(startup_page_is_trusted(&url));
    }

    #[test]
    fn startup_page_should_reject_pi_web_origin() {
        let url = tauri::Url::parse("http://127.0.0.1:30141/").unwrap();

        assert!(!startup_page_is_trusted(&url));
    }

    #[test]
    fn parse_http_status_should_read_success_code() {
        let status = parse_http_status("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n");

        assert_eq!(status, Some(200));
    }

    #[test]
    fn parse_http_status_should_reject_invalid_response() {
        let status = parse_http_status("not-http");

        assert_eq!(status, None);
    }
}
