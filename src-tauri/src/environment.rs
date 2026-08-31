use std::collections::HashSet;
use std::env;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Context, Result};
use semver::Version;
use serde::{Deserialize, Serialize};

use crate::process_tree::{hide_console, output_with_timeout};

const PI_PACKAGE: &str = "@earendil-works/pi-coding-agent";
const PI_PACKAGE_PATH: &str = "@earendil-works/pi-coding-agent";
const PI_WEB_PACKAGE: &str = "@agegr/pi-web";
const PI_WEB_PACKAGE_PATH: &str = "@agegr/pi-web";
const NPM_REGISTRY: &str = "https://registry.npmjs.org/";
const NPM_REGISTRY_ARG: &str = "--registry=https://registry.npmjs.org/";
const UPDATE_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
const COMMAND_TIMEOUT: Duration = Duration::from_secs(12);
const MAINTENANCE_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const MINIMUM_NODE_MAJOR: u64 = 22;
const MINIMUM_NODE_MINOR: u64 = 19;
const MINIMUM_NODE_PATCH: u64 = 0;

const INSTALL_NODE_COMMAND: &str = "winget install OpenJS.NodeJS.LTS";
const INSTALL_PI_COMMAND: &str =
    "npm install -g --ignore-scripts @earendil-works/pi-coding-agent@latest";
const UPDATE_PI_COMMAND: &str = "pi update";
const INSTALL_PI_WEB_COMMAND: &str = "npm install -g @agegr/pi-web@latest";
const PI_LATEST_SPEC: &str = "@earendil-works/pi-coding-agent@latest";
const PI_WEB_LATEST_SPEC: &str = "@agegr/pi-web@latest";

#[derive(Debug)]
pub(crate) struct PiWebInstall {
    pub(crate) root: PathBuf,
    pub(crate) next_cli: PathBuf,
    pub(crate) version: String,
}

