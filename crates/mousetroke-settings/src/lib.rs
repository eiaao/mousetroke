//! Mousetroke 设置程序。
//!
//! 独立进程、按需打开、关掉即退（常驻引擎不含 WebView，保持低占用）。
//! 只读写原生 `config.json`（原子写入），引擎轮询 mtime 热加载——两个进程之间
//! Windows 更新通过托盘消息交接，macOS 通过 PID 退出请求交接；关于页请求由平台层传递。
//! 配置语义复用 mousetroke-core。
//!
//! 以库的形式编进 `mousetroke`（`mousetroke settings [配置路径]` 启动本界面进程）：
//! 只发布一个主程序，但界面仍是独立进程——常驻的引擎进程里没有 WebView。

mod diagnostics;
mod site_icons;
mod watchdog;
mod platform;
#[cfg(target_os = "macos")]
mod mac_permissions;
use platform::{engine_exe, engine_status, icons, picker};

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use mousetroke_core::i18n::{keys, t};
use mousetroke_core::library::{self, AdoptSource, ImportPlan};
use mousetroke_core::schema::{Action, Config, Step, WebDav};
use mousetroke_core::llm::{vendors, Choice, Error as LlmError, Store as LlmStore};
use mousetroke_core::presets::actions::{self as action_presets, Params};
use mousetroke_core::shape;
use mousetroke_core::caps;
use mousetroke_core::update::{self, UpdateState};
use serde::Serialize;
use tauri::{Emitter, Manager, State, WebviewWindow};

/// 启动参数或其他实例请求打开关于页；界面初始化时取一次，之后改用 show-about 事件。
static ABOUT: AtomicBool = AtomicBool::new(false);
/// 应用内更新重启后打开（`--updated`）：界面初始化时取一次，提示已更新。
static UPDATED: AtomicBool = AtomicBool::new(false);
#[cfg(target_os = "macos")]
static SETUP: AtomicBool = AtomicBool::new(false);
#[cfg(target_os = "macos")]
static PERMISSIONS: AtomicBool = AtomicBool::new(false);

/// 打开关于页并把窗口带到前台（第二次启动、Mac 应用菜单共用）。
pub(crate) fn show_window(app: &tauri::AppHandle, about: bool) {
    if about {
        ABOUT.store(true, Ordering::Release);
        let _ = app.emit("show-about", ());
    } else {
        #[cfg(target_os = "macos")]
        let _ = app.emit("show-settings", ());
    }
    focus_window(app);
}

fn focus_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        platform::bring_to_front();
    }
}

/// 后端返回给界面的错误：词条键 + 参数，由前端 `t(key, params)` 翻译。
/// 切换语言不需要后端参与（docs/I18N-DESIGN.md §3.4）。
#[derive(Serialize, Clone, Debug)]
pub struct Msg {
    pub key: &'static str,
    pub params: BTreeMap<&'static str, String>,
}

impl Msg {
    fn new(key: &'static str, params: &[(&'static str, String)]) -> Self {
        Self { key, params: params.iter().cloned().collect() }
    }
}

type MsgResult<T> = Result<T, Msg>;

/// 当前编辑的配置文件路径（命令行第一个参数，否则默认路径）。
struct AppPaths {
    config: PathBuf,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InitState {
    about: bool,
    /// 刚通过应用内更新重启时为当前版本号。
    updated: Option<&'static str>,
    #[cfg(target_os = "macos")]
    setup: bool,
    #[cfg(target_os = "macos")]
    open_permissions: bool,
    #[cfg(target_os = "macos")]
    permissions: mac_permissions::PermissionStatus,
    #[cfg(target_os = "macos")]
    permission_page: &'static str,
    #[cfg(target_os = "macos")]
    app_name: String,
    platform: &'static str,
    config_path: String,
    /// 文件不存在时为默认配置，`config_exists = false`。
    config: Config,
    config_exists: bool,
    /// 配置文件存在但解析失败时的错误（界面提示并允许重新导入/重置）。
    load_error: Option<String>,
    /// 加载时因与手势库不一致（手改配置等）而改为本程序专用的绑定数，界面提示一次。
    detached_gesture_refs: usize,
    engine: EngineStatus,
    /// 系统首选界面语言列表（前端在 language = auto 时用，不依赖 WebView 或浏览器语言）。
    system_langs: Vec<String>,
    /// 后端按配置 + 系统语言解析出的语言标签。
    resolved_lang: String,
    action_catalog: ActionCatalog,
}

/// 未知动作的原始 JSON 仍在 config 内；此处给选择器与只读展示提供判定和词条。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ActionCatalog {
    presets: Vec<action_presets::Preset>,
    defaults: BTreeMap<&'static str, Params>,
    /// "常用"分类：内置默认配置用到的预置动作，加上输入文字、搜索选中文字、打开网站。
    common_preset_ids: Vec<&'static str>,
    known_action_types: &'static [&'static str],
    unknown_action_key: &'static str,
}

/// 常用动作 ID：默认配置（当前平台）里出现的预置动作 ∪ 三个高频带参数动作，
/// 按注册表顺序排列；配置里的未知 ID 不会出现（前端遇到时按未知动作处理）。
fn common_preset_ids() -> Vec<&'static str> {
    let mut used = std::collections::BTreeSet::new();
    for binding in Config::builtin().all_bindings() {
        binding.action.visit(&mut |a| {
            if let Action::Preset { id, .. } = a {
                used.insert(id.clone());
            }
        });
    }
    for extra in ["text.type", "text.search", "open.website"] {
        used.insert(extra.into());
    }
    action_presets::REGISTRY.iter().map(|p| p.id).filter(|id| used.contains(*id)).collect()
}

#[cfg(target_os = "macos")]
use mousetroke_mac::recognizes_text;
#[cfg(not(target_os = "macos"))]
const fn recognizes_text() -> bool { true }

/// 选择器列出的动作。Mac 的系统太旧时，截图动作照样列出，写明原因。
fn presets(recognizes_text: bool) -> Vec<action_presets::Preset> {
    let mut presets = action_presets::REGISTRY.to_vec();
    for preset in &mut presets {
        if let Some(reason_key) = action_presets::unavailable_on_this_mac(preset.id, recognizes_text) {
            preset.macos = action_presets::Implementation::Unsupported { reason_key };
        }
    }
    presets
}

#[tauri::command]
fn action_catalog() -> ActionCatalog {
    ActionCatalog {
        presets: presets(recognizes_text()),
        defaults: action_presets::REGISTRY.iter().map(|p| (p.id, p.default_params(mousetroke_core::i18n::lang()))).collect(),
        common_preset_ids: common_preset_ids(),
        known_action_types: Action::KNOWN_TYPES,
        unknown_action_key: "preset.status.unknown",
    }
}

/// 搜索框按拼音匹配用的汉字读音表；界面启动后取一次。
#[tauri::command]
fn pinyin_table() -> std::collections::HashMap<String, Vec<&'static str>> {
    mousetroke_core::cheatsheet::pinyin_table().into_iter().map(|(c, readings)| (c.to_string(), readings)).collect()
}

#[tauri::command]
fn expand_preset(id: String, params: Params, ui_lang: String) -> MsgResult<Action> {
    let lang = mousetroke_core::i18n::Lang::from_tag(&ui_lang).unwrap_or_else(mousetroke_core::i18n::lang);
    action_presets::expand(&id, caps::Platform::CURRENT, &params, lang).map_err(|e| Msg::new(e.reason_key(), &[]))
}

