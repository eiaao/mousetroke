//! 250ms 窗口快照：WindowServer 在工作线程查询，tap 只做有界命中测试与缓存读取。
use crate::{
    ax::{self, Cf, Raw},
    helpers::{self, Spot, Window},
    overlay::{geometry::Rect, rect},
};
use mousetroke_engine::Target;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSRunningApplication, NSScreen, NSWorkspace};
use objc2_core_foundation::CGRect;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    sync::mpsc,
    time::{Duration, Instant},
};

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGWindowListCopyWindowInfo(options: u32, relative_to: u32) -> Raw;
    fn CGRectMakeWithDictionaryRepresentation(dict: Raw, rect: *mut CGRect) -> bool;
    static kCGWindowLayer: Raw;
    static kCGWindowOwnerPID: Raw;
    static kCGWindowOwnerName: Raw;
    static kCGWindowNumber: Raw;
    static kCGWindowBounds: Raw;
}
#[derive(Default)]
struct Snapshot {
    rows: Vec<Window>,
    targets: HashMap<(u32, usize), Target>,
    front: Option<Target>,
    fullscreen: bool,
    pending: Option<mpsc::Receiver<Vec<Window>>>,
    titles: HashMap<(u32, usize), String>,
    warned_slow: bool,
    next_query: Option<Instant>,
    /// 各屏 Quartz 逻辑坐标，用于识别铺满整屏的透明壳窗口。
    screens: Vec<Rect>,
}
thread_local! { static SNAPSHOT: RefCell<Snapshot> = RefCell::new(Snapshot::default()); }
thread_local! { static DESKTOP: Cell<bool> = const { Cell::new(false) }; }

/// 配置里有没有“桌面”作用域。没有时桌面照旧按前台程序处理，不影响没配过的人。
pub fn set_desktop(on: bool) {
    DESKTOP.with(|d| d.set(on));
}

/// 快照：屏幕上的窗口，含桌面元素（访达的桌面、墙纸）。
fn list() -> Vec<Window> {
    windows(1, |_| true)
}
/// 框选只排除桌面背景条及以下各层、自己的轨迹窗。紧邻背景条上方的小组件仍可选。
fn seen(w: &Window) -> bool {
    const DESKTOP_BACKDROP: i32 = -2147483602;
    w.layer > DESKTOP_BACKDROP && !(w.pid == std::process::id() && w.layer == 1000)
}
/// 框选时现查窗口，从前到后排除桌面元素；手势定位的 list() 仍需要桌面。
pub(crate) fn on_screen() -> Vec<Window> {
    windows(1 | 16, |_| true).into_iter().filter(seen).collect()
}
/// 屏幕上属于这几个程序的窗口。程序名不需要屏幕录制权限。
pub(crate) fn owned_by(names: &[&str]) -> Vec<Window> {
    windows(1 | 16, |row| {
        // 安全：`row` 是窗口列表里的字典，键来自 CoreGraphics。
        unsafe { ax::string(ax::dict(row, kCGWindowOwnerName)) }.is_some_and(|name| names.contains(&name.as_str()))
    })
}
/// 屏幕上属于指定 PID 的普通层窗口；不需要屏幕录制权限，也不受界面语言影响。
pub(crate) fn windows_of_pid(pid: u32) -> Vec<Window> {
    windows(1 | 16, |row| {
        // 安全：`row` 是窗口列表里的字典，键来自 CoreGraphics。
        unsafe { ax::number(ax::dict(row, kCGWindowOwnerPID)) }.is_some_and(|p| p == pid as i64)
    })
}
/// Lua 操作按需读取新快照；查询状态和还原时也需要最小化窗口。
pub(crate) fn lua_windows(on_screen_only: bool) -> Vec<Window> {
    windows(if on_screen_only { 1 | 16 } else { 16 }, |_| true)
}
fn windows(options: u32, wanted: impl Fn(Raw) -> bool) -> Vec<Window> {
    // 安全：公开选项 OnScreenOnly(1)/All(0)|ExcludeDesktopElements(16)，接管 Copy 引用。
    let Some(list) = (unsafe { Cf::owned(CGWindowListCopyWindowInfo(options, 0)) }) else {
        crate::log!("读取 CG 窗口快照失败");
        return Vec::new();
    };
    ax::array(list.raw())
        .into_iter()
        .take(4096)
        .filter(|row| wanted(*row))
        .filter_map(|row| {
            // 安全：键来自 CoreGraphics；不读取需要屏幕录制权限的 kCGWindowName。
            unsafe {
                let layer = ax::number(ax::dict(row, kCGWindowLayer))?.try_into().ok()?;
                let pid = ax::number(ax::dict(row, kCGWindowOwnerPID))?
                    .try_into()
                    .ok()?;
                let wid = ax::number(ax::dict(row, kCGWindowNumber))?
                    .try_into()
                    .ok()?;
                let bounds = ax::dict(row, kCGWindowBounds);
                if bounds.is_null() {
                    return None;
                }
                let mut rect = CGRect::default();
                if !CGRectMakeWithDictionaryRepresentation(bounds, &mut rect) {
                    return None;
                }
                Some(Window {
                    pid,
                    wid,
                    layer,
                    server: ax::string(ax::dict(row, kCGWindowOwnerName)).as_deref() == Some("Window Server"),
                    bounds: Rect {
                        x: rect.origin.x,
                        y: rect.origin.y,
                        w: rect.size.width,
                        h: rect.size.height,
                    },
                })
            }
        })
        .collect()
}
fn target(app: &NSRunningApplication, wid: usize) -> Target {
    let path = |url: Option<objc2::rc::Retained<objc2_foundation::NSURL>>| {
        url.and_then(|u| u.path()).map(|p| p.to_string())
    };
    let (exe, class) = helpers::identity(
        path(app.bundleURL()),
        path(app.executableURL()),
        app.bundleIdentifier()
            .map(|v| v.to_string())
            .unwrap_or_default(),
    );
    Target {
        pid: app.processIdentifier() as u32,
        wid,
        exe,
        class,
        is_desktop: false,
        keep_focus: false,
    }
}
pub fn ignored(target: &Target) -> bool {
    // 没有进程的桌面：那一点上是什么认不清（`Spot::Unknown`）
    target.pid == std::process::id() || ignored_bundle(&target.class) || (target.is_desktop && target.pid == 0)
}