#[derive(Debug)]
pub(crate) struct Inspection {
    pub(crate) node: Option<PathBuf>,
    pub(crate) pi_web: Option<PiWebInstall>,
    pub(crate) report: EnvironmentReport,
    pub(crate) maintenance_actions: Vec<MaintenanceAction>,
    pub(crate) should_pause: bool,
    pub(crate) diagnostics: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MaintenanceAction {
    InstallNode,
    UpdateNode,
    InstallPi,
    UpdatePi,
    InstallPiWeb,
    UpdatePiWeb,
}

impl MaintenanceAction {
    pub(crate) const fn status_message(self) -> &'static str {
        match self {
            Self::InstallNode => "正在安装 Node.js",
            Self::UpdateNode => "正在更新 Node.js",
            Self::InstallPi => "正在安装 Pi",
            Self::UpdatePi => "正在更新 Pi",
            Self::InstallPiWeb => "正在安装 Pi Web",
            Self::UpdatePiWeb => "正在更新 Pi Web",
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::InstallNode => "安装 Node.js",
            Self::UpdateNode => "更新 Node.js",
            Self::InstallPi => "安装 Pi",
            Self::UpdatePi => "更新 Pi",
            Self::InstallPiWeb => "安装 Pi Web",
            Self::UpdatePiWeb => "更新 Pi Web",
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EnvironmentReport {
    pub(crate) first_run: bool,
    pub(crate) title: String,
    pub(crate) message: String,
    pub(crate) components: Vec<ComponentReport>,
    pub(crate) commands: Vec<CommandSuggestion>,
    pub(crate) update_check_message: String,
    pub(crate) can_continue: bool,
    pub(crate) continue_label: String,
    pub(crate) maintenance_available: bool,
    pub(crate) maintenance_label: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
enum ComponentState {
    Ready,
    UpdateAvailable,
    Missing,
    Blocked,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ComponentReport {
    id: &'static str,
    label: &'static str,
    installed_version: Option<String>,
    latest_version: Option<String>,
    state: ComponentState,
    detail: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CommandSuggestion {
    label: String,
    command: String,
}

#[derive(Debug)]
struct PackageInstall {
    root: PathBuf,
    version: String,
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(default)]
struct PersistedState {
    setup_complete: bool,
    last_update_check: Option<u64>,
    latest_pi: Option<String>,
    latest_pi_web: Option<String>,
}

pub(crate) fn inspect(state_path: &Path) -> Inspection {
    let mut diagnostics = Vec::new();
    let mut persisted = load_state(state_path, &mut diagnostics);
    let first_run = !persisted.setup_complete;

    let node_candidate = match resolve_node() {
        Ok(path) => Some(path),
        Err(error) => {
            diagnostics.push(error.to_string());
            None
        }
    };
    let node_version = node_candidate
        .as_deref()
        .and_then(|node| match read_node_version(node) {
            Ok(version) => Some(version),
            Err(error) => {
                diagnostics.push(format!("Node.js 版本检查失败: {error:#}"));
                None
            }
        });
    let node_is_supported = node_version.as_ref().is_some_and(node_version_is_supported);
    let runtime_node = node_is_supported.then(|| node_candidate.clone()).flatten();

    let pi = find_package(
        node_candidate.as_deref(),
        "PI_DESKTOP_PI_DIR",
        PI_PACKAGE,
        PI_PACKAGE_PATH,
        false,
    );
    let pi_web_package = find_package(
        node_candidate.as_deref(),
        "PI_DESKTOP_PI_WEB_DIR",
        PI_WEB_PACKAGE,
        PI_WEB_PACKAGE_PATH,
        true,
    );

    let now = unix_timestamp();
    let cache_is_fresh = persisted
        .last_update_check
        .is_some_and(|last| now.saturating_sub(last) < UPDATE_INTERVAL.as_secs());
    let needs_remote_check = first_run
        || !cache_is_fresh
        || persisted.latest_pi.is_none()
        || persisted.latest_pi_web.is_none();

    let mut update_check_message = if cache_is_fresh {
        "使用最近 24 小时内的更新检查结果".to_owned()
    } else {
        "尚未连接更新服务".to_owned()
    };

    if needs_remote_check {
        if let (Some(node), Some(npm_cli)) = (
            node_candidate.as_deref(),
            node_candidate.as_deref().and_then(resolve_npm_cli),
        ) {
            let (latest_pi, latest_pi_web) = check_latest_versions(node, &npm_cli);
            let pi_succeeded = match latest_pi {
                Ok(version) => {
                    persisted.latest_pi = Some(version);
                    true
                }
                Err(error) => {
                    diagnostics.push(format!("Pi 更新检查失败: {error:#}"));
                    false
                }
            };
            let pi_web_succeeded = match latest_pi_web {
                Ok(version) => {
                    persisted.latest_pi_web = Some(version);
                    true
                }
                Err(error) => {
                    diagnostics.push(format!("Pi Web 更新检查失败: {error:#}"));
                    false
                }
            };

            if pi_succeeded && pi_web_succeeded {
                persisted.last_update_check = Some(now);
                update_check_message = "已通过 npm 官方注册表检查最新版本".to_owned();
            } else if persisted.latest_pi.is_some() || persisted.latest_pi_web.is_some() {
                update_check_message = "本次联网检查失败，正在使用上次结果".to_owned();
            } else {
                update_check_message = "暂时无法连接更新服务，不影响本地使用".to_owned();
            }
        } else {
            diagnostics.push("未找到 npm CLI，跳过远程更新检查".to_owned());
            update_check_message = "未找到 npm，暂时无法联网检查更新".to_owned();
        }
    }

    let node_component = node_component(node_version.as_ref(), node_candidate.is_some());
    let pi_component = package_component("pi", "Pi", pi.as_ref(), persisted.latest_pi.as_deref());
    let pi_web_component = package_component(
        "piWeb",
        "Pi Web",
        pi_web_package.as_ref(),
        persisted.latest_pi_web.as_deref(),
    );

    let updates_available =
        [pi_component.state, pi_web_component.state].contains(&ComponentState::UpdateAvailable);
    let all_setup = node_component.state == ComponentState::Ready
        && pi_component.state != ComponentState::Missing
        && pi_web_component.state != ComponentState::Missing;
    let can_continue = runtime_node.is_some() && pi_web_package.is_some();
    let should_pause = startup_should_pause(all_setup, updates_available);
    let maintenance_actions = planned_maintenance_actions(
        node_component.state,
        pi_component.state,
        pi_web_component.state,
    );

    persisted.setup_complete = all_setup;
    if let Err(error) = save_state(state_path, &persisted) {
        diagnostics.push(format!("无法保存首次启动状态: {error:#}"));
    }

    let maintenance_label = maintenance_button_label(&maintenance_actions);
    let (title, message) = report_copy(
        first_run,
        can_continue,
        pi.is_some(),
        updates_available,
        maintenance_label,
    );
    let commands = suggested_commands(&node_component, &pi_component, &pi_web_component);
    let continue_label = if updates_available {
        "稍后更新，进入工作台"
    } else if pi.is_none() {
        "暂时进入工作台"
    } else {
        "进入工作台"
    }
    .to_owned();

    let pi_web = pi_web_package.map(|package| PiWebInstall {
        next_cli: package.root.join("node_modules/next/dist/bin/next"),
        root: package.root,
        version: package.version,
    });

    Inspection {
        node: runtime_node,
        pi_web,
        report: EnvironmentReport {
            first_run,
            title,
            message,
            components: vec![node_component, pi_component, pi_web_component],
            commands,
            update_check_message,
            can_continue,
            continue_label,
            maintenance_available: !maintenance_actions.is_empty(),
            maintenance_label: maintenance_label.to_owned(),
        },
        maintenance_actions,
        should_pause,
        diagnostics,
    }
}

fn startup_should_pause(all_setup: bool, updates_available: bool) -> bool {
    !all_setup || updates_available
}

fn maintenance_button_label(actions: &[MaintenanceAction]) -> &'static str {
    let has_install = actions.iter().any(|action| {
        matches!(
            action,
            MaintenanceAction::InstallNode
                | MaintenanceAction::InstallPi
                | MaintenanceAction::InstallPiWeb
        )
    });
    let has_update = actions.iter().any(|action| {
        matches!(
            action,
            MaintenanceAction::UpdateNode
                | MaintenanceAction::UpdatePi
                | MaintenanceAction::UpdatePiWeb
        )
    });

    match (has_install, has_update) {
        (true, true) => "安装并更新组件",
        (true, false) => "安装缺失组件",
        (false, true) => "更新组件",
        (false, false) => "",
    }
}

fn planned_maintenance_actions(
    node: ComponentState,
    pi: ComponentState,
    pi_web: ComponentState,
) -> Vec<MaintenanceAction> {
    let mut actions = Vec::new();

    match node {
        ComponentState::Missing => actions.push(MaintenanceAction::InstallNode),
        ComponentState::Blocked => actions.push(MaintenanceAction::UpdateNode),
        ComponentState::Ready | ComponentState::UpdateAvailable => {}
    }
    match pi {
        ComponentState::Missing => actions.push(MaintenanceAction::InstallPi),
        ComponentState::UpdateAvailable => actions.push(MaintenanceAction::UpdatePi),
        ComponentState::Ready | ComponentState::Blocked => {}
    }
    match pi_web {
        ComponentState::Missing => actions.push(MaintenanceAction::InstallPiWeb),
        ComponentState::UpdateAvailable => actions.push(MaintenanceAction::UpdatePiWeb),
        ComponentState::Ready | ComponentState::Blocked => {}
    }

    actions
}

pub(crate) fn run_maintenance(action: MaintenanceAction) -> Result<String> {
    match action {
        MaintenanceAction::InstallNode | MaintenanceAction::UpdateNode => {
            run_node_maintenance(action)
        }
        MaintenanceAction::InstallPi
        | MaintenanceAction::UpdatePi
        | MaintenanceAction::InstallPiWeb
        | MaintenanceAction::UpdatePiWeb => run_npm_maintenance(action),
    }
}

fn run_node_maintenance(action: MaintenanceAction) -> Result<String> {
    let winget = resolve_winget()?;
    let operation = if action == MaintenanceAction::InstallNode {
        "install"
    } else {
        "upgrade"
    };
    let mut command = Command::new(&winget);
    command
        .args([
            operation,
            "--id",
            "OpenJS.NodeJS.LTS",
            "--exact",
            "--source",
            "winget",
            "--accept-package-agreements",
            "--accept-source-agreements",
            "--disable-interactivity",
            "--silent",
        ])
        .env("NO_COLOR", "1")
        .stdin(Stdio::null());
    hide_console(&mut command);
    run_maintenance_command(&mut command, action.label())
}

fn run_npm_maintenance(action: MaintenanceAction) -> Result<String> {
    let node = resolve_node().context("安装或更新 npm 包时未找到 Node.js")?;
    let npm_cli = resolve_npm_cli(&node).ok_or_else(|| anyhow!("未找到 npm CLI"))?;
    let package = match action {
        MaintenanceAction::InstallPi | MaintenanceAction::UpdatePi => PI_LATEST_SPEC,
        MaintenanceAction::InstallPiWeb | MaintenanceAction::UpdatePiWeb => PI_WEB_LATEST_SPEC,
        MaintenanceAction::InstallNode | MaintenanceAction::UpdateNode => {
            bail!("Node.js 维护操作不能通过 npm 执行")
        }
    };

    let mut command = Command::new(&node);
    command
        .arg(&npm_cli)
        .args([
            "install",
            "--global",
            "--ignore-scripts",
            "--no-audit",
            "--no-fund",
            "--no-progress",
            "--loglevel=error",
            NPM_REGISTRY_ARG,
            package,
        ])
        .env("NO_COLOR", "1")
        .env("NPM_CONFIG_UPDATE_NOTIFIER", "false")
        .env_remove("NODE_OPTIONS")
        .stdin(Stdio::null());
    hide_console(&mut command);
    run_maintenance_command(&mut command, action.label())
}

fn run_maintenance_command(command: &mut Command, label: &str) -> Result<String> {
    let output = output_with_timeout(command, MAINTENANCE_TIMEOUT)
        .with_context(|| format!("{label}未能完成"))?;
    let details = bounded_command_output(&output.stdout, &output.stderr);
    if !output.status.success() {
        bail!(
            "{label}失败（{}）{}",
            output.status,
            if details.is_empty() {
                String::new()
            } else {
                format!("：{details}")
            }
        );
    }

    Ok(if details.is_empty() {
        format!("{label}已完成")
    } else {
        details
    })
}

fn bounded_command_output(stdout: &[u8], stderr: &[u8]) -> String {
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(stdout),
        String::from_utf8_lossy(stderr)
    );
    text.trim().chars().take(4_000).collect()
}

fn report_copy(
    first_run: bool,
    can_continue: bool,
    pi_installed: bool,
    updates_available: bool,
    maintenance_label: &str,
) -> (String, String) {
    if !can_continue {
        return (
            "检测到缺失组件".to_owned(),
            format!("点击下方“{maintenance_label}”后，Pi Desktop 才会开始处理。"),
        );
    }
    if !pi_installed {
        return (
            "尚未检测到 Pi".to_owned(),
            format!("Pi Web 可以运行；点击“{maintenance_label}”可安装 Pi，也可以暂时进入工作台。"),
        );
    }
    if updates_available {
        return (
            "发现可用更新".to_owned(),
            format!("点击“{maintenance_label}”确认更新，或暂时进入工作台。"),
        );
    }
    if first_run {
        return (
            "环境检查完成".to_owned(),
            "Node.js、Pi 与 Pi Web 均已就绪，后续将每 24 小时自动检查更新。".to_owned(),
        );
    }

    ("环境已就绪".to_owned(), "本机组件状态正常。".to_owned())
}

fn suggested_commands(
    node: &ComponentReport,
    pi: &ComponentReport,
    pi_web: &ComponentReport,
) -> Vec<CommandSuggestion> {
    let mut commands = Vec::new();

    if matches!(
        node.state,
        ComponentState::Missing | ComponentState::Blocked
    ) {
        commands.push(CommandSuggestion {
            label: "安装或更新 Node.js".to_owned(),
            command: INSTALL_NODE_COMMAND.to_owned(),
        });
    }
    match pi.state {
        ComponentState::Missing => commands.push(CommandSuggestion {
            label: "安装 Pi".to_owned(),
            command: INSTALL_PI_COMMAND.to_owned(),
        }),
        ComponentState::UpdateAvailable => commands.push(CommandSuggestion {
            label: "更新 Pi".to_owned(),
            command: UPDATE_PI_COMMAND.to_owned(),
        }),
        ComponentState::Ready | ComponentState::Blocked => {}
    }
    if matches!(
        pi_web.state,
        ComponentState::Missing | ComponentState::UpdateAvailable
    ) {
        commands.push(CommandSuggestion {
            label: if pi_web.state == ComponentState::Missing {
                "安装 Pi Web"
            } else {
                "更新 Pi Web"
            }
            .to_owned(),
            command: INSTALL_PI_WEB_COMMAND.to_owned(),
        });
    }

    commands
}

fn node_component(version: Option<&Version>, executable_found: bool) -> ComponentReport {
    let minimum = minimum_node_version();
    match version {
        Some(version) if node_version_is_supported(version) => ComponentReport {
            id: "node",
            label: "Node.js",
            installed_version: Some(version.to_string()),
            latest_version: None,
            state: ComponentState::Ready,
            detail: format!("满足最低要求 v{minimum}"),
        },
        Some(version) => ComponentReport {
            id: "node",
            label: "Node.js",
            installed_version: Some(version.to_string()),
            latest_version: None,
            state: ComponentState::Blocked,
            detail: format!("版本过低，需要 v{minimum} 或更高版本"),
        },
        None if executable_found => ComponentReport {
            id: "node",
            label: "Node.js",
            installed_version: None,
            latest_version: None,
            state: ComponentState::Blocked,
            detail: "无法读取版本，请重新安装 Node.js".to_owned(),
        },
        None => ComponentReport {
            id: "node",
            label: "Node.js",
            installed_version: None,
            latest_version: None,
            state: ComponentState::Missing,
            detail: format!("未安装，需要 v{minimum} 或更高版本"),
        },
    }
}

fn package_component(
    id: &'static str,
    label: &'static str,
    installed: Option<&PackageInstall>,
    latest: Option<&str>,
) -> ComponentReport {
    let latest_version = latest.map(str::to_owned);
    match installed {
        None => ComponentReport {
            id,
            label,
            installed_version: None,
            latest_version,
            state: ComponentState::Missing,
            detail: latest.map_or_else(
                || "未安装".to_owned(),
                |version| format!("未安装；当前最新版 v{version}"),
            ),
        },
        Some(installed)
            if latest.is_some_and(|value| version_is_newer(value, &installed.version)) =>
        {
            let latest = latest.unwrap_or_default();
            ComponentReport {
                id,
                label,
                installed_version: Some(installed.version.clone()),
                latest_version: Some(latest.to_owned()),
                state: ComponentState::UpdateAvailable,
                detail: format!("已安装 v{}，可更新至 v{latest}", installed.version),
            }
        }
        Some(installed) => ComponentReport {
            id,
            label,
            installed_version: Some(installed.version.clone()),
            latest_version,
            state: ComponentState::Ready,
            detail: latest.map_or_else(
                || format!("已安装 v{}；最新版本暂未查询", installed.version),
                |_| format!("v{} 已是最新版本", installed.version),
            ),
        },
    }
}

fn minimum_node_version() -> Version {
    Version::new(MINIMUM_NODE_MAJOR, MINIMUM_NODE_MINOR, MINIMUM_NODE_PATCH)
}

fn node_version_is_supported(version: &Version) -> bool {
    version >= &minimum_node_version()
}

fn version_is_newer(latest: &str, installed: &str) -> bool {
    match (Version::parse(latest), Version::parse(installed)) {
        (Ok(latest), Ok(installed)) => latest > installed,
        _ => false,
    }
}

fn resolve_winget() -> Result<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(local_app_data) = env::var_os("LOCALAPPDATA") {
        candidates.push(PathBuf::from(local_app_data).join("Microsoft/WindowsApps/winget.exe"));
    }
    if let Some(path) = env::var_os("PATH") {
        candidates.extend(env::split_paths(&path).map(|directory| directory.join("winget.exe")));
    }

    candidates
        .into_iter()
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| anyhow!("未找到 winget，无法安装或更新 Node.js"))
}

fn resolve_node() -> Result<PathBuf> {
    if let Some(override_path) = env::var_os("PI_DESKTOP_NODE") {
        return validate_file(
            PathBuf::from(override_path),
            "PI_DESKTOP_NODE 指定的 Node.js",
        );
    }

    let mut candidates = Vec::new();
    for variable in ["ProgramW6432", "ProgramFiles"] {
        if let Some(directory) = env::var_os(variable) {
            candidates.push(PathBuf::from(directory).join("nodejs/node.exe"));
        }
    }
    if let Some(path) = env::var_os("PATH") {
        candidates.extend(env::split_paths(&path).map(|directory| directory.join("node.exe")));
    }

    candidates
        .into_iter()
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| anyhow!("未找到 Node.js"))
}

fn read_node_version(node: &Path) -> Result<Version> {
    let mut command = Command::new(node);
    command.arg("--version").stdin(Stdio::null());
    hide_console(&mut command);
    let output = output_with_timeout(&mut command, Duration::from_secs(5))
        .with_context(|| format!("无法运行 Node.js：{}", node.display()))?;
    if !output.status.success() {
        bail!("Node.js 版本检查失败（{}）", output.status);
    }

    let text = String::from_utf8(output.stdout).context("Node.js 返回了无效的版本文本")?;
    let normalized = text.trim().strip_prefix('v').unwrap_or(text.trim());
    Version::parse(normalized).with_context(|| format!("无法解析 Node.js 版本：{text}"))
}

fn find_package(
    node: Option<&Path>,
    override_variable: &str,
    expected_name: &str,
    package_path: &str,
    require_pi_web_build: bool,
) -> Option<PackageInstall> {
    if let Some(override_path) = env::var_os(override_variable) {
        return validate_package(
            &PathBuf::from(override_path),
            expected_name,
            require_pi_web_build,
        )
        .ok();
    }

    let mut candidates = Vec::new();
    if let Some(app_data) = env::var_os("APPDATA") {
        candidates.push(
            PathBuf::from(app_data)
                .join("npm/node_modules")
                .join(package_path),
        );
    }
    if let Some(prefix) = env::var_os("NPM_CONFIG_PREFIX") {
        candidates.push(
            PathBuf::from(prefix)
                .join("node_modules")
                .join(package_path),
        );
    }
    if let Some(path) = env::var_os("PATH") {
        candidates.extend(
            env::split_paths(&path)
                .map(|directory| directory.join("node_modules").join(package_path)),
        );
    }
    if let Some(root) = node.and_then(npm_global_root) {
        candidates.push(root.join(package_path));
    }

    let mut visited = HashSet::new();
    candidates.into_iter().find_map(|candidate| {
        if !visited.insert(candidate.clone()) {
            return None;
        }
        validate_package(&candidate, expected_name, require_pi_web_build).ok()
    })
}

fn validate_package(
    root: &Path,
    expected_name: &str,
    require_pi_web_build: bool,
) -> Result<PackageInstall> {
    let package_path = root.join("package.json");
    let package_file = File::open(&package_path)
        .with_context(|| format!("无法读取 {}", package_path.display()))?;
    let package: serde_json::Value =
        serde_json::from_reader(package_file).context("package.json 格式无效")?;
    if package.get("name").and_then(serde_json::Value::as_str) != Some(expected_name) {
        bail!("包名不匹配：{}", root.display());
    }

    let version = package
        .get("version")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| anyhow!("package.json 缺少版本号"))?
        .to_owned();
    Version::parse(&version).with_context(|| format!("包版本格式无效：{version}"))?;