#[tauri::command]
fn validate_preset(id: String, params: Params, ui_lang: String) -> MsgResult<()> {
    let lang = mousetroke_core::i18n::Lang::from_tag(&ui_lang).unwrap_or_else(mousetroke_core::i18n::lang);
    action_presets::resolve(&id, caps::Platform::CURRENT, &params, lang).map(|_| ()).map_err(|error| {
        let params = match &error {
            action_presets::PresetError::InvalidParam { name, .. } => vec![("param", (*name).into())],
            _ => vec![],
        };
        Msg::new(error.reason_key(), &params)
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EngineStatus {
    running: bool,
    autostart: bool,
    /// 是否找到可启动的引擎程序（合并版即当前可执行文件）。
    exe_found: bool,
}

#[derive(Serialize)]
struct RunningApp {
    exe: String,
    title: String,
}

fn read_text(path: &Path) -> Result<String, Msg> {
    std::fs::read_to_string(path).map_err(|e| Msg::new(keys::ERROR_READ_FILE, &[("path", path.display().to_string()), ("err", e.to_string())]))
}

// ---------------------------------------------------------------- 命令

#[tauri::command]
fn init_state(paths: State<AppPaths>) -> InitState {
    use mousetroke_core::i18n;
    let path = &paths.config;
    let (mut config, exists, load_error) = config_snapshot(path);
    remember_stamp(path);
    remember_placement(&config);
    fill_app_names(&mut config);
    let system_langs = platform::system_langs();
    let resolved = i18n::resolve(&config.settings.language, &system_langs);
    // 后端自己需要的少量文字（窗口标题、点选提示条）也用这个语言
    i18n::set_lang(resolved);
    InitState {
        about: take_about_request(),
        updated: UPDATED.swap(false, Ordering::AcqRel).then_some(env!("CARGO_PKG_VERSION")),
        #[cfg(target_os = "macos")]
        setup: take_setup_request(),
        #[cfg(target_os = "macos")]
        open_permissions: take_permissions_request(),
        #[cfg(target_os = "macos")]
        permissions: mac_permissions::get_permissions(),
        #[cfg(target_os = "macos")]
        permission_page: mac_permissions::permission_page(),
        #[cfg(target_os = "macos")]
        app_name: mac_permissions::app_name(),
        platform: if cfg!(target_os = "macos") { "macos" } else if cfg!(target_os = "linux") { "linux" } else { "windows" },
        config_path: path.to_string_lossy().into_owned(),
        detached_gesture_refs: config.detached_gesture_refs,
        config,
        config_exists: exists,
        load_error,
        engine: engine_status(),
        system_langs,
        resolved_lang: resolved.tag().into(),
        action_catalog: action_catalog(),
    }
}

/// 名称还是程序标识（mac 的 bundle id）或为空的程序作用域，换成系统显示名；用户改过的名字不动。
/// 只改内存里的配置，下次保存时写盘。
fn fill_app_names(config: &mut Config) {
    for scope in &mut config.scopes {
        let Some(app) = &scope.app else { continue };
        if scope.name_key.is_some() || !(scope.name.trim().is_empty() || scope.name == app.exe) {
            continue;
        }
        if let Some(name) = platform::app_display_name(&app.exe) {
            scope.name = name;
        }
    }
}

/// 一批程序的显示名（新添加的程序用来命名作用域；取不到为 null）。
#[cfg_attr(any(windows, target_os = "linux"), tauri::command(async))]
#[cfg_attr(target_os = "macos", tauri::command)]
fn app_names(exes: Vec<String>) -> std::collections::HashMap<String, Option<String>> {
    exes.into_iter().map(|e| {
        let name = platform::app_display_name(&e);
        (e, name)
    }).collect()
}

/// 不创建原生窗口的配置快照，也用于 CI 冒烟检查实际命令的读写路径。
/// 设置窗口最近一次读写配置文件时的指纹（修改时间、长度）。引擎也会改这个文件
/// （“在当前程序中禁用手势”，#162），窗口回到前台时据此发现并重新载入，免得下次保存把它覆盖。
static CONFIG_STAMP: std::sync::Mutex<Option<(std::time::SystemTime, u64)>> = std::sync::Mutex::new(None);

fn file_stamp(path: &Path) -> Option<(std::time::SystemTime, u64)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

fn remember_stamp(path: &Path) {
    if let Ok(mut stamp) = CONFIG_STAMP.lock() {
        *stamp = file_stamp(path);
    }
}

/// 悬浮按钮的位置（位置、显示器、偏移）。
type Placement = (String, String, [i32; 2]);

fn placement(config: &Config) -> Placement {
    let f = &config.settings.labs.floater;
    (f.position.clone(), f.display.clone(), f.offset)
}

/// 界面最近一次拿到的悬浮按钮位置（#215）。拖动按钮由引擎写盘，而按钮不抢焦点，
/// 设置窗口收不到“回到前台”去重新载入；保存时界面没改过位置，就沿用磁盘上的。
static UI_PLACEMENT: std::sync::Mutex<Option<Placement>> = std::sync::Mutex::new(None);

fn remember_placement(config: &Config) {
    if let Ok(mut p) = UI_PLACEMENT.lock() {
        *p = Some(placement(config));
    }
}

/// 界面里的位置还是上次拿到的那个（没在界面里恢复默认）→ 换成磁盘上的（可能刚被拖动过）。
fn keep_dragged_placement(config: &mut Config, seen: Option<&Placement>, disk: Option<Placement>) {
    let Some(disk) = disk else { return };
    if seen == Some(&placement(config)) {
        let f = &mut config.settings.labs.floater;
        (f.position, f.display, f.offset) = disk;
    }
}

/// 配置文件在设置窗口之外被改过 → 返回新内容；没变、读不到或文件损坏都返回 None（界面保持原样）。
#[tauri::command]
fn reload_if_changed(paths: State<AppPaths>) -> Option<Config> {
    let path = &paths.config;
    let now = file_stamp(path)?;
    let mut last = CONFIG_STAMP.lock().ok()?;
    if *last == Some(now) {
        return None;
    }
    let mut config = Config::load(path).ok()?;
    *last = Some(now);
    remember_placement(&config);
    fill_app_names(&mut config);
    Some(config)
}

fn config_snapshot(path: &Path) -> (Config, bool, Option<String>) {
    let exists = path.exists();
    let (config, load_error) = if exists {
        match Config::load(path) {
            Ok(c) => (c, None),
            Err(e) => {
                eprintln!("{e}");
                (Config::builtin(), Some(e))
            }
        }
    } else {
        // 首次运行（引擎还没生成配置文件）：展示这台电脑的默认配置，保存时写盘
        (Config::builtin_installed(app_installed), None)
    };
    (config, exists, load_error)
}

/// 界面切换语言后调用：后端 set_lang 并更新窗口标题。
#[tauri::command]
fn set_ui_lang(tag: String, window: WebviewWindow) {
    use mousetroke_core::i18n;
    if let Some(l) = i18n::Lang::from_tag(&tag) {
        i18n::set_lang(l);
    }
    let _ = window.set_title(i18n::t(i18n::keys::UI_WINDOW_TITLE));
    platform::refresh_texts(&window);
}

/// 录制画布在页面中的位置（CSS 像素，相对窗口内容区）。
#[derive(Clone, Copy, PartialEq, serde::Deserialize)]
struct CssRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

#[cfg(not(target_os = "linux"))]
type ScreenRect = (i32, i32, i32, i32);
/// 最近一次的画布页面位置，窗口移动或缩放变化时据此重算屏幕位置。
#[cfg(not(target_os = "linux"))]
static CANVAS: std::sync::Mutex<Option<CssRect>> = std::sync::Mutex::new(None);

/// 换算画布的屏幕位置并发给引擎；`css` 为 None 时沿用上次的页面位置（窗口移动、缩放变化）。
/// 不去重：前端定时重报，丢失的消息和重启后的引擎都能自然补上。
#[cfg(not(target_os = "linux"))]
fn sync_canvas(window: &WebviewWindow, css: Option<Option<CssRect>>) {
    let mut state = CANVAS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(css) = css {
        *state = css;
    }
    let rect: Option<ScreenRect> = state.and_then(|c| {
        let (pos, scale) = (window.inner_position().ok()?, window.scale_factor().ok()?);
        // 先换算成逻辑坐标，再按引擎事件的单位输出：Windows 为物理像素，macOS 为点
        let unit = if platform::ENGINE_USES_PHYSICAL_PIXELS { scale } else { 1.0 };
        let (ox, oy) = (pos.x as f64 / scale, pos.y as f64 / scale);
        let at = |o: f64, v: f64| ((o + v) * unit).round() as i32;
        Some((at(ox, c.x), at(oy, c.y), at(ox, c.x + c.w), at(oy, c.y + c.h)))
    });
    if let Some(engine) = platform::engine_id() {
        platform::send_canvas(engine, rect);
    }
}

/// 录制画布挂载、移动或卸载时由前端调用：画布区域内的按键不触发手势。
#[tauri::command]
#[cfg(not(target_os = "linux"))]
fn set_recorder_area(rect: Option<CssRect>, window: WebviewWindow) {
    sync_canvas(&window, Some(rect));
}

/// Wayland 窗口不知道自己的屏幕位置：连同页面大小一起上报，由主程序推算。
#[cfg(target_os = "linux")]
#[tauri::command]
fn set_recorder_area(rect: Option<CssRect>, page: (f64, f64)) {
    platform::send_canvas(rect.map(|r| [r.x, r.y, r.w, r.h, page.0, page.1]));
}

/// 「试一下」：在鼠标所在的显示器上播放趣味特效（设置进程自己播，不经过引擎）。
#[tauri::command]
fn preview_effect(id: String) {
    if let Some(effect) = mousetroke_core::presets::native::FunEffect::from_preset_id(&id) {
        platform::play_effect(effect);
    }
}

/// 使用统计（引擎写，这里只读；没有文件时为空）。
#[tauri::command]
fn usage_stats(paths: State<AppPaths>) -> mousetroke_core::stats::Stats {
    mousetroke_core::stats::Stats::load(&mousetroke_core::stats::path_for(&paths.config))
}

#[tauri::command]
fn save_config(paths: State<AppPaths>, config: Config) -> MsgResult<()> {
    save_config_at(&paths.config, &config)
}

fn save_config_at(path: &Path, config: &Config) -> MsgResult<()> {
    validate_config(config)?;
    let mut config = config.clone();
    {
        let mut seen = UI_PLACEMENT.lock().unwrap_or_else(|e| e.into_inner());
        let disk = Config::load(path).ok().map(|c| placement(&c));
        let ui = placement(&config);
        keep_dragged_placement(&mut config, seen.as_ref(), disk);
        *seen = Some(ui);
    }
    config.save_live(path).map_err(|e| Msg::new(keys::ERROR_SAVE, &[("path", path.display().to_string()), ("err", e)]))?;
    remember_stamp(path);
    Ok(())
}

#[tauri::command]
fn get_engine_status() -> EngineStatus {
    engine_status()
}

/// 开始/结束录制快捷键（#202）。请引擎代录（Windows 用键盘钩子，Mac 用事件 tap），录得到系统和其他程序占用的组合键；
/// 返回 false 表示引擎没运行、是旧版或平台不支持，前端沿用浏览器按键。
/// 放到工作线程：Mac 上要等引擎从主线程交付的确认。
#[tauri::command]
async fn keys_capture(on: bool) -> bool {
    tauri::async_runtime::spawn_blocking(move || {
        if on {
            platform::keycapture::start()
        } else {
            platform::keycapture::stop();
            false
        }
    })
    .await
    .unwrap_or(false)
}

/// 取录到的下一个按键，最多等 500ms；前端在录制期间循环调用。和引擎断开时返回错误，前端改用浏览器按键。
#[tauri::command]
async fn keys_capture_next() -> Result<Option<platform::keycapture::CapturedKey>, String> {
    tauri::async_runtime::spawn_blocking(|| platform::keycapture::next(std::time::Duration::from_millis(500)))
        .await
        .map_err(|error| error.to_string())?
}

/// 校验按键序列语法；返回错误词条（含位置），合法返回 None。
/// `reason` 参数本身也是一个词条键，由前端翻译。
#[tauri::command]
fn validate_keys(keys: String) -> Option<Msg> {
    let parsed = mousetroke_core::keyseq::parse(&keys, false);
    if parsed.as_ref().is_ok_and(|seq| !caps::keys_supported(seq, caps::Platform::CURRENT)) {
        return Some(Msg::new(if cfg!(target_os = "linux") { keys::LINUX_SETTINGS_KEYS_UNSUPPORTED } else { keys::MAC_SETTINGS_KEYS_UNSUPPORTED }, &[]));
    }
    parsed.err().map(|e| {
        let mut params: Vec<(&'static str, String)> = vec![("pos", (e.pos + 1).to_string()), ("reason", e.key.to_string())];
        params.extend(e.params);
        Msg::new(mousetroke_core::i18n::keys::KEYSEQ_ERROR_NEAR, &params)
    })
}

/// 录制器：画布上的原始点 → trace 点编码。`grid` 为画布上的一格像素数。
#[tauri::command]
fn record_trace(points: Vec<(f64, f64)>, grid: f64) -> Vec<i32> {
    mousetroke_core::recognizer::record_points(&points, grid)
}

/// 自动建议录制类型；实际的样本或轨迹编码仍由对应命令生成。
#[tauri::command]
fn classify_stroke(points: Vec<(f64, f64)>) -> &'static str {
    match shape::classify_stroke(&points) {
        shape::StrokeKind::Polyline => "trace",
        shape::StrokeKind::Shape => "shape",
    }
}

/// 形状录制与比较始终复用核心算法，前端只负责采点与展示。
#[tauri::command]
fn shape_sample(points: Vec<(f64, f64)>) -> MsgResult<Vec<i32>> {
    shape::normalize(&points).map(|p| shape::encode(&p)).ok_or_else(|| Msg::new(keys::UI_SHAPE_TOO_SHORT, &[]))
}

#[tauri::command]
fn shape_compare(a: Vec<i32>, b: Vec<i32>) -> f64 {
    match (shape::decode(&a), shape::decode(&b)) {
        (Some(a), Some(b)) => shape::similarity(&a, &b),
        _ => 0.0,
    }
}

#[derive(Serialize)]
struct ShapeLimits {
    accept: f64,
    margin: f64,
}

/// 样本作为绘制输入时的核心阈值；混合曲线/折线的提示须逐样本查询。
#[tauri::command]
fn shape_limits(sample: Vec<i32>) -> ShapeLimits {
    let accept = shape::decode(&sample).map_or(shape::ACCEPT, |path| shape::acceptance_threshold(&path));
    ShapeLimits { accept, margin: shape::MARGIN }
}

/// 写盘前校验：空笔画是尚未录完的编辑状态，不能覆盖磁盘上的有效配置；
/// 手势库必须完整且与引用它的绑定一致（界面维护，这里兜底）。
fn validate_config(config: &Config) -> MsgResult<()> {
    validate_strokes(config)?;
    library::validate(config).map_err(|_| Msg::new(keys::UI_GESTURES_SAVE_INVALID, &[]))
}

/// 远端内容是否像一份配置：`version`（正整数）与 `scopes`（数组）、`settings`（对象）必须有且类型正确，
/// `gestures` 可以为空且空库不写出，故只要求存在时是数组。只看顶层，用于挡掉 `{"error":…}`、
/// `{"version":3}` 这类会被补成空配置的无关 JSON。
fn is_config_document(raw: &serde_json::Value) -> bool {
    let Some(map) = raw.as_object() else { return false };
    let version = map.get("version").and_then(serde_json::Value::as_u64).is_some_and(|v| (1..=1000).contains(&v));
    let scopes = map.get("scopes").is_some_and(serde_json::Value::is_array);
    let settings = map.get("settings").is_some_and(serde_json::Value::is_object);
    let gestures = map.get("gestures").is_none_or(serde_json::Value::is_array);
    version && scopes && settings && gestures
}

fn validate_strokes(config: &Config) -> MsgResult<()> {
    for binding in config.scopes.iter().flat_map(|s| &s.bindings) {
        for step in &binding.pattern {
            if matches!(step, Step::Trace { points } if points.len() < 4) {
                return Err(Msg::new(keys::UI_RECORDER_TOO_SHORT, &[]));
            }
            if let Step::Shape { templates } = step {
                let valid = templates.iter().any(|s| shape::decode(s).is_some_and(|p| shape::similarity(&p, &p) > 0.0));
                if !valid {
                    return Err(Msg::new(keys::UI_SHAPE_NEEDS_SAMPLE, &[]));
                }
            }
        }
    }
    Ok(())
}

/// 整理并导入手势：分析相同 / 方向相同的折线 / 相似形状，不修改配置；由界面展示并按用户选择应用。
#[tauri::command]
fn analyze_gesture_import(config: Config, source: AdoptSource) -> ImportPlan {
    library::analyze(&config, source)
}

#[tauri::command]
fn import_legacy(gestures: String, prefs: Option<String>) -> MsgResult<Config> {
    let g = read_text(Path::new(&gestures))?;
    // prefs.json 可选：不存在时只导入手势
    let p = match prefs.filter(|p| !p.is_empty() && Path::new(p).exists()) {
        Some(p) => Some(read_text(Path::new(&p))?),
        None => None,
    };
    mousetroke_core::legacy::import(&g, p.as_deref())
        .map_err(|e| Msg::new(keys::ERROR_PARSE, &[("err", e)]))
}

/// StrokesPlus.net 配置 → 导入计划（只读，不改配置；#72）。
#[tauri::command]
fn sp_analyze(path: String) -> MsgResult<mousetroke_core::strokesplus::Plan> {
    let text = read_text(Path::new(&path))?;
    mousetroke_core::strokesplus::analyze(&text).map_err(|e| {
        if e.starts_with("not a StrokesPlus") {
            Msg::new(keys::SP_ERROR_NOT_SP, &[])
        } else {
            Msg::new(keys::ERROR_PARSE, &[("err", e)])
        }
    })
}

/// 按勾选把导入计划写进配置，返回新配置（由界面保存，可撤销）。
#[tauri::command]
fn sp_apply(config: Config, plan: mousetroke_core::strokesplus::Plan, selected: Vec<String>, mode: mousetroke_core::strokesplus::Mode) -> Config {
    let suffix = mousetroke_core::i18n::t(keys::SP_REVIEW_SUFFIX);
    mousetroke_core::strokesplus::apply(&config, &plan, &selected, mode, suffix)
}

/// 要导入的 Mousetroke 配置文件和导入计划（只读，不改配置）。
#[derive(serde::Serialize)]
struct ConfigImportPreview {
    incoming: Config,
    plan: mousetroke_core::config_import::Plan,
}

#[tauri::command]
fn config_import_analyze(path: String, config: Config) -> MsgResult<ConfigImportPreview> {
    let incoming = load_config_file(path)?;
    let plan = mousetroke_core::config_import::analyze(&config, &incoming);
    Ok(ConfigImportPreview { incoming, plan })
}

/// 按勾选把导入的配置合并进现有配置，返回新配置（由界面保存，可撤销）。
#[tauri::command]
fn config_import_apply(config: Config, incoming: Config, selected: Vec<String>, include_settings: bool) -> Config {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    mousetroke_core::config_import::apply(&config, &incoming, &selected, include_settings, t(keys::IMPORT_REVIEW_SUFFIX), now)
}

#[tauri::command]
fn load_config_file(path: String) -> MsgResult<Config> {
    Config::load(Path::new(&path))
        .map_err(|e| Msg::new(keys::ERROR_PARSE, &[("err", e)]))
}

#[tauri::command]
fn export_config(path: String, config: Config) -> MsgResult<()> {
    validate_config(&config)?;
    // 导出文件常被发给别人或贴进 issue：与上传一样把 WebDAV 账号与应用密码清掉，凭据不离开这台电脑。
    let mut config = config;
    config.settings.webdav = WebDav::default();
    config.save(Path::new(&path)).map_err(|e| Msg::new(keys::ERROR_SAVE, &[("path", path), ("err", e)]))
}

#[tauri::command]
fn recover_config(paths: State<AppPaths>, config: Option<Config>) -> MsgResult<Config> {
    let recovered = if let Some(config) = config {
        validate_config(&config)?;
        Config::recover_to(&paths.config, config, std::time::SystemTime::now())
    } else {
        Config::recover_defaults(&paths.config, app_installed, std::time::SystemTime::now())
    };
    recovered
        .map_err(|e| Msg::new(keys::ERROR_SAVE, &[("path", paths.config.display().to_string()), ("err", e)]))
}

#[tauri::command]
async fn pick_folder(window: WebviewWindow, title: String) -> Option<String> {
    rfd::FileDialog::new().set_title(&title).set_parent(&window).pick_folder().map(|p| p.to_string_lossy().into_owned())
}

/// 文件选择。`kind`：json | exe | any；`save` 为 true 时是保存对话框。
#[tauri::command]
async fn pick_file(window: WebviewWindow, kind: String, save: bool, title: String) -> Option<String> {
    let mut d = rfd::FileDialog::new().set_title(&title).set_parent(&window);
    d = match kind.as_str() {
        "json" => d.add_filter(t(keys::UI_PICKER_FILTER_JSON), &["json"]),
        "exe" => platform::program_dialog(d),
        _ => d,
    };
    let picked = if save { d.set_file_name("mousetroke-config.json").save_file() } else { d.pick_file() };
    picked.and_then(|p| platform::picked_file(p.to_string_lossy().into_owned(), &kind))
}

/// 悬浮按钮预览（#215）：用和引擎相同的绘制代码画出按钮，返回 PNG data URL。`image` 为空或解不出时是默认图标。
#[tauri::command]
fn floater_preview(image: String, side: u32) -> String {
    use mousetroke_labs::floater::{data_url, decode, render_pixmap};
    render_pixmap(side.clamp(16, 256), decode(&image).as_ref(), false).and_then(|pm| data_url(&pm)).unwrap_or_default()
}

#[tauri::command]
fn running_apps() -> Vec<RunningApp> {
    let mut apps = platform::running_apps();
    apps.sort_by_key(|a| mousetroke_core::matcher::file_name(&a.exe).to_lowercase());
    apps
}

/// 已安装的程序（Windows：开始菜单快捷方式）。读快捷方式较慢，在线程池里跑。
#[cfg_attr(any(windows, target_os = "linux"), tauri::command(async))]
#[cfg_attr(target_os = "macos", tauri::command)]
fn installed_apps() -> Vec<RunningApp> {
    platform::installed_apps()
}

/// 一批程序的图标（data URL；取不到为 null）。在线程池里跑，不卡界面。
#[cfg_attr(any(windows, target_os = "linux"), tauri::command(async))]
#[cfg_attr(target_os = "macos", tauri::command)]
fn app_icons(exes: Vec<String>) -> std::collections::HashMap<String, Option<String>> {
    exes.into_iter().map(|e| {
        let icon = icons::icon_data_url(&e);
        (e, icon)
    }).collect()
}

/// 字段保持 snake_case（与 types.ts 的 PresetApp、作用域的 name_key 一致）。
#[derive(Serialize)]
struct PresetApp {
    exe: String,
    /// 后端当前语言的显示名（回落用；界面按 name_key 自己翻译）。
    name: String,
    /// 显示名词条键（preset.app.*）：添加程序时写入作用域的 name_key。
    name_key: String,
    /// 后端当前语言的类别名（回落用）。
    category: String,
    /// 类别词条键（preset.category.*）。
    category_key: String,
    /// 在这台电脑上找到的完整路径（没找到为 null）。
    path: Option<String>,
}

/// 内置的"建议禁用手势"程序，并标出本机已安装的。
#[cfg_attr(any(windows, target_os = "linux"), tauri::command(async))]
#[cfg_attr(target_os = "macos", tauri::command)]
fn preset_apps() -> Vec<PresetApp> {
    use mousetroke_core::i18n::t;
    mousetroke_core::presets::disable_suggestions()
        .iter()
        .map(|(exe, name_key, category)| PresetApp {
            exe: exe.to_string(),
            name: t(name_key).to_string(),
            name_key: name_key.to_string(),
            category: t(category.key()).to_string(),
            category_key: category.key().to_string(),
            path: icons::resolve_exe(exe).map(|p| p.to_string_lossy().into_owned()),
        })
        .collect()
}

/// 分组模板（#148）。字段 snake_case，与作用域一致。
#[derive(Serialize)]
struct GroupTemplateInfo {
    id: String,
    /// 后端当前语言的分组名（回落用；界面按 name_key 自己翻译）。
    name: String,
    name_key: String,
    icon: String,
    members: Vec<GroupTemplateMember>,
}

#[derive(Serialize)]
struct GroupTemplateMember {
    exe: String,
    /// 在这台电脑上找到（新建分组时默认勾选）。
    installed: bool,
}

/// 新建分组时推荐的模板，成员带本机安装检测。
#[cfg_attr(any(windows, target_os = "linux"), tauri::command(async))]
#[cfg_attr(target_os = "macos", tauri::command)]
fn group_templates() -> Vec<GroupTemplateInfo> {
    mousetroke_core::presets::group_templates_for(caps::Platform::CURRENT)
        .iter()
        .map(|g| GroupTemplateInfo {
            id: g.id.into(),
            name: mousetroke_core::i18n::t(g.name_key).into(),
            name_key: g.name_key.into(),
            icon: g.icon.into(),
            members: g.members.iter().map(|exe| GroupTemplateMember { exe: (*exe).into(), installed: app_installed(exe) }).collect(),
        })
        .collect()
}

/// 弹出菜单的样式（#328）：设置界面的选项和预览都由这份数据生成。
#[tauri::command]
fn menu_styles() -> &'static [mousetroke_core::menu_style::Style] {
    mousetroke_core::menu_style::STYLES
}

/// 程序（Windows exe 名或路径、Mac bundle id）在这台电脑上是否找得到。
/// 新建分组的推荐、首次引导和首次生成的默认配置都按它判断，结果一致。
pub fn app_installed(identity: &str) -> bool {
    icons::resolve_exe(identity).is_some()
}

/// 一批程序是否在这台电脑上找得到（分组成员灰显“未检测到”用）。
#[cfg_attr(any(windows, target_os = "linux"), tauri::command(async))]
#[cfg_attr(target_os = "macos", tauri::command)]
fn apps_installed(exes: Vec<String>) -> std::collections::HashMap<String, bool> {
    exes.into_iter().map(|e| {
        let found = app_installed(&e);
        (e, found)
    }).collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    version: String,
    exe_path: String,
    config_path: String,
    log_path: String,
    portable: bool,
    /// 运行数据（日志、统计、WebView 缓存）所在文件夹：便携版 `local=` 指定的本机文件夹，否则为配置文件夹。
    runtime_dir: String,
    /// 是否由 `local=` 指定（不随便携版文件夹同步）。
    runtime_local: bool,
}

/// 运行数据所在文件夹：便携版 `local=` 指定的本机文件夹，否则与配置文件同一文件夹（见 `schema::local_file`）。
fn runtime_dir(paths: &AppPaths) -> PathBuf {
    match mousetroke_core::schema::portable_local_dir() {
        Some(dir) => dir.to_path_buf(),
        None => paths.config.parent().map(Path::to_path_buf).unwrap_or_default(),
    }
}

/// 关于页：版本与文件位置。
#[tauri::command]
fn app_info(paths: State<AppPaths>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        exe_path: engine_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
        config_path: paths.config.to_string_lossy().into_owned(),
        log_path: platform::log_path().to_string_lossy().into_owned(),
        portable: mousetroke_core::schema::portable_data_dir().is_some(),
        runtime_dir: runtime_dir(&paths).to_string_lossy().into_owned(),
        runtime_local: mousetroke_core::schema::portable_local_dir().is_some(),
    }
}

const WEBSITE_ORIGIN: &str = "https://mousetroke.com";
const HOMEPAGE_PATHS: [(&str, &str); 11] = [
    ("zh-CN", "/"),
    ("en-US", "/en/"),
    ("es-ES", "/es/"),
    ("fr-FR", "/fr/"),
    ("de-DE", "/de/"),
    ("ja-JP", "/ja/"),
    ("pt-BR", "/pt/"),
    ("ru-RU", "/ru/"),
    ("it-IT", "/it/"),
    ("ko-KR", "/ko/"),
    ("zh-TW", "/zh-tw/"),
];
const GITHUB_URL: &str = "https://github.com/eiaao/mousetroke";
const ISSUES_URL: &str = "https://github.com/eiaao/mousetroke/issues";
const AUTHOR_X_URL: &str = "https://x.com/aming_ai";
/// 没有 GitHub 账号的用户用邮件反馈。
const FEEDBACK_EMAIL: &str = "mousetroke@maiplan.site";

/// 链接仅由后端白名单决定；没有对应首页的语言回退到英文。
fn project_url(what: &str, lang: &str) -> Option<String> {
    // 文档路径复用首页的语言短码：zh-CN 是 `/docs/…`，其余语言 `/en/docs/…`、`/es/docs/…` 等。
    let language_prefix = || {
        HOMEPAGE_PATHS.iter().find(|(tag, _)| *tag == lang).unwrap_or(&HOMEPAGE_PATHS[1]).1
    };
    let path = match what {
        "homepage" => language_prefix().to_string(),
        "github" => return Some(GITHUB_URL.into()),
        "issues" => return Some(ISSUES_URL.into()),
        "author_x" => return Some(AUTHOR_X_URL.into()),
        "releases" => return Some(platform::update::RELEASES_URL.into()),
        "lua_basics" => format!("{}docs/lua-basics/", language_prefix()),
        "lua_api" => format!("{}docs/lua-api/", language_prefix()),
        "lua_examples" => format!("{}docs/lua-examples/", language_prefix()),
        "variables" => format!("{}docs/actions/#variables", language_prefix()),
        "key_sequences" => format!("{}docs/key-sequences/", language_prefix()),
        _ => return None,
    };
    Some(format!("{WEBSITE_ORIGIN}{path}"))
}

/// 用默认程序打开日志、配置文件夹或白名单中的项目链接。
#[tauri::command]
fn open_path(what: String, paths: State<AppPaths>) -> MsgResult<()> {
    match what.as_str() {
        "log" => {
            let log = platform::log_path();
            if !log.exists() {
                return Err(Msg::new(keys::ERROR_NO_LOG_YET, &[]));
            }
            platform::open_file(&log)?;
        }
        "config_dir" => {
            let dir = paths.config.parent().map(Path::to_path_buf).unwrap_or_default();
            platform::open_folder(&dir)?;
        }
        "runtime_dir" => platform::open_folder(&runtime_dir(&paths))?,
        _ => {
            let Some(url) = project_url(&what, mousetroke_core::i18n::lang().tag()) else {
                return Err(Msg::new(keys::ERROR_UNKNOWN_LOCATION, &[("what", what)]));
            };
            platform::open_url(&url)?;
        }
    }
    Ok(())
}

/// 生成诊断信息：保存到日志所在文件夹并复制到剪贴板，再按 target 打开：
/// `file` 在文件管理器里选中文件；`github` 打开预填的新 issue；`email` 选中文件并打开邮件程序。返回文件名。
#[tauri::command]
fn export_diagnostics(target: String, window: WebviewWindow, paths: State<AppPaths>) -> MsgResult<String> {
    let status = engine_status();
    let monitors = window
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let (size, pos) = (m.size(), m.position());
            format!("{} {}x{} @ ({},{}) scale {}", m.name().map(String::as_str).unwrap_or("?"), size.width, size.height, pos.x, pos.y, m.scale_factor())
        })
        .collect();
    let portable = if mousetroke_core::schema::portable_data_dir().is_some() { " portable" } else { "" };
    let env = diagnostics::Env {
        version: format!("{}{portable}", env!("CARGO_PKG_VERSION")),
        os: platform::os_version(),
        arch: std::env::consts::ARCH.into(),
        engine_running: status.running,
        autostart: status.autostart,
        monitors,
    };
    let log = platform::log_path();
    let tail = diagnostics::log_tail(&diagnostics::read_lossy(&log), &diagnostics::read_lossy(&log.with_extension("log.old")));
    let config = Config::load(&paths.config);
    let (generated, stamp) = diagnostics::timestamp(std::time::SystemTime::now());
    let report = diagnostics::render(&env, config.as_ref().map_err(String::as_str), &tail, &generated);
    let home = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).ok();
    let user = std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }).ok();
    let report = diagnostics::redact(&report, home.as_deref(), user.as_deref());

    let dir = log.parent().map(Path::to_path_buf).unwrap_or_else(std::env::temp_dir);
    let file_name = format!("mousetroke-diagnostics-{stamp}.txt");
    let path = dir.join(&file_name);
    std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::write(&path, &report))
        .map_err(|e| Msg::new(keys::ERROR_DIAGNOSTICS_SAVE, &[("err", e.to_string())]))?;
    platform::copy_text(&report);
    let summary = diagnostics::redact(&env.summary(), home.as_deref(), user.as_deref());
    match target.as_str() {
        "file" => platform::reveal_config(&path),
        "github" => platform::open_url(&issue_url(&env.version, &env.os, &summary))?,
        "email" => {
            platform::reveal_config(&path);
            platform::open_url(&mail_url(&env.version, &file_name, &summary))?;
        }
        _ => return Err(Msg::new(keys::ERROR_UNKNOWN_LOCATION, &[("what", target)])),
    }
    Ok(file_name)
}

