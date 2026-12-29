//! Linux（KDE Plasma 6）设置后端。窗口信息由 KWin 提供；与主程序之间走 D-Bus。
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use mousetroke_linux::{app, clipboard, desktop, identity, kwin, launch};

use crate::{keys, EngineStatus, Msg, MsgResult, RunningApp};

mod autostart;
pub mod icons;
pub mod picker;

pub use mousetroke_core::schema::default_config_path;
pub use mousetroke_linux::system::{languages as system_langs, log_path};

/// 设置程序单独构建（主程序不依赖 WebKitGTK），主程序在同一文件夹。
pub fn engine_exe() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.with_file_name("mousetroke")).filter(|p| p.is_file())
}

pub fn engine_status() -> EngineStatus {
    EngineStatus { running: kwin::app_running(), autostart: autostart::is_enabled(), exe_found: engine_exe().is_some() }
}

pub fn setup(app: &tauri::App) {
    use gtk::prelude::WidgetExt;
    use tauri::Manager;
    use tokio::signal::unix::{signal, SignalKind};
    use webkit2gtk::WebViewExt;

    let window = app.get_webview_window("main").expect("main 窗口"); // i18n:allow 内部断言
    // 关窗时先结束网页子进程：它自行退出时，退出清理与还在释放显卡资源的线程抢跑，常会段错误并弹出系统的崩溃通知
    let _ = window.with_webview(|webview| {
        let webview = webview.inner();
        if let Some(top) = webview.toplevel() {
            top.connect_destroy(move |_| webview.terminate_web_process());
        }
    });
    // 升级、卸载安装包和注销时会收到退出信号：与点关闭按钮一样，先保存再关窗
    tauri::async_runtime::spawn(async move {
        if let Ok(mut terminate) = signal(SignalKind::terminate()) {
            terminate.recv().await;
            let _ = window.close();
        }
    });
}
pub fn refresh_texts(_window: &tauri::WebviewWindow) {}
/// 趣味特效首版没有，界面不显示。
pub fn play_effect(_effect: mousetroke_core::presets::native::FunEffect) {}

/// Wayland 程序不能把自己切到前台，请 KWin 切换。
pub fn bring_to_front() {
    std::thread::spawn(|| {
        let script = format!(
            "const w = workspace.windowList().find((w) => w.pid === {} && w.normalWindow); if (w) {{ w.minimized = false; workspace.activeWindow = w; }} reply(\"\");",
            std::process::id()
        );
        if let Err(e) = kwin::query(&script) {
            eprintln!("mousetroke-settings: {e}");
        }
    });
}

/// 录制画布在页面中的位置与页面大小；屏幕位置由主程序按 KWin 的窗口外框推算。
pub fn send_canvas(rect: Option<[f64; 6]>) {
    let text = rect.map(|r| r.map(|v| v.to_string()).join(" ")).unwrap_or_default();
    std::thread::spawn(move || app::forward("Canvas", &text));
}

pub fn running_apps() -> Vec<RunningApp> {
    #[derive(serde::Deserialize)]
    struct Window(String, String, u32, String);
    let script = "reply(JSON.stringify(workspace.windowList().filter((w) => w.normalWindow).map((w) => [String(w.desktopFileName), String(w.resourceClass), Math.max(w.pid, 0), w.caption])));";
    let windows: Vec<Window> = match kwin::query(script).map(|text| serde_json::from_str(&text)) {
        Ok(Ok(windows)) => windows,
        failed => {
            eprintln!("mousetroke-settings: window list: {:?}", failed.err());
            return Vec::new();
        }
    };
    let mut seen = std::collections::HashSet::new();
    windows
        .into_iter()
        .filter(|w| w.2 != std::process::id())
        .filter_map(|Window(file, class, pid, title)| Some(RunningApp { exe: identity::app_identity(&file, &class, identity::exe_of(pid).as_deref())?, title }))
        .filter(|a| a.exe != "plasmashell" && seen.insert(a.exe.clone()))
        .map(|a| RunningApp { title: app_display_name(&a.exe).unwrap_or(a.title), exe: a.exe })
        .collect()
}

pub fn app_display_name(identity: &str) -> Option<String> {
    desktop::find(identity).map(|e| e.name).filter(|n| !n.is_empty())
}