    if require_pi_web_build
        && (!root.join("node_modules/next/dist/bin/next").is_file()
            || !root.join(".next/BUILD_ID").is_file())
    {
        bail!("Pi Web 安装不完整：{}", root.display());
    }

    Ok(PackageInstall {
        root: root.to_path_buf(),
        version,
    })
}

fn resolve_npm_cli(node: &Path) -> Option<PathBuf> {
    let mut candidates = vec![node.parent()?.join("node_modules/npm/bin/npm-cli.js")];
    if let Some(app_data) = env::var_os("APPDATA") {
        candidates.push(PathBuf::from(app_data).join("npm/node_modules/npm/bin/npm-cli.js"));
    }
    if let Some(path) = env::var_os("PATH") {
        candidates.extend(
            env::split_paths(&path)
                .map(|directory| directory.join("node_modules/npm/bin/npm-cli.js")),
        );
    }
    candidates.into_iter().find(|candidate| candidate.is_file())
}

fn npm_global_root(node: &Path) -> Option<PathBuf> {
    let npm_cli = resolve_npm_cli(node)?;
    let mut command = Command::new(node);
    command
        .arg(npm_cli)
        .args(["root", "--global"])
        .stdin(Stdio::null());
    hide_console(&mut command);
    let output = output_with_timeout(&mut command, Duration::from_secs(5)).ok()?;
    if !output.status.success() {
        return None;
    }

    let stdout = String::from_utf8(output.stdout).ok()?;
    let root = stdout.lines().find(|line| !line.trim().is_empty())?.trim();
    Some(PathBuf::from(root))
}