/// 预填的 bug 报告（字段 id 见 .github/ISSUE_TEMPLATE/bug_report.yml）；完整诊断信息由用户粘贴。
fn issue_url(version: &str, os: &str, summary: &str) -> String {
    use mousetroke_core::vars::url_encode;
    format!(
        "{ISSUES_URL}/new?template=bug_report.yml&version={}&os={}&log={}",
        url_encode(version),
        url_encode(os),
        url_encode(&format!("{summary}\n\n")),
    )
}

fn mail_url(version: &str, file_name: &str, summary: &str) -> String {
    use mousetroke_core::vars::url_encode;
    let subject = format!("Mousetroke {version} feedback");
    let body = format!("{}\n\n\n--\n{summary}\n", mousetroke_core::i18n::tf(keys::DIAGNOSTICS_MAIL_BODY, &[("file", file_name)]));
    format!("mailto:{FEEDBACK_EMAIL}?subject={}&body={}", url_encode(&subject), url_encode(&body.replace('\n', "\r\n")))
}

/// 拖入的文件 → 平台应用身份（Windows 路径 / macOS bundle id 或可执行文件路径）。
#[tauri::command]
fn resolve_app(path: String) -> MsgResult<String> {
    picker::resolve_app(&path)
}

/// 内置的“桌面”作用域（只有 Windows 有；Mac、Linux 返回 None，添加时是空的）。
/// 手势按画法对上当前配置的手势库，对不上的保持内联。
#[tauri::command]
fn desktop_scope(config: Config) -> Option<mousetroke_core::schema::Scope> {
    builtin_desktop_scope(&config)
}