/// 本程序的设置窗口（不含引擎自身进程）；按键手势只在其录制画布上放行。
pub fn is_settings(target: &Target) -> bool {
    target.pid != std::process::id()
        && matches!(target.class.as_str(), "io.github.eiaao.mousetroke" | "io.github.eiaao.mousetroke-settings" | "dev.mousetroke.settings")
}

/// bundle id → 本机安装的 .app 位置；Launch Services 找不到即视为没装。
pub fn app_path(bundle_id: &str) -> Option<std::path::PathBuf> {
    NSWorkspace::sharedWorkspace()
        .URLForApplicationWithBundleIdentifier(&objc2_foundation::NSString::from_str(bundle_id))?
        .path()
        .map(|p| p.to_string().into())
}

/// 自身与系统外壳不作为手势目标，也不出现在设置的作用域候选里。
pub fn ignored_bundle(id: &str) -> bool {
    matches!(
        id,
        "io.github.eiaao.mousetroke"
            | "io.github.eiaao.mousetroke-settings"
            | "dev.mousetroke.settings"
            | "com.apple.dock"
            | "com.apple.controlcenter"
            | "com.apple.notificationcenterui"
            | "com.apple.systemuiserver"
    )
}

/// 设置点选器选中的对象。
pub enum Picked {
    App { identity: String, name: String },
    Desktop,
}

/// 设置点选器只读所属应用与边界，不读取窗口标题，不需要屏幕录制权限。桌面的判定与手势相同。
pub fn pick_at(mtm: MainThreadMarker, x: f64, y: f64) -> Option<Picked> {
    let windows = list();
    let app = |w: &Window| NSRunningApplication::runningApplicationWithProcessIdentifier(w.pid as i32);
    for window in windows.iter().filter(|w| w.layer == 0 && w.pid != std::process::id() && w.bounds.contains(x, y)) {
        let Some(app) = app(window) else { continue };
        if app.activationPolicy() != objc2_app_kit::NSApplicationActivationPolicy::Regular { continue; }
        let target = target(&app, window.wid);
        if ignored(&target) { continue; }
        if let Some(identity) = target.exe {
            let name = app.localizedName().map(|s| s.to_string()).unwrap_or_else(|| identity.clone());
            return Some(Picked::App { identity, name });
        }
    }
    let frames: Vec<_> = NSScreen::screens(mtm).iter().map(|screen| rect(screen.frame())).collect();
    let primary = frames.first()?.h;
    let screens: Vec<_> = frames.into_iter().map(|r| r.quartz(primary)).collect();
    let owner = |w: &Window| app(w).map(|app| app.bundleIdentifier().map(|id| id.to_string()).unwrap_or_default());
    // 引擎在另一个进程里，正在播放的特效也点得穿
    let engine = crate::instance::engine_pid();
    let windows: Vec<_> = windows.iter().filter(|w| w.layer < 1000 || Some(w.pid) != engine).cloned().collect();
    matches!(helpers::spot(&windows, &screens, x, y, owner), Spot::Desktop(_)).then_some(Picked::Desktop)
}
/// 重新查询窗口：这一点现在是不是访达（`finder`）露出来的桌面。在工作线程调用。
pub fn on_desktop(finder: u32, x: f64, y: f64, screens: &[Rect]) -> bool {
    let owner = |w: &Window| {
        NSRunningApplication::runningApplicationWithProcessIdentifier(w.pid as i32)
            .map(|app| app.bundleIdentifier().map(|id| id.to_string()).unwrap_or_default())
    };
    matches!(helpers::spot(&list(), screens, x, y, owner), Spot::Desktop(w) if w.pid == finder)
}
pub fn screens() -> Vec<Rect> {
    SNAPSHOT.with(|s| s.borrow().screens.clone())
}
/// 从空闲恢复时调用：快照可能已过期，下一拍立即重新查询。
pub fn invalidate() {
    SNAPSHOT.with(|slot| {
        if let Ok(mut snapshot) = slot.try_borrow_mut() {
            snapshot.next_query = None;
        }
    });
}