fn check_latest_versions(node: &Path, npm_cli: &Path) -> (Result<String>, Result<String>) {
    thread::scope(|scope| {
        let pi = scope.spawn(|| latest_package_version(node, npm_cli, PI_PACKAGE));
        let pi_web = scope.spawn(|| latest_package_version(node, npm_cli, PI_WEB_PACKAGE));

        let pi_result = pi
            .join()
            .map_err(|_| anyhow!("Pi 更新检查线程异常退出"))
            .and_then(|result| result);
        let pi_web_result = pi_web
            .join()
            .map_err(|_| anyhow!("Pi Web 更新检查线程异常退出"))
            .and_then(|result| result);
        (pi_result, pi_web_result)
    })
}

fn latest_package_version(node: &Path, npm_cli: &Path, package: &str) -> Result<String> {
    let mut command = Command::new(node);
    command
        .arg(npm_cli)
        .args(["view", package, "version", "--json"])
        .arg(format!("--registry={NPM_REGISTRY}"))
        .args([
            "--fetch-retries=0",
            "--fetch-timeout=8000",
            "--loglevel=error",
        ])
        .stdin(Stdio::null());
    hide_console(&mut command);

    let output = output_with_timeout(&mut command, COMMAND_TIMEOUT)
        .with_context(|| format!("查询 {package} 最新版本超时"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let summary: String = stderr.chars().take(300).collect();
        bail!("npm 查询失败（{}）：{}", output.status, summary.trim());
    }

    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).context("npm 返回了无效 JSON")?;
    let version = match value {
        serde_json::Value::String(version) => version,
        serde_json::Value::Array(versions) => versions
            .into_iter()
            .rev()
            .find_map(|value| value.as_str().map(str::to_owned))
            .ok_or_else(|| anyhow!("npm 没有返回版本号"))?,
        _ => bail!("npm 没有返回版本号"),
    };
    Version::parse(&version).with_context(|| format!("npm 返回了无效版本号：{version}"))?;
    Ok(version)
}