fn builtin_desktop_scope(config: &Config) -> Option<mousetroke_core::schema::Scope> {
    use mousetroke_core::schema::{ScopeKind, SpecialArea};
    let mut scope = Config::builtin().scopes.into_iter().find(|s| s.kind == ScopeKind::Special && s.special == Some(SpecialArea::Desktop))?;
    for b in &mut scope.bindings {
        b.gesture = config.gestures.iter().find(|g| g.pattern == b.pattern).map(|g| g.id.clone());
        b.id.clear();
    }
    Some(scope)
}

/// 在屏幕上点选一个窗口，平台层负责让开并还原设置窗口。
#[tauri::command(async)]
fn pick_window(window: WebviewWindow) -> MsgResult<Option<picker::PickedApp>> {
    platform::pick_window(window)
}

#[tauri::command]
fn set_autostart(on: bool) -> MsgResult<EngineStatus> {
    let exe = engine_exe().ok_or_else(|| Msg::new(keys::ERROR_ENGINE_NOT_FOUND, &[]))?;
    platform::set_autostart(on, &exe)
        .map_err(|e| Msg::new(keys::ERROR_AUTOSTART, &[("err", e)]))?;
    Ok(engine_status())
}

#[tauri::command]
fn start_engine(paths: State<AppPaths>) -> MsgResult<EngineStatus> {
    let exe = engine_exe().ok_or_else(|| Msg::new(keys::ERROR_ENGINE_NOT_FOUND, &[]))?;
    platform::start_engine(&exe, &paths.config)
        .map_err(|e| Msg::new(keys::ERROR_START_ENGINE, &[("err", e.to_string())]))?;
    Ok(engine_status())
}