pub fn refresh(screens: &[Rect]) {
    SNAPSHOT.with(|slot| {
        let mut snapshot = slot.borrow_mut();
        if snapshot.screens != screens {
            snapshot.screens = screens.to_vec();
        }
        // 空闲时不查询窗口列表；下一次输入唤醒后立即刷新（见 invalidate）。
        if !crate::app::awake() && snapshot.pending.is_none() {
            return;
        }
        let received = snapshot.pending.as_ref().map(|rx| rx.try_recv());
        let now = Instant::now();
        if matches!(received, None | Some(Err(mpsc::TryRecvError::Empty)))
            && snapshot.next_query.is_some_and(|next| now < next)
        {
            return;
        }
        if let Some(Ok(rows)) = received {
            snapshot.rows = rows;
            snapshot.pending = None;
            let mut apps = HashMap::new();
            snapshot.targets = snapshot
                .rows
                .iter()
                .filter_map(|w| {
                    let app = apps.entry(w.pid).or_insert_with(|| {
                        NSRunningApplication::runningApplicationWithProcessIdentifier(w.pid as i32)
                    });
                    app.as_ref().map(|app| ((w.pid, w.wid), target(app, w.wid)))
                })
                .collect();
            let Snapshot {
                targets, titles, ..
            } = &mut *snapshot;
            titles.retain(|key, _| targets.contains_key(key));
        } else if matches!(received, Some(Err(mpsc::TryRecvError::Disconnected))) {
            snapshot.pending = None;
        }
        snapshot.front = NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .map(|app| {
                let wid = snapshot
                    .rows
                    .iter()
                    .find(|w| w.pid == app.processIdentifier() as u32 && w.layer == 0)
                    .map(|w| w.wid)
                    .unwrap_or(0);
                target(&app, wid)
            });
        snapshot.fullscreen = snapshot
            .front
            .as_ref()
            .and_then(|app| {
                snapshot
                    .rows
                    .iter()
                    .find(|w| w.layer == 0 && w.pid == app.pid)
            })
            .is_some_and(|w| {
                screens
                    .iter()
                    .any(|screen| helpers::covers(w.bounds, *screen))
            });
        if snapshot.pending.is_none() && snapshot.next_query.is_none_or(|next| now >= next) {
            snapshot.next_query = Some(now + Duration::from_millis(250));
            let (tx, rx) = mpsc::sync_channel(1);
            snapshot.pending = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(list());
            });
        }
    });
}
pub fn at(x: i32, y: i32) -> Target {
    let start = Instant::now();
    SNAPSHOT.with(|slot| {
        let mut snapshot = slot.borrow_mut();
        // 菜单栏、Dock 等壳窗口常在非零层；先识别这些遮挡，避免透过去捕获底下应用。
        let shell = snapshot
            .rows
            .iter()
            .take_while(|w| w.layer != 0 || !w.bounds.contains(x as f64, y as f64))
            .find(|w| {
                w.bounds.contains(x as f64, y as f64)
                    && w.layer < 1000 // 穿透式轨迹窗不能遮住后续手势目标。
                    // Dock 有一扇铺满整屏的透明窗（真机 layer=20），不能当成遮挡，否则整屏都被忽略。
                    && !covers_screen(&w.bounds, &snapshot.screens)
                    && snapshot.targets.get(&(w.pid, w.wid)).is_some_and(ignored)
            });
        let desktop = || {
            let owner = |w: &Window| snapshot.targets.get(&(w.pid, w.wid)).map(|t| t.class.clone());
            let (pid, wid) = match helpers::spot(&snapshot.rows, &snapshot.screens, x as f64, y as f64, owner) {
                Spot::Desktop(w) => (w.pid, w.wid),
                Spot::MenuBar => return None,
                Spot::Unknown => (0, 0), // 放行，见 `ignored`
            };
            Some(Target { wid, pid, exe: None, is_desktop: true, class: "com.apple.finder".into(), keep_focus: false })
        };
        let row = shell.or_else(|| helpers::hit_test(&snapshot.rows, x as f64, y as f64));
        let target = row
            .and_then(|w| snapshot.targets.get(&(w.pid, w.wid)))
            .cloned()
            .or_else(|| DESKTOP.with(Cell::get).then(desktop).flatten())
            .or_else(|| snapshot.front.clone())
            .unwrap_or(Target {
                pid: 0,
                wid: 0,
                exe: None,
                class: String::new(),
                is_desktop: false,
                keep_focus: false,
            });
        let elapsed = start.elapsed();
        if elapsed.as_micros() > 2000 && !snapshot.warned_slow {
            snapshot.warned_slow = true;
            crate::log!(
                "target_at 超过 2ms（仅报告一次）: {}us",
                elapsed.as_micros()
            );
        }
        crate::selftest::resolved_target(&target.class);
        target
    })
}
pub fn fullscreen_target() -> Option<Target> {
    SNAPSHOT.with(|s| {
        let snapshot = s.borrow();
        if snapshot.fullscreen { snapshot.front.clone() } else { None }
    })
}
pub fn window(target: &Target) -> Option<Window> {
    SNAPSHOT.with(|s| {
        s.borrow()
            .rows
            .iter()
            .find(|w| w.pid == target.pid && w.wid == target.wid)
            .cloned()
    })
}
/// tap 中只返回已有 AX 标题；变量实际引用时由动作工作线程刷新。
pub fn title(wid: usize) -> String {
    SNAPSHOT.with(|s| {
        s.borrow()
            .titles
            .iter()
            .find(|((_, id), _)| *id == wid)
            .map(|(_, text)| text.clone())
            .unwrap_or_default()
    })
}
pub fn remember_title(target: &Target, title: String) {
    SNAPSHOT.with(|s| {
        s.borrow_mut()
            .titles
            .insert((target.pid, target.wid), title);
    });
}