fn load_state(path: &Path, diagnostics: &mut Vec<String>) -> PersistedState {
    match File::open(path) {
        Ok(file) => match serde_json::from_reader(file) {
            Ok(state) => state,
            Err(error) => {
                diagnostics.push(format!("首次启动状态文件无效，将重新检查: {error}"));
                PersistedState::default()
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => PersistedState::default(),
        Err(error) => {
            diagnostics.push(format!("无法读取首次启动状态: {error}"));
            PersistedState::default()
        }
    }
}

fn save_state(path: &Path, state: &PersistedState) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("无法创建状态目录 {}", parent.display()))?;
    }
    let content = serde_json::to_vec_pretty(state).context("无法序列化启动状态")?;
    fs::write(path, content).with_context(|| format!("无法写入状态文件 {}", path.display()))
}

fn unix_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn validate_file(path: PathBuf, description: &str) -> Result<PathBuf> {
    if path.is_file() {
        Ok(path)
    } else {
        bail!("{description}不存在：{}", path.display())
    }
}

#[cfg(test)]
mod tests {
    use semver::Version;

    use super::{
        maintenance_button_label, node_version_is_supported, package_component,
        planned_maintenance_actions, startup_should_pause, version_is_newer, ComponentState,
        MaintenanceAction, PackageInstall,
    };
    use std::path::PathBuf;