/// 在系统文件管理器中显示配置文件。
#[tauri::command]
fn reveal_config(paths: State<AppPaths>) {
    platform::reveal_config(&paths.config);
}

// ---------------------------------------------------------------- 大模型接口

/// 给界面看的大模型设置：不含密钥，只说明哪家存过、属于哪个域名。
#[derive(Serialize)]
struct LlmView {
    vendors: serde_json::Value,
    choice: Option<Choice>,
    saved: BTreeMap<String, String>,
}

fn llm_msg(error: LlmError) -> Msg {
    Msg::new(error.key(), &error.params())
}

fn llm_load() -> MsgResult<LlmStore> {
    #[cfg(target_os = "macos")]
    return platform::llm::load().map_err(|e| Msg::new(keys::ERROR_READ_FILE, &[("path", "Keychain".into()), ("err", e)]));
    #[cfg(target_os = "linux")]
    return platform::llm::load().map_err(|_| Msg::new(keys::LINUX_WALLET, &[]));
    #[cfg(windows)]
    Ok(platform::llm::load())
}

/// 界面里正在编辑的设置；`key` 为空表示沿用这家、这个域名已存的密钥。
fn llm_store(choice: Choice, key: &str) -> MsgResult<LlmStore> {
    llm_load()?.with(choice, key).map_err(llm_msg)
}

async fn llm_run<T: Send + 'static>(f: impl FnOnce() -> Result<T, LlmError> + Send + 'static) -> MsgResult<T> {
    tauri::async_runtime::spawn_blocking(f).await.unwrap_or(Err(LlmError::Network)).map_err(llm_msg)
}

#[tauri::command]
async fn llm_get() -> MsgResult<LlmView> {
    let store = llm_load()?;
    let catalog: serde_json::Value = serde_json::from_str(vendors::JSON).unwrap_or_default();
    Ok(LlmView {
        vendors: catalog["vendors"].clone(),
        saved: store.saved().into_iter().map(|(vendor, origin)| (vendor.into(), origin.into())).collect(),
        choice: store.choice,
    })
}

#[tauri::command]
async fn llm_save(choice: Choice, key: String) -> MsgResult<()> {
    let store = llm_store(choice, &key)?;
    store.settings().and_then(|s| s.check().and(s.headers())).map_err(llm_msg)?;
    #[cfg(target_os = "linux")]
    return platform::llm::save(&store).map_err(|_| Msg::new(keys::LINUX_WALLET, &[]));
    #[cfg(not(target_os = "linux"))]
    let path = if cfg!(target_os = "macos") { "Keychain" } else { "llm.dat" };
    #[cfg(not(target_os = "linux"))]
    platform::llm::save(&store).map_err(|e| Msg::new(keys::ERROR_SAVE, &[("path", path.into()), ("err", e)]))
}

/// 用正在编辑的设置发一张测试图片。返回模型有没有认对。
#[tauri::command]
async fn llm_test(choice: Choice, key: String) -> MsgResult<bool> {
    let store = llm_store(choice, &key)?;
    llm_run(move || platform::llm::test(&store)).await
}

/// 打开服务商的密钥申请页（`key`）或隐私说明（`privacy`）。只打开目录里的地址。
#[tauri::command]
fn llm_open(vendor: String, page: String) -> MsgResult<()> {
    let url = vendors::vendor(&vendor).and_then(|v| if page == "key" { v.key_url.as_deref() } else { v.privacy_url.as_deref() });
    url.map_or(Ok(()), platform::open_url)
}

/// 从服务商读能看图的模型。
#[tauri::command]
async fn llm_models(choice: Choice, key: String) -> MsgResult<Vec<vendors::Model>> {
    // 公开的列表没填密钥也能读
    let store = match llm_load()?.with(choice.clone(), &key) {
        Err(LlmError::NoKey) => LlmStore { choice: Some(choice), ..Default::default() },
        store => store.map_err(llm_msg)?,
    };
    llm_run(move || platform::llm::models(&store)).await
}

// ---------------------------------------------------------------- WebDAV 同步

type SyncResult<T> = Result<T, mousetroke_core::webdav::Error>;

fn sync_msg(error: mousetroke_core::webdav::Error) -> Msg {
    Msg::new(error.key(), &[])
}

/// 上传失败：404/409 多半是目标文件所在的文件夹不存在（坚果云根目录不允许直接放文件）。
/// 说明原因与做法，带上文件夹名；根目录路径则提示改成“文件夹名/文件名”。
fn sync_upload_error(error: mousetroke_core::webdav::Error, path: &str) -> Msg {
    use mousetroke_core::webdav;
    match error {
        webdav::Error::NotFound | webdav::Error::Conflict => match webdav::parent(path) {
            Some(folder) => Msg::new(keys::UI_SYNC_ERROR_MISSING_FOLDER, &[("folder", folder)]),
            None => Msg::new(keys::UI_SYNC_ERROR_FOLDER_REQUIRED, &[]),
        },
        e => sync_msg(e),
    }
}

/// 路径里是否有 `.`/`..` 段（拼进完整地址会被规范化，指到别的资源）。
fn path_has_dot_segment(path: &str) -> bool {
    path.split('/').any(|s| s == "." || s == "..")
}

/// 显式操作都带上界面里正在编辑的值：测试连接不需要先保存账号或打开同步开关。
/// 平台层只负责发一次请求，状态码到错误的映射在 core。
fn sync_request(method: mousetroke_core::webdav::Method, url: &str, authorization: &str, body: &[u8], plain: mousetroke_core::webdav::Plain) -> SyncResult<mousetroke_core::webdav::Response> {
    platform::webdav::request(method, url, authorization, body, mousetroke_core::webdav::CAP, plain)
}

/// 每次操作在发出请求前判断一次地址。公网 http 没确认过就返回 `ui.sync.http.ask`，
/// 界面弹框确认后把 `host` 存进 `http_ok` 再重试。
fn sync_plain(webdav: &WebDav) -> MsgResult<mousetroke_core::webdav::Plain> {
    use std::net::ToSocketAddrs;
    mousetroke_core::webdav::plain(&webdav.url, webdav.http_ok.as_deref(), |host, port| {
        (host, port).to_socket_addrs().map(|a| a.map(|a| a.ip()).collect()).unwrap_or_default()
    })
    .map_err(|host| Msg::new(keys::UI_SYNC_HTTP_ASK, &[("host", host)]))
}

/// 测试连接：用 PROPFIND（`Depth: 0`）访问服务器根目录与目标文件夹。
/// 传界面里正在编辑的地址与账号，不需要先保存或启用。
#[tauri::command]
async fn webdav_test(webdav: WebDav) -> MsgResult<()> {
    use mousetroke_core::webdav;
    tauri::async_runtime::spawn_blocking(move || -> MsgResult<()> {
        if webdav.username.trim().is_empty() || webdav.password.is_empty() {
            return Err(sync_msg(webdav::Error::Auth));
        }
        if path_has_dot_segment(&webdav.path) {
            return Err(Msg::new(keys::UI_SYNC_ERROR_INVALID, &[]));
        }
        let auth = webdav::authorization(&webdav.username, &webdav.password);
        let root = webdav::root(&webdav.url).map_err(sync_msg)?;
        let plain = sync_plain(&webdav)?;
        // 目录不能 GET：坚果云对 GET 目录返回 403，PROPFIND 返回 207；PROPFIND 是 WebDAV 查目录的标准方法。
        match sync_request(webdav::Method::Propfind, &root, &auth, &[], plain).map_err(sync_msg)?.take() {
            Ok(_) => {}
            // 测试读的是服务器根目录而非配置路径：404 说明地址或根目录不对，不能说“文件不存在”。
            Err(webdav::Error::NotFound) => return Err(Msg::new(keys::UI_SYNC_TEST_NOT_FOUND, &[])),
            Err(e) => return Err(sync_msg(e)),
        }
        // 目标文件所在文件夹必须存在：提前发现，不等上传才失败（坚果云根目录不允许直接放文件）。
        let Some(folder) = webdav::parent(&webdav.path) else { return Ok(()) };
        // 目录地址带结尾 `/`，避免服务器对无斜杠目录回 301（curl 不跟随重定向）。
        let folder_url = format!("{}/", webdav::target(&webdav.url, &folder).map_err(sync_msg)?);
        match sync_request(webdav::Method::Propfind, &folder_url, &auth, &[], plain).map_err(sync_msg)?.take() {
            Ok(_) => Ok(()),
            Err(webdav::Error::NotFound | webdav::Error::Conflict) => Err(Msg::new(keys::UI_SYNC_ERROR_MISSING_FOLDER, &[("folder", folder)])),
            Err(e) => Err(sync_msg(e)),
        }
    })
    .await
    .map_err(|_| Msg::new(keys::UI_SYNC_ERROR_NETWORK, &[]))?
}

/// 上传当前配置。目标文件不存在时由服务器创建（PUT 语义）。
/// 远端文件里不带账号与应用密码：别的电脑下载后各自填写，密码不离开这台电脑。
#[tauri::command]
async fn webdav_upload(mut config: Config, webdav: WebDav) -> MsgResult<()> {
    use mousetroke_core::webdav;
    validate_config(&config)?;
    config.settings.webdav = WebDav::default();
    let body = config.to_json();
    tauri::async_runtime::spawn_blocking(move || {
        if !webdav.enabled {
            return Err(sync_msg(webdav::Error::Disabled));
        }
        if path_has_dot_segment(&webdav.path) {
            return Err(sync_msg(webdav::Error::Invalid));
        }
        let target = webdav::target(&webdav.url, &webdav.path).map_err(sync_msg)?;
        let plain = sync_plain(&webdav)?;
        sync_request(webdav::Method::Put, &target, &webdav::authorization(&webdav.username, &webdav.password), body.as_bytes(), plain)
            .map_err(sync_msg)?
            .take()
            .map(|_| ())
            .map_err(|e| sync_upload_error(e, &webdav.path))
    })
    .await
    .map_err(|_| Msg::new(keys::UI_SYNC_ERROR_NETWORK, &[]))?
}