pub fn installed_apps() -> Vec<RunningApp> {
    let mut apps: Vec<_> = desktop::all().into_iter().filter(|e| !e.hidden && !e.id.starts_with("org.mousetroke.")).map(|e| RunningApp { exe: e.id, title: e.name }).collect();
    apps.sort_by_key(|a| a.title.to_lowercase());
    apps
}

pub fn set_autostart(on: bool, exe: &Path) -> Result<(), String> {
    autostart::set(on, exe).map_err(|e| e.to_string())
}

pub fn start_engine(exe: &Path, config: &Path) -> std::io::Result<()> {
    let config = if config == default_config_path() { vec![] } else { vec!["--config".as_ref(), config.as_os_str()] };
    launch::run(exe, config)?;
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        if kwin::app_running() {
            break;
        }
    }
    Ok(())
}

fn opened(result: std::io::Result<()>) -> MsgResult<()> {
    result.map_err(|e| Msg::new(keys::PRESET_STATUS_FAILED, &[("error", e.to_string())]))
}
pub fn open_file(path: &Path) -> MsgResult<()> {
    opened(launch::open_path(path))
}
pub fn open_folder(path: &Path) -> MsgResult<()> {
    open_file(path)
}
pub fn open_url(url: &str) -> MsgResult<()> {
    opened(launch::open_url(url, None))
}

/// 在文件管理器里选中文件；没有这个接口的文件管理器就打开所在文件夹。
pub fn reveal_config(path: &Path) {
    let uri = format!("file://{}", path.to_string_lossy().split('/').map(mousetroke_core::vars::url_encode).collect::<Vec<_>>().join("/"));
    let shown = Command::new("busctl")
        .args(["--user", "call", "org.freedesktop.FileManager1", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1", "ShowItems", "ass", "1", &uri, ""])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !shown {
        if let Some(folder) = path.parent() {
            let _ = open_folder(folder);
        }
    }
}

pub fn program_dialog(d: rfd::FileDialog) -> rfd::FileDialog {
    d.set_directory("/usr/share/applications")
}
pub fn picked_file(path: String, kind: &str) -> Option<String> {
    if kind == "exe" { picker::resolve_app(&path).ok() } else { Some(path) }
}

/// 先最小化设置窗口，免得挡住要选的程序；选完由 KWin 切回来。
pub fn pick_window(window: tauri::WebviewWindow) -> MsgResult<Option<picker::PickedApp>> {
    let _ = window.minimize();
    std::thread::sleep(std::time::Duration::from_millis(300));
    let picked = picker::pick_window();
    bring_to_front();
    picked
}

pub fn os_version() -> String {
    let release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let name = release.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).unwrap_or("Linux").trim_matches('"').to_owned();
    let plasma = launch::output("plasmashell", &["--version"]).unwrap_or_default();
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
    [name, plasma, session].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", ")
}

pub fn copy_text(text: &str) {
    if let Err(e) = clipboard::set_text(text) {
        eprintln!("mousetroke-settings: clipboard: {e}");
    }
}

/// 读键盘需要额外权限，不由主程序代录；界面用窗口收到的按键。
pub mod keycapture {
    use std::time::Duration;

    #[derive(serde::Serialize)]
    pub struct CapturedKey {}

    pub fn start() -> bool {
        false
    }
    pub fn stop() {}
    pub fn next(_wait: Duration) -> Result<Option<CapturedKey>, String> {
        Err("not available".into())
    }
}

/// 首版不检查更新，界面不显示入口。
pub mod update {
    pub use mousetroke_core::update::{Check, Error, RELEASES_URL};

    pub fn check() -> Result<Check, Error> {
        Err(Error::Network)
    }
}

/// 首版不支持 WebDAV 同步，界面不显示入口。
pub mod webdav {
    use mousetroke_core::webdav::{Error, Method, Response};

    pub fn request(_: Method, _: &str, _: &str, _: &[u8], _: usize) -> Result<Response, Error> {
        Err(Error::Disabled)
    }
}

/// 大模型识别文字只在 Windows 上有，界面不显示这一项。
pub mod llm {
    use mousetroke_core::llm::{vendors::Model, Error, Store};
    pub fn load() -> Store { Store::default() }
    pub fn save(_: &Store) -> Result<(), String> { Err("This feature is Windows-only".into()) }
    pub fn test(_: &Store) -> Result<bool, Error> { Err(Error::NotSet) }
    pub fn models(_: &Store) -> Result<Vec<Model>, Error> { Err(Error::NotSet) }
}