    #[test]
    fn startup_should_not_pause_when_all_components_are_current() {
        assert!(!startup_should_pause(true, false));
    }

    #[test]
    fn maintenance_plan_should_install_missing_components() {
        let actions = planned_maintenance_actions(
            ComponentState::Missing,
            ComponentState::Missing,
            ComponentState::Missing,
        );

        assert_eq!(
            actions,
            vec![
                MaintenanceAction::InstallNode,
                MaintenanceAction::InstallPi,
                MaintenanceAction::InstallPiWeb,
            ]
        );
    }

    #[test]
    fn maintenance_button_should_offer_install_for_missing_components() {
        let label = maintenance_button_label(&[MaintenanceAction::InstallPiWeb]);

        assert_eq!(label, "安装缺失组件");
    }

    #[test]
    fn maintenance_button_should_offer_update_for_outdated_components() {
        let label = maintenance_button_label(&[MaintenanceAction::UpdatePiWeb]);

        assert_eq!(label, "更新组件");
    }

    #[test]
    fn maintenance_button_should_describe_mixed_actions() {
        let label = maintenance_button_label(&[
            MaintenanceAction::InstallPi,
            MaintenanceAction::UpdatePiWeb,
        ]);

        assert_eq!(label, "安装并更新组件");
    }

    #[test]
    fn maintenance_plan_should_update_outdated_components() {
        let actions = planned_maintenance_actions(
            ComponentState::Blocked,
            ComponentState::UpdateAvailable,
            ComponentState::UpdateAvailable,
        );

        assert_eq!(
            actions,
            vec![
                MaintenanceAction::UpdateNode,
                MaintenanceAction::UpdatePi,
                MaintenanceAction::UpdatePiWeb,
            ]
        );
    }