/// 下载远端配置并返回给界面，由界面走与「导入配置文件」相同的替换流程（含损坏恢复、
/// 撤销、自动保存），不再在后端直接落盘。远端内容必须是可解析、能通过保存校验的
/// Mousetroke 配置：坏内容或无关 JSON 不会进入替换流程。
#[tauri::command]
async fn webdav_download(webdav: WebDav) -> MsgResult<Config> {
    use mousetroke_core::webdav;
    tauri::async_runtime::spawn_blocking(move || {
        if !webdav.enabled {
            return Err(sync_msg(webdav::Error::Disabled));
        }
        // `.` / `..` 段拼进完整地址后会被规范化，指到别的资源（如 `./config.json`），用 invalid 提示拒绝。
        if path_has_dot_segment(&webdav.path) {
            return Err(Msg::new(keys::UI_SYNC_ERROR_INVALID, &[]));
        }
        let target = webdav::target(&webdav.url, &webdav.path).map_err(sync_msg)?;
        let plain = sync_plain(&webdav)?;
        let body = sync_request(webdav::Method::Get, &target, &webdav::authorization(&webdav.username, &webdav.password), &[], plain).map_err(sync_msg)?.take().map_err(sync_msg)?;
        let text = String::from_utf8(body).map_err(|_| sync_msg(webdav::Error::InvalidContent))?;
        // 服务端可能回 200 但内容不是配置：Config 会给缺失字段补默认值，只靠解析会得到一份空配置
        // 并清空本机设置，所以先核对顶层结构。
        let raw: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| sync_msg(webdav::Error::InvalidContent))?;
        if !is_config_document(&raw) {
            return Err(sync_msg(webdav::Error::InvalidContent));
        }
        let mut config = Config::from_json(&text).map_err(|_| sync_msg(webdav::Error::InvalidContent))?;
        validate_config(&config)?;
        // 用界面里正在编辑的同步账号：远端文件不带账号（上传时已剥掉），且磁盘副本可能是旧的。
        config.settings.webdav = webdav;
        Ok(config)
    })
    .await
    .map_err(|_| Msg::new(keys::UI_SYNC_ERROR_NETWORK, &[]))?
}

// ---------------------------------------------------------------- 单实例

/// 消费平台传来的关于页请求。
#[tauri::command]
fn take_about_request() -> bool { ABOUT.swap(false, Ordering::AcqRel) }

#[cfg(target_os = "macos")]
#[tauri::command]
fn take_setup_request() -> bool { SETUP.swap(false, Ordering::AcqRel) }

#[cfg(target_os = "macos")]
#[tauri::command]
fn take_permissions_request() -> bool { PERMISSIONS.swap(false, Ordering::AcqRel) }

#[cfg(target_os = "macos")]
fn show_setup(app: &tauri::AppHandle) {
    SETUP.store(true, Ordering::Release);
    let _ = app.emit("show-setup", ());
    focus_window(app);
}

#[cfg(target_os = "macos")]
fn show_permissions(app: &tauri::AppHandle) {
    PERMISSIONS.store(true, Ordering::Release);
    let _ = app.emit("show-permissions", ());
    focus_window(app);
}

/// 手动检查同样记录最新版本，让侧栏标记、提示条和托盘菜单与检查结果一致。
#[tauri::command]
async fn check_update(paths: State<'_, AppPaths>) -> MsgResult<platform::update::Check> {
    let check = tauri::async_runtime::spawn_blocking(platform::update::check).await
        .map_err(|_| Msg::new(keys::UPDATE_ERROR_NETWORK, &[]))?
        .map_err(|e| Msg::new(e.key(), &[]))?;
    let _ = UpdateState::update(&update::state_path(&paths.config), |s| s.latest = Some(check.latest.clone()));
    Ok(check)
}

/// 需要提示的新版本（比当前新、未被忽略），来自自动或手动检查记录；不联网。
#[tauri::command]
fn update_hint(paths: State<AppPaths>) -> Option<String> {
    UpdateState::load(&update::state_path(&paths.config)).pending(env!("CARGO_PKG_VERSION"))
}

/// 忽略此版本：侧栏标记、提示条和托盘菜单都不再显示它，出现更新的版本后恢复。
#[tauri::command]
fn ignore_update(version: String, paths: State<AppPaths>) -> MsgResult<()> {
    let path = update::state_path(&paths.config);
    UpdateState::update(&path, |s| s.ignored = Some(version))
        .map_err(|e| Msg::new(keys::ERROR_SAVE, &[("path", path.display().to_string()), ("err", e.to_string())]))
}

/// 在浏览器里下载安装文件：macOS 的后备入口，Linux 的唯一入口。下载地址在原生侧重新解析。
#[tauri::command]
async fn download_update() -> MsgResult<()> {
    #[cfg(not(windows))]
    {
        let url = tauri::async_runtime::spawn_blocking(platform::update::download).await
            .map_err(|_| Msg::new(keys::UPDATE_ERROR_NETWORK, &[]))?
            .map_err(|e| Msg::new(e.key(), &[]))?;
        platform::open_url(&url)
    }
    #[cfg(windows)]
    Err(Msg::new(keys::UPDATE_ERROR_NETWORK, &[]))
}

/// 两个平台均在阻塞工作线程完成验证和替换，再退出设置进程交给助手重启。
#[tauri::command]
async fn install_update(paths: State<'_, AppPaths>, app: tauri::AppHandle) -> MsgResult<()> {
    #[cfg(windows)]
    {
        let exe = engine_exe().ok_or_else(|| Msg::new(keys::ERROR_ENGINE_NOT_FOUND, &[]))?;
        let config = paths.config.clone();
        let progress = app.clone();
        tauri::async_runtime::spawn_blocking(move || platform::update::install(&exe, &config, &|p| { let _ = progress.emit("update-progress", p); })).await
            .map_err(|_| Msg::new(keys::UPDATE_ERROR_REPLACE, &[]))?
            .map_err(|e| Msg::new(e.key(), &[]))?;
        // 新进程等待本 PID 退出；引擎也通过托盘同一退出路径停止。
        app.exit(0);
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        let config = paths.config.clone();
        let progress = app.clone();
        tauri::async_runtime::spawn_blocking(move || platform::update::install(&config, &|p| { let _ = progress.emit("update-progress", p); })).await
            .map_err(|_| Msg::new(keys::UPDATE_ERROR_REPLACE, &[]))?
            .map_err(|e| Msg::new(e.key(), &[]))?;
        app.exit(0);
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (paths, app);
        Err(Msg::new(keys::UPDATE_ERROR_REPLACE, &[]))
    }
}

/// 取消正在进行的更新，等清理完再返回（见各平台的 `update::cancel`）；关窗前也会调用。
#[tauri::command]
async fn cancel_update() -> MsgResult<()> {
    #[cfg(any(windows, target_os = "macos"))]
    tauri::async_runtime::spawn_blocking(platform::update::cancel).await
        .map_err(|_| Msg::new(keys::UPDATE_ERROR_REPLACE, &[]))?;
    Ok(())
}

mod pet_assets;