/// 窗口是否几乎铺满它所在的某块屏幕（≥90% 宽和高）。
fn covers_screen(bounds: &Rect, screens: &[Rect]) -> bool {
    screens.iter().any(|screen| {
        bounds.x <= screen.x + 1.0
            && bounds.y <= screen.y + 1.0
            && bounds.w >= screen.w * 0.9
            && bounds.h >= screen.h * 0.9
    })
}

#[cfg(test)]
mod shell_tests {
    use super::*;

    #[test]
    fn full_screen_shell_window_is_not_an_occluder() {
        let screen = Rect { x: 0.0, y: 0.0, w: 2560.0, h: 1440.0 };
        assert!(covers_screen(&Rect { x: 0.0, y: 0.0, w: 2560.0, h: 1440.0 }, &[screen]));
        // 菜单栏、Dock 条只占一部分，仍算遮挡
        assert!(!covers_screen(&Rect { x: 0.0, y: 0.0, w: 2560.0, h: 30.0 }, &[screen]));
        assert!(!covers_screen(&Rect { x: 600.0, y: 1360.0, w: 1300.0, h: 80.0 }, &[screen]));
    }

    /// 一份快照：`rows` 从前到后，(所属程序, 层, 位置大小)。没有所属程序的是 Window Server；"self" 是本程序；"gone" 是查不到进程的程序。
    /// 进程号取行号加一；访达在前台以外，前台程序是 Chrome。
    fn snapshot(rows: &[(Option<&str>, i32, [f64; 4])], screens: &[Rect]) {
        let mut targets = HashMap::new();
        let rows = rows.iter().enumerate().map(|(i, &(owner, layer, [x, y, w, h]))| {
            let pid = if owner == Some("self") { std::process::id() } else { i as u32 + 1 };
            if let Some(class) = owner.filter(|o| *o != "gone") {
                targets.insert((pid, i), Target { wid: i, pid, exe: Some(class.into()), is_desktop: false, class: class.into(), keep_focus: false });
            }
            Window { pid, wid: i, layer, server: owner.is_none(), bounds: Rect { x, y, w, h } }
        }).collect();
        let front = Target { wid: 900, pid: 900, exe: Some("com.google.Chrome".into()), is_desktop: false, class: "com.google.Chrome".into(), keep_focus: false };
        SNAPSHOT.with(|s| *s.borrow_mut() = Snapshot { rows, targets, front: Some(front), screens: screens.to_vec(), ..Default::default() });
    }
    const MAIN: Rect = Rect { x: 0.0, y: 0.0, w: 1920.0, h: 1080.0 };
    const FULL: [f64; 4] = [0.0, 0.0, 1920.0, 1080.0];
    /// macOS 27 真机快照（1920×1080 单屏），“点按墙纸以显示桌面”之后：18 层是 WindowManager 多出来的一层，
    /// 普通窗口移到屏幕边上，横条盖在访达的桌面上面。
    const SHOWN: &[(Option<&str>, i32, [f64; 4])] = &[
        (None, 24, [0.0, 0.0, 1920.0, 30.0]),
        (Some("com.apple.dock"), 20, FULL),
        (Some("com.apple.WindowManager"), 18, FULL),
        (Some("com.apple.finder"), 0, [500.0, 1068.0, 920.0, 464.0]),
        (Some("com.apple.notificationcenterui"), -2147483601, [8.0, 243.0, 180.0, 180.0]),
        (None, -2147483602, [0.0, 0.0, 1920.0, 91.0]),
        (Some("com.apple.finder"), -2147483603, FULL),
        (Some("com.apple.WindowManager"), -2147483624, FULL),
        (None, -2147483626, FULL),
    ];