    #[test]
    fn maintenance_plan_should_skip_current_components() {
        let actions = planned_maintenance_actions(
            ComponentState::Ready,
            ComponentState::Ready,
            ComponentState::Ready,
        );

        assert!(actions.is_empty());
    }

    #[test]
    fn node_version_should_accept_minimum_supported_version() {
        let version = Version::new(22, 19, 0);

        assert!(node_version_is_supported(&version));
    }

    #[test]
    fn node_version_should_reject_older_minor_version() {
        let version = Version::new(22, 18, 9);

        assert!(!node_version_is_supported(&version));
    }

    #[test]
    fn version_is_newer_should_compare_semver_not_text() {
        assert!(version_is_newer("0.10.0", "0.9.9"));
    }

    #[test]
    fn package_component_should_report_available_update() {
        let installed = PackageInstall {
            root: PathBuf::from("test"),
            version: "1.2.3".to_owned(),
        };

        let component = package_component("pi", "Pi", Some(&installed), Some("1.3.0"));

        assert_eq!(component.state, ComponentState::UpdateAvailable);
    }

    #[test]
    fn package_component_should_report_missing_install() {
        let component = package_component("pi", "Pi", None, Some("1.3.0"));

        assert_eq!(component.state, ComponentState::Missing);
    }
}