/// 运行设置界面（阻塞到窗口关闭）。`config` 缺省为默认配置路径。已有设置窗口时把它带到前台后返回。
pub fn run(config: Option<PathBuf>) {
    // 启动时按配置确定语言：窗口标题等少量原生文字依赖它
    let config = config.unwrap_or_else(platform::default_config_path);
    // 便携版：设置窗口的 WebView2 缓存也放进数据目录，不写 %LOCALAPPDATA%（环境变量优先于 Tauri 的默认目录）；
    // 设了 `local=` 时放进本机运行数据目录，同步文件夹里就不会有被 WebView2 独占打开的文件
    if let Some(dir) = mousetroke_core::schema::portable_data_dir() {
        let webview = mousetroke_core::schema::portable_local_dir().unwrap_or(dir).join("webview");
        // 新电脑上本机目录可能还不存在（引擎没先启动过）
        let _ = std::fs::create_dir_all(&webview);
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", webview);
    }
    mousetroke_core::i18n::init_from_config(&config, &platform::system_langs());
    let updated = std::env::args().any(|s| s == "--updated");
    UPDATED.store(updated, Ordering::Release);
    ABOUT.store(updated || std::env::args().any(|s| s == "--about"), Ordering::Release);
    #[cfg(target_os = "macos")]
    SETUP.store(std::env::args().any(|s| s == "--setup"), Ordering::Release);
    #[cfg(target_os = "macos")]
    PERMISSIONS.store(std::env::args().any(|s| s == "--permissions"), Ordering::Release);
    let handler: fn(tauri::ipc::Invoke) -> bool = tauri::generate_handler![
        init_state,
        reload_if_changed,
        action_catalog,
        pinyin_table,
        expand_preset,
        validate_preset,
        preview_effect,
        save_config,
        set_recorder_area,
        get_engine_status,
        set_ui_lang,
        validate_keys,
        keys_capture,
        keys_capture_next,
        record_trace,
        classify_stroke,
        shape_sample,
        shape_compare,
        shape_limits,
        analyze_gesture_import,
        import_legacy,
        sp_analyze,
        sp_apply,
        config_import_analyze,
        config_import_apply,
        load_config_file,
        export_config,
        pick_file,
        pick_folder,
        floater_preview,
        recover_config,
        running_apps,
        app_names,
        usage_stats,
        installed_apps,
        app_icons,
        resolve_app,
        preset_apps,
        group_templates,
        menu_styles,
        site_icons::site_icons,
        site_icons::fetch_site_icon,
        site_icons::save_site_icon,
        apps_installed,
        app_info,
        check_update,
        install_update,
        cancel_update,
        download_update,
        take_about_request,
        #[cfg(target_os = "macos")]
        take_setup_request,
        #[cfg(target_os = "macos")]
        take_permissions_request,
        #[cfg(target_os = "macos")]
        mac_permissions::get_permissions,
        #[cfg(target_os = "macos")]
        mac_permissions::request_permission,
        #[cfg(target_os = "macos")]
        mac_permissions::restart_engine,
        open_path,
        export_diagnostics,
        pick_window,
        desktop_scope,
        set_autostart,
        start_engine,
        reveal_config,
        llm_get,
        llm_save,
        llm_test,
        llm_models,
        llm_open,
        webdav_test,
        webdav_upload,
        webdav_download,
        update_hint,
        ignore_update,
    ];
    let mut context = tauri::generate_context!();
    context.assets = Box::new(pet_assets::PetAssets(context.assets));
    tauri::Builder::default()
        // 必须最先注册：已有实例时把参数转交过去并立即退出，不再创建窗口
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            #[cfg(target_os = "macos")]
            if argv.iter().any(|a| a == "--setup") {
                show_setup(app);
                return;
            }
            #[cfg(target_os = "macos")]
            if argv.iter().any(|a| a == "--permissions") {
                show_permissions(app);
                return;
            }
            show_window(app, argv.iter().any(|a| a == "--about"));
        }))
        .manage(AppPaths { config })
        // 记下正在执行的命令：同步命令在界面线程上跑，卡住时看门狗据此写日志
        .invoke_handler(move |invoke| {
            let _busy = watchdog::command(invoke.message.command());
            handler(invoke)
        })
        .setup(|app| {
            platform::setup(app);
            watchdog::start(app.handle().clone());
            // 窗口标题在显示前就按当前语言设好（tauri.conf.json 里是中文占位，
            // 前端 init 后的 set_ui_lang 才来不及闪）；兜底：1.5s 后仍未显示则强制显示，避免"打不开"
            let w = app.get_webview_window("main").expect("main 窗口"); // i18n:allow 内部断言
            let _ = w.set_title(t(keys::UI_WINDOW_TITLE));
            // 清除上一个设置进程可能留下的画布位置；窗口移动或缩放变化时重发
            #[cfg(target_os = "linux")]
            platform::send_canvas(None);
            #[cfg(not(target_os = "linux"))]
            {
                sync_canvas(&w, Some(None));
                let moved = w.clone();
                w.on_window_event(move |e| {
                    if matches!(e, tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) | tauri::WindowEvent::ScaleFactorChanged { .. }) {
                        sync_canvas(&moved, None);
                    }
                });
            }
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                let _ = w.show();
            });
            Ok(())
        })
        .run(context)
        .expect("设置程序启动失败"); // i18n:allow 内部断言
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feedback_links_prefill_issue_form_and_mail() {
        let issue = issue_url("0.3.7", "Windows 11 Pro 25H2", "Mousetroke 0.3.7 · x");
        assert!(issue.starts_with("https://github.com/eiaao/mousetroke/issues/new?template=bug_report.yml&version=0.3.7&os=Windows%2011%20Pro%2025H2&log=Mousetroke%200.3.7%20"));
        // 字段 id 要和 issue 模板一致
        let template = include_str!("../../../.github/ISSUE_TEMPLATE/bug_report.yml");
        for id in ["version", "os", "log"] {
            assert!(template.contains(&format!("id: {id}\n")), "{id}");
        }
        let mail = mail_url("0.3.7", "d.txt", "summary");
        assert!(mail.starts_with(&format!("mailto:{FEEDBACK_EMAIL}?subject=Mousetroke%200.3.7%20feedback&body=")));
        assert!(mail.contains("d.txt") && mail.contains("%0D%0A") && !mail.contains(' '));
    }

    #[test]
    fn remote_document_must_carry_the_config_shape() {
        let cfg = |json: &str| serde_json::from_str::<serde_json::Value>(json).unwrap();
        // 只有 version：Config 会补出空 scopes/gestures 与默认 settings，会把本机配置清空。
        assert!(!is_config_document(&cfg(r#"{"version":3}"#)));
        assert!(!is_config_document(&cfg(r#"{"error":"maintenance"}"#)));
        assert!(!is_config_document(&cfg("[]")));
        // 类型不对、版本号不合理的同样拒绝。
        assert!(!is_config_document(&cfg(r#"{"version":"3","scopes":[],"settings":{}}"#)));
        assert!(!is_config_document(&cfg(r#"{"version":0,"scopes":[],"settings":{}}"#)));
        assert!(!is_config_document(&cfg(r#"{"version":3,"scopes":{},"settings":{}}"#)));
        assert!(!is_config_document(&cfg(r#"{"version":3,"scopes":[],"gestures":[]}"#)));
        assert!(!is_config_document(&cfg(r#"{"version":3,"scopes":[],"settings":{},"gestures":{}}"#)));
        // 空手势库在上传时会整体省略，因此 gestures 可缺省。
        assert!(is_config_document(&cfg(r#"{"version":3,"scopes":[],"settings":{}}"#)));
        assert!(is_config_document(&cfg(r#"{"version":3,"scopes":[],"settings":{},"gestures":[]}"#)));
        // 真实配置一定通过。
        assert!(is_config_document(&serde_json::from_str(&Config::builtin().to_json()).unwrap()));
    }

    #[test]
    fn saving_requires_a_consistent_gesture_library() {
        let config = Config::builtin();
        assert!(!config.gestures.is_empty());
        assert!(validate_config(&config).is_ok());
        let mut broken = config.clone();
        let binding = broken.scopes.iter_mut().flat_map(|s| &mut s.bindings).find(|b| b.gesture.is_some()).unwrap();
        binding.pattern = vec![Step::Edge { edge: 1 }];
        assert_eq!(validate_config(&broken).unwrap_err().key, keys::UI_GESTURES_SAVE_INVALID);
        // 整理分析只读配置
        let plan = analyze_gesture_import(config.clone(), AdoptSource::Global);
        assert!(plan.groups.is_empty(), "内置配置的通用手势已全部入库");
    }

    #[test]
    fn settings_never_saves_fallback_defaults_over_an_unparseable_file() {
        let dir = std::env::temp_dir().join(format!("mousetroke-settings-protection-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("config.json");
        let original = "{ invalid JSON";
        std::fs::write(&path, original).unwrap();
        let (config, exists, error) = config_snapshot(&path);
        assert!(exists && error.is_some());
        assert!(config.all_bindings().count() >= if cfg!(target_os = "linux") { 30 } else { 40 });
        assert!(save_config_at(&path, &config).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), original);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn preset_validation_accepts_native_and_advanced_actions_and_identifies_bad_params() {
        for (id, params) in [
            ("window.snap_left", serde_json::json!({})),
            ("text.type", serde_json::json!({"text":"hello"})),
            ("text.search", serde_json::json!({"engine":"custom","url":"https://example.org/?q=%MS_SELECTED_TEXT%"})),
            ("text.datetime", serde_json::json!({"format":"custom","custom_format":"YYYY-MM-DD HH:mm"})),
            ("edit.copy", serde_json::json!({})),
        ] {
            assert!(validate_preset(id.into(), params.as_object().unwrap().clone(), "en-US".into()).is_ok(), "{id}");
        }
        for (id, params, param) in [
            ("text.search", serde_json::json!({"engine":"custom","url":"https://example.org/"}), "url"),
            ("text.search", serde_json::json!({"engine":"custom","url":"file://example/%MS_SELECTED_TEXT%"}), "url"),
            ("text.datetime", serde_json::json!({"format":"custom","custom_format":"YYYY-MM-DD '"}), "custom_format"),
        ] {
            let error = validate_preset(id.into(), params.as_object().unwrap().clone(), "en-US".into()).unwrap_err();
            assert_eq!(error.key, "preset.status.invalid_param");
            assert_eq!(error.params["param"], param);
        }
    }

    #[test]
    fn preset_validation_reports_paste_delay_range_errors() {
        for id in ["text.type", "text.datetime"] {
            for delay in ["49", "5001", "150.5", "oops"] {
                let mut params = serde_json::json!({"text":"hello","paste_delay_ms":delay}).as_object().unwrap().clone();
                let error = validate_preset(id.into(), params.clone(), "en-US".into()).unwrap_err();
                assert_eq!(error.key, "preset.status.invalid_param");
                assert_eq!(error.params["param"], "paste_delay_ms");
                params.insert("method".into(), serde_json::json!("type"));
                assert!(validate_preset(id.into(), params, "en-US".into()).is_ok());
            }
        }
    }

    #[test]
    fn settings_catalog_exposes_future_action_presentation_and_expansion() {
        let catalog = serde_json::to_value(action_catalog()).unwrap();
        assert_eq!(catalog["presets"].as_array().unwrap().len(), 118);
        assert_eq!(catalog["presets"][0]["advanced_expansion"]["windows"], true);
        assert_eq!(catalog["presets"].as_array().unwrap().iter().find(|p| p["id"] == "window.snap_left").unwrap()["advanced_expansion"]["windows"], false);
        assert_eq!(catalog["unknownActionKey"], "preset.status.unknown");
        assert!(catalog["knownActionTypes"].as_array().unwrap().contains(&serde_json::json!("preset")));
        assert!(expand_preset("edit.copy".into(), Params::new(), "en-US".into()).is_ok());
        assert_eq!(expand_preset("future.preset".into(), Params::new(), "en-US".into()).unwrap_err().key, "preset.status.unknown");
        assert_eq!(expand_preset("window.snap_left".into(), Params::new(), "en-US".into()).unwrap_err().key, "preset.status.native_only");
    }

    #[test]
    fn settings_catalog_common_actions_follow_builtin_defaults_and_expand_with_params() {
        let common = &action_catalog().common_preset_ids;
        assert!(common.contains(&"browser.close_tab"));
        // 常用 = 默认配置用到的动作 + 输入文字、搜索选中文字、打开网站
        for extra in ["text.type", "text.search", "open.website"] {
            assert!(common.contains(&extra), "{extra} 应在常用分类里");
        }
        for id in common.iter() {
            assert!(action_presets::find(id).is_some(), "{id} 不在注册表");
        }
        // 与注册表顺序一致（选择器按注册表顺序展示）
        let registry_order: Vec<_> = action_presets::REGISTRY.iter().map(|p| p.id).filter(|id| common.contains(id)).collect();
        assert_eq!(common.as_slice(), registry_order.as_slice());

        // 带参数展开：搜索引擎默认值随界面语言，必填参数缺失时报错
        let search = expand_preset("text.search".into(), serde_json::json!({ "engine": "baidu" }).as_object().unwrap().clone(), "zh-CN".into()).unwrap();
        assert!(serde_json::to_string(&search).unwrap().contains("baidu.com"));
        let translate = expand_preset("text.translate".into(), serde_json::json!({ "service": "deepl", "target_language": "en-US" }).as_object().unwrap().clone(), "zh-CN".into()).unwrap();
        assert!(serde_json::to_string(&translate).unwrap().contains("deepl.com"));
        let mut empty = Params::new();
        empty.insert("url".into(), serde_json::json!(""));
        assert_eq!(expand_preset("open.website".into(), empty, "en-US".into()).unwrap_err().key, "preset.status.invalid_param");
    }

    #[test]
    fn older_macs_list_the_capture_actions_with_the_reason() {
        let reason = |supported, key| presets(supported).iter().filter_map(|p| match p.macos {
            action_presets::Implementation::Unsupported { reason_key } if reason_key == key => Some(p.id),
            _ => None,
        }).collect::<Vec<_>>();
        assert_eq!(reason(false, "preset.status.needs_macos_14"), ["capture.snip", "capture.pin", "capture.ocr", "capture.llm"]);
        assert!(reason(true, "preset.status.needs_macos_14").is_empty());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn mac_key_validation_rejects_items_the_engine_cannot_execute() {
        for keys in ["{F24}", "{MEDIA_STOP}", "{INS}"] {
            assert_eq!(validate_keys(keys.into()).unwrap().key, keys::MAC_SETTINGS_KEYS_UNSUPPORTED);
        }
        for keys in ["#c", "%{LEFT}", "^+{F12}", "#c{SLEEP 500}#v", "^({MOUSE_LEFT 2}){MOUSE_WHEEL -120}"] {
            assert!(validate_keys(keys.into()).is_none());
        }
    }

    #[test]
    fn saving_keeps_a_floater_position_dragged_while_settings_was_open() {
        let mut ui = Config::builtin();
        let seen = placement(&ui);
        let dragged: Placement = ("custom".into(), "DISPLAY2".into(), [-80, 300]);
        keep_dragged_placement(&mut ui, Some(&seen), Some(dragged.clone()));
        assert_eq!(placement(&ui), dragged);
        // 界面里恢复了默认：以界面为准
        let mut reset = Config::builtin();
        keep_dragged_placement(&mut reset, Some(&dragged), Some(dragged.clone()));
        assert_eq!(placement(&reset), seen);
    }

    #[test]
    fn settings_config_round_trip() {
        let dir = std::env::temp_dir().join(format!("mousetroke-settings-smoke-{}-{:?}", std::process::id(), std::thread::current().id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config with spaces.json");
        let (mut config, exists, error) = config_snapshot(&path);
        assert!(!exists);
        assert!(error.is_none());
        config.settings.pause_hotkey = "^%#p".into();
        config.settings.language = "ja-JP".into();
        assert!(validate_keys(config.settings.pause_hotkey.clone()).is_none());
        save_config_at(&path, &config).unwrap();
        let (loaded, exists, error) = config_snapshot(&path);
        assert!(exists);
        assert!(error.is_none());
        assert_eq!(serde_json::to_value(&loaded).unwrap(), serde_json::to_value(&config).unwrap());
        let exported = dir.join("export.json");
        export_config(exported.to_string_lossy().into(), loaded).unwrap();
        let imported = load_config_file(exported.to_string_lossy().into()).unwrap();
        assert_eq!(serde_json::to_value(imported).unwrap(), serde_json::to_value(config).unwrap());
        std::fs::write(&path, "invalid json").unwrap();
        assert!(config_snapshot(&path).2.is_some());
        std::fs::remove_file(path).unwrap();
        std::fs::remove_file(exported).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn exported_file_carries_no_webdav_credentials() {
        let dir = std::env::temp_dir().join(format!("mousetroke-export-redact-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("export.json");
        let mut config = Config::builtin();
        config.settings.webdav = WebDav { enabled: true, url: "https://dav.example.com/dav/".into(), username: "alice@example.com".into(), password: "app-pass-1234".into(), path: "a/b.json".into(), http_ok: Some("dav.example.com:80".into()) };
        export_config(path.to_string_lossy().into(), config).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        // 导出文件常被转发或贴进 issue：账号与应用密码不能出现。
        assert!(!text.contains("alice@example.com"), "{text}");
        assert!(!text.contains("app-pass-1234"), "{text}");
        // 重新导入得到的是默认（空）WebDAV 设置，而不是被抹成了别的值。
        assert_eq!(load_config_file(path.to_string_lossy().into()).unwrap().settings.webdav, WebDav::default());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// 大模型的密钥单独加密存放，不会跟着导出的配置和诊断文件出去。用假密钥和临时目录。
    #[cfg(windows)]
    #[test]
    fn exported_files_carry_no_llm_key() {
        use mousetroke_core::llm::CUSTOM;
        const KEY: &str = "sk-export-test-0123456789";
        const HOST: &str = "llm-export-test.example.com";
        let dir = std::env::temp_dir().join(format!("mousetroke-export-llm-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = LlmStore::default().with(Choice { vendor: CUSTOM.into(), model: "m".into(), url: format!("https://{HOST}/v1"), ..Default::default() }, KEY).ok().unwrap();
        platform::llm::save_to(&dir.join("llm.dat"), &store).unwrap();
        assert_eq!(platform::llm::load_from(&dir.join("llm.dat")).settings().ok().unwrap().key, KEY);
        // 配置就在它旁边，动作也用到了大模型
        let path = dir.join("config.json");
        let mut config = Config::builtin();
        config.scopes[0].bindings[0].action = serde_json::from_value(serde_json::json!({ "type": "preset", "id": "capture.llm", "params": { "task": "llm_table" } })).unwrap();
        config.save(&path).unwrap();
        let exported = dir.join("export.json");
        export_config(exported.to_string_lossy().into(), Config::load(&path).unwrap()).unwrap();
        let env = diagnostics::Env { version: "0".into(), os: "Windows".into(), arch: "x86_64".into(), engine_running: true, autostart: false, monitors: vec![] };
        let report = diagnostics::render(&env, Config::load(&path).as_ref().map_err(String::as_str), "", "now");
        for text in [std::fs::read_to_string(&exported).unwrap(), report] {
            assert!(text.contains("capture.llm") || text.contains("Windows"));
            assert!(!text.contains(KEY) && !text.contains(HOST), "{text}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn upload_folder_errors_explain_the_folder_and_how_to_fix_it() {
        use mousetroke_core::webdav::Error;
        // 坚果云根目录不允许直接放文件，或目标文件夹不存在：404/409 都要说明原因与做法。
        let missing = sync_upload_error(Error::NotFound, "我的坚果云/mousetroke-config.json");
        assert_eq!(missing.key, keys::UI_SYNC_ERROR_MISSING_FOLDER);
        assert_eq!(missing.params.get("folder").map(String::as_str), Some("我的坚果云"));
        let conflict = sync_upload_error(Error::Conflict, "team/sub/config.json");
        assert_eq!(conflict.key, keys::UI_SYNC_ERROR_MISSING_FOLDER);
        assert_eq!(conflict.params.get("folder").map(String::as_str), Some("team/sub"));
        let root = sync_upload_error(Error::NotFound, "mousetroke-config.json");
        assert_eq!(root.key, keys::UI_SYNC_ERROR_FOLDER_REQUIRED);
        assert!(root.params.is_empty());
        // 其他错误保持原有提示；423 是文件被锁定而不是文件夹缺失。
        assert_eq!(sync_upload_error(Error::Locked, "我的坚果云/mousetroke-config.json").key, keys::UI_SYNC_ERROR_CONFLICT);
        assert_eq!(sync_upload_error(Error::Auth, "我的坚果云/mousetroke-config.json").key, keys::UI_SYNC_ERROR_AUTH);
        assert_eq!(sync_upload_error(Error::Network, "我的坚果云/mousetroke-config.json").key, keys::UI_SYNC_ERROR_NETWORK);
    }

    #[test]
    fn project_urls_follow_ui_language_and_only_allow_fixed_destinations() {
        for (tag, suffix) in [
            ("zh-CN", ""), ("zh-TW", "zh-tw/"), ("en-US", "en/"), ("es-ES", "es/"), ("fr-FR", "fr/"),
            ("de-DE", "de/"), ("ja-JP", "ja/"), ("pt-BR", "pt/"), ("ru-RU", "ru/"),
            ("it-IT", "it/"), ("ko-KR", "ko/"), ("qps-ploc", "en/"), ("unknown", "en/"),
        ] {
            assert_eq!(project_url("homepage", tag).as_deref(), Some(format!("https://mousetroke.com/{suffix}").as_str()));
            assert_eq!(project_url("github", tag).as_deref(), Some("https://github.com/eiaao/mousetroke"));
            assert_eq!(project_url("issues", tag).as_deref(), Some("https://github.com/eiaao/mousetroke/issues"));
            assert_eq!(project_url("author_x", tag).as_deref(), Some("https://x.com/aming_ai"));
            assert_eq!(project_url("releases", tag).as_deref(), Some(platform::update::RELEASES_URL));
            // 文档链接跟随界面语言（zh-CN 无前缀，其余语言用自己的短码；未知语言回退 en/）
            for (what, destination) in [
                ("lua_basics", "lua-basics/"), ("lua_api", "lua-api/"),
                ("lua_examples", "lua-examples/"), ("variables", "actions/#variables"),
                ("key_sequences", "key-sequences/"),
            ] {
                assert_eq!(project_url(what, tag).as_deref(), Some(format!("https://mousetroke.com/{suffix}docs/{destination}").as_str()));
            }
        }
        for what in ["", "https://example.com", "https://mousetroke.com/", "file:///C:/Windows", "Homepage", "github/issues", "lua_api/../", "variables#other"] {
            assert_eq!(project_url(what, "en-US"), None);
        }
    }

    #[test]
    fn shape_commands_use_core_and_reject_degenerate_drawings() {
        let raw = vec![(10.0, 20.0), (50.0, 10.0), (70.0, 70.0)];
        let sample = shape_sample(raw.clone()).unwrap();
        assert_eq!(sample, shape::encode(&shape::normalize(&raw).unwrap()));
        assert_eq!(shape_compare(sample.clone(), sample.clone()), 1.0);
        assert_eq!(shape_compare(vec![], sample.clone()), 0.0);
        assert_eq!(shape_compare(vec![0; shape::SAMPLE_POINTS * 2], sample), 0.0);
        assert_eq!(classify_stroke(vec![(0.0, 0.0), (100.0, 0.0)]), "trace");
        let circle: Vec<_> = (0..=64).map(|i| {
            let angle = std::f64::consts::TAU * i as f64 / 64.0;
            (angle.cos() * 100.0, angle.sin() * 100.0)
        }).collect();
        let circle_sample = shape_sample(circle.clone()).unwrap();
        assert_eq!(classify_stroke(circle), "shape");
        for raw in [vec![], vec![(0.0, 0.0)], vec![(1.0, 1.0); 3], vec![(0.0, 0.0), (0.1, 0.1)], vec![(0.0, 0.0), (f64::NAN, 1.0)]] {
            assert_eq!(shape_sample(raw).unwrap_err().key, keys::UI_SHAPE_TOO_SHORT);
        }
        let limits = shape_limits(shape_sample(vec![(0.0, 0.0), (100.0, 0.0)]).unwrap());
        assert_eq!(limits.accept, shape::ACCEPT);
        assert_eq!(limits.margin, shape::MARGIN);
        assert_eq!(shape_limits(circle_sample).accept, shape::ACCEPT_CURVE);
        assert_eq!(shape_limits(vec![]).accept, shape::ACCEPT);
        assert_eq!(shape_limits(vec![0; 128]).accept, shape::ACCEPT);
        let fixture: serde_json::Value = serde_json::from_str(include_str!("../../mousetroke-core/tests/fixtures/real-shapes.json")).unwrap();
        for (class, samples) in fixture["classes"].as_object().unwrap() {
            for sample in samples.as_array().unwrap() {
                let encoded: Vec<i32> = serde_json::from_value(sample.clone()).unwrap();
                let expected = if class == "Z" { shape::ACCEPT } else { shape::ACCEPT_CURVE };
                assert_eq!(shape_limits(encoded).accept, expected, "{class}");
            }
        }
    }

    #[test]
    fn shape_fixtures_are_core_encoded_and_empty_shapes_cannot_save() {
        // 与核心识别测试的 G 相同：先画圆弧，再向上、向左收笔。
        let arc = |t: f64| {
            let angle = std::f64::consts::PI / 4.0 + 1.5 * std::f64::consts::PI * t;
            (angle.cos() * 160.0, -angle.sin() * 160.0)
        };
        let raw: Vec<_> = (0..=160).map(|i| {
            let t = i as f64 / 160.0;
            if t < 0.78 {
                arc(t / 0.78)
            } else {
                let (a, b, f) = if t < 0.89 { (arc(1.0), (131.2, 0.0), (t - 0.78) / 0.11) }
                    else { ((131.2, 0.0), (8.0, 0.0), (t - 0.89) / 0.11) };
                (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
            }
        }).collect();
        let expected = shape_sample(raw).unwrap();
        for text in [include_str!("../../../tools/uitest/config.json"), include_str!("../../../tools/uitest/config-en.json")] {
            let mut config: Config = serde_json::from_str(text).unwrap();
            assert!(validate_config(&config).is_ok());
            let step = config.scopes[0].bindings.iter_mut().flat_map(|b| &mut b.pattern).find(|s| matches!(s, Step::Shape { .. })).unwrap();
            let Step::Shape { templates } = step else { unreachable!() };
            assert_eq!(templates, &vec![expected.clone()]);
            templates.clear();
            assert_eq!(validate_config(&config).unwrap_err().key, keys::UI_SHAPE_NEEDS_SAMPLE);
            config.scopes[0].bindings.last_mut().unwrap().pattern = vec![Step::Trace { points: vec![] }];
            assert_eq!(validate_config(&config).unwrap_err().key, keys::UI_RECORDER_TOO_SHORT);
        }
    }
}