    #[test]
    fn selection_keeps_widgets_but_desktop_hit_testing_still_sees_finder() {
        snapshot(SHOWN, &[MAIN]);
        let layers = SNAPSHOT.with(|s| s.borrow().rows.iter().filter(|w| seen(w)).map(|w| w.layer).collect::<Vec<_>>());
        assert_eq!(layers, [24, 20, 18, 0, -2147483601]);
        set_desktop(true);
        assert!(at(800, 500).is_desktop);
    }

    /// 没配“桌面”作用域时，桌面照旧按前台程序处理；配了才算桌面，目标是访达的桌面窗口。小组件始终放行。
    #[test]
    fn desktop_counts_only_when_configured() {
        snapshot(SHOWN, &[MAIN]);
        for on in [false, true] {
            set_desktop(on);
            for (x, y) in [(800, 500), (300, 60)] {
                let t = at(x, y);
                assert_eq!((t.pid, t.wid, t.is_desktop), if on { (7, 6, true) } else { (900, 900, false) }, "{on} {x},{y}");
            }
            assert_eq!(at(300, 5).class, "com.google.Chrome"); // 菜单栏属于前台程序
            assert_eq!((at(600, 1075).wid, at(600, 1075).is_desktop), (3, false)); // 边上露出的访达窗口
            assert!(ignored(&at(20, 300)));
        }
    }

    /// 桌面上面有认不出的窗口，或找不到访达的桌面窗口：放行，不当成桌面，也不转给前台程序。
    #[test]
    fn unclear_desktop_is_left_alone() {
        set_desktop(true);
        let app = Some("com.example.overlay");
        let covered = |top| {
            let mut rows = SHOWN.to_vec();
            rows.insert(0, top);
            snapshot(&rows, &[MAIN]);
            at(800, 500)
        };
        let part = [700.0, 400.0, 300.0, 300.0];
        let gone = Some("gone");
        for top in [(app, 3, FULL), (app, 3, part), (app, 1000, part), (app, -1, part), (gone, 1000, part), (gone, -1, part), (gone, 24, part)] {
            assert!(ignored(&covered(top)), "{top:?}");
        }
        // 自家的轨迹窗和系统光标点得穿
        for top in [(Some("self"), 1000, FULL), (None, 2147483630, [790.0, 490.0, 28.0, 28.0])] {
            assert!(covered(top).is_desktop && !ignored(&covered(top)), "{top:?}");
        }
        // 访达重启，只剩墙纸；快照还没读到
        for rows in [&SHOWN[7..], &[]] {
            snapshot(rows, &[MAIN]);
            assert!(ignored(&at(800, 500)));
        }
        // 左边更大的屏幕上，和主屏差不多大的浮窗不算铺满
        let left = Rect { x: -2560.0, y: 0.0, w: 2560.0, h: 1440.0 };
        snapshot(&[(app, 3, [-2500.0, 0.0, 1800.0, 1000.0]), (Some("com.apple.finder"), -2147483603, [left.x, left.y, left.w, left.h])], &[MAIN, left]);
        assert!(ignored(&at(-1500, 500)));
        assert!(at(-300, 500).is_desktop);
    }
}
