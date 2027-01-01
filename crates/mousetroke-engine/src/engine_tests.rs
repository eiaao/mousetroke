//! 引擎状态机测试：假绘制面 + 假宿主，记录补发/执行/画线，不碰真实输入。

use std::cell::RefCell;
use std::rc::Rc;

use mousetroke_core::edge::{LEFT_BOTTOM, TOP};
use mousetroke_core::gradient::{Gradient, Palette};
use mousetroke_core::schema::{Action, AppMatch, Binding, Config, FullscreenPolicy, MouseButton as B, PatternKey, Scope, ScopeKind, Step};

use super::*;
use mousetroke_core::panel::{Area, Panel, Row};

#[derive(Default)]
struct Log {
    replays: Vec<(B, bool)>,
    executed: Vec<String>,
    /// 每次执行时的目标窗口类和起笔点。
    starts: Vec<(String, String, String)>,
    /// 每次执行时目标的 keep_focus。
    keep_focus: Vec<bool>,
    /// release_then_execute 补发的抬起。
    releases: Vec<B>,
    lines: usize,
    finishes: usize,
    fades: usize,
    label_clears: usize,
    labels: Vec<String>,
    /// 屏幕上此刻的标签：结束轨迹（清除或淡出）会把标签一起清掉，和真实覆盖层一样。
    shown: Option<String>,
    /// 最近一次画音量的位置。
    volume_at: Option<(i32, i32)>,
    /// 音量彩蛋的动画放了几次、放的是哪个数字。
    eggs: Vec<String>,
    /// 每次传给绘制面的光晕开关。
    glows: Vec<bool>,
    /// 每次传给绘制面的渐变：起点颜色，以及画的过程中会不会换色。
    gradients: Vec<(Option<[u8; 3]>, bool)>,
    /// 每次传给绘制面的提示字号、背景和描边开关。
    label_styles: Vec<String>,
    /// 画的过程中给已有轨迹换的颜色。
    recolors: Vec<(String, bool)>,
    samples: Vec<Vec<i32>>,
    effects: Vec<(mousetroke_core::presets::native::FunEffect, i32, i32)>,
    /// 交给宿主执行的全部动作，及每次执行时目标的 exe。
    actions: Vec<Action>,
    targets: Vec<Option<String>>,
    /// 屏幕上此刻的手势列表面板，及显示/重画次数。
    panel: Option<Panel>,
    panel_draws: usize,
}

type Shared = Rc<RefCell<Log>>;

struct FakeCanvas(Shared);

impl Canvas for FakeCanvas {
    fn set_color(&mut self, _: &str) {}
    fn recolor(&mut self, color: &str, gradient: bool) {
        self.0.borrow_mut().recolors.push((color.into(), gradient));
    }
    fn set_gradient(&mut self, palette: Option<Box<Palette>>, recolors: bool) {
        self.0.borrow_mut().gradients.push((palette.map(|p| p[0]), recolors));
    }
    fn set_width(&mut self, _: f64) {}
    fn set_glow(&mut self, on: bool) {
        self.0.borrow_mut().glows.push(on);
    }
    fn set_label_font_size(&mut self, size: u32) {
        self.0.borrow_mut().label_styles.push(size.to_string());
    }
    fn set_label_background(&mut self, color: &str, outline: bool) {
        self.0.borrow_mut().label_styles.push(format!("{color} {outline}"));
    }
    fn start_session(&mut self, _: i32, _: i32) {}
    fn line_to(&mut self, _: i32, _: i32) {
        self.0.borrow_mut().lines += 1;
    }
    fn finish(&mut self) {
        let mut l = self.0.borrow_mut();
        l.finishes += 1;
        l.shown = None;
    }
    fn fade_out(&mut self) {
        let mut l = self.0.borrow_mut();
        l.fades += 1;
        l.shown = None;
    }
    fn tick_fade(&mut self) {}
    fn draw_label(&mut self, text: &str, _: i32, _: i32, _: &str) {
        let mut l = self.0.borrow_mut();
        l.labels.push(text.into());
        l.shown = Some(text.into());
    }
    fn draw_volume(&mut self, level: i32, x: i32, y: i32) {
        let mut l = self.0.borrow_mut();
        l.shown = Some(format!("{level}%"));
        l.volume_at = Some((x, y));
    }
    fn end_volume(&mut self) {
        let mut l = self.0.borrow_mut();
        let last = l.shown.take().unwrap();
        l.eggs.push(last);
    }
    fn clear_label(&mut self) {
        let mut l = self.0.borrow_mut();
        l.label_clears += 1;
        l.shown = None;
    }
    fn virtual_rect(&self) -> (i32, i32, i32, i32) {
        (0, 0, 1920, 1080)
    }
}

/// 鼠标下的窗口：(类名, exe)。
type Under = Rc<RefCell<(String, Option<String>)>>;

struct FakeHost {
    log: Shared,
    under: Under,
    fullscreen: Rc<RefCell<Option<Target>>>,
    screens: Vec<edge::ScreenRect>,
    mods: Rc<RefCell<Vec<u16>>>,
    /// 按 Mac 的规则换桌面目标；默认关闭，与 Windows、Linux 相同。
    retarget: Rc<std::cell::Cell<bool>>,
}

impl Host for FakeHost {
    fn retarget_desktop_on_edge_press(&self) -> bool {
        self.retarget.get()
    }
    fn held_modifiers(&self) -> Vec<u16> {
        self.mods.borrow().clone()
    }
    fn release_held_modifiers(&self) -> Vec<u16> {
        std::mem::take(&mut *self.mods.borrow_mut())
    }
    fn play_effect(&self, effect: mousetroke_core::presets::native::FunEffect, x: i32, y: i32) {
        self.log.borrow_mut().effects.push((effect, x, y));
    }
    fn screens(&self) -> Vec<edge::ScreenRect> {
        self.screens.clone()
    }
    fn target_at(&self, _: i32, _: i32) -> Target {
        let (class, exe) = self.under.borrow().clone();
        let is_desktop = ["Progman", "UnclearDesktop"].contains(&class.as_str());
        Target { wid: 0, pid: 0, exe, is_desktop, class, keep_focus: false }
    }
    fn ignore_target(&self, target: &Target) -> bool {
        // 假宿主按 Windows 用例标记需要放行的窗口；平台判定留在宿主。
        ["Shell_TrayWnd", "NotifyIconOverflowWindow", "TopLevelWindowForOverflowXamlIsland", "#32768", "UnclearDesktop"].contains(&target.class.as_str())
    }
    fn is_settings_target(&self, target: &Target) -> bool {
        target.exe.as_deref().is_some_and(|e| matcher::file_name(e).eq_ignore_ascii_case("mousetroke-settings.exe"))
    }
    fn window_title(&self, _: usize) -> String {
        String::new()
    }
    fn cursor_pos(&self) -> (i32, i32) {
        (960, 540)
    }
    fn system_langs(&self) -> Vec<String> {
        Vec::new()
    }
    fn refresh_texts(&self) {}
    fn fullscreen_target(&self) -> Option<Target> {
        self.fullscreen.borrow().clone()
    }
    fn foreground_target(&self) -> Option<Target> {
        // 前台窗口和光标下的窗口用同一个假目标
        Some(self.target_at(0, 0))
    }
    fn replay(&self, btn: B, click: bool) {
        self.log.borrow_mut().replays.push((btn, click));
    }
    fn execute(&self, action: Action, target: Option<Target>, vars: Vars, _: (i32, i32)) {
        let var = |name: &str| vars.get(name).cloned().unwrap_or_default();
        self.log.borrow_mut().starts.push((target.as_ref().map(|t| t.class.clone()).unwrap_or_default(), var("MS_MOUSE_X"), var("MS_MOUSE_Y")));
        self.log.borrow_mut().actions.push(action.clone());
        self.log.borrow_mut().targets.push(target.as_ref().and_then(|t| t.exe.clone()));
        if let Action::Shell { script } = action {
            self.log.borrow_mut().executed.push(script);
            self.log.borrow_mut().keep_focus.push(target.is_some_and(|t| t.keep_focus));
        }
    }
    fn release_then_execute(&self, action: Option<Action>, target: Option<Target>, vars: Vars, pos: (i32, i32), btn: B) {
        self.log.borrow_mut().releases.push(btn);
        if let Some(action) = action {
            self.execute(action, target, vars, pos);
        }
    }
    fn volume_bar_hidden_at(&self, x: i32, _: i32) -> bool {
        x >= 1920 // 主屏右边是副屏
    }
    fn label_anchor(&self, x: i32, _: i32) -> (i32, i32) {
        (if x >= 1920 { 2880 } else { 960 }, 864)
    }
    fn panel_area(&self, _: i32, _: i32) -> Area {
        Area { work: (0, 0, 1920, 1080), unit: 1., scale: 1. }
    }
    fn show_panel(&self, panel: &Panel) {
        let mut l = self.log.borrow_mut();
        l.panel = Some(panel.clone());
        l.panel_draws += 1;
    }
    fn hide_panel(&self) {
        self.log.borrow_mut().panel = None;
    }
    fn new_canvas(&self, _: &str, _: f64) -> Option<Box<dyn Canvas>> {
        Some(Box::new(FakeCanvas(self.log.clone())))
    }
    fn shape_sample(&self, encoded: Vec<i32>) {
        self.log.borrow_mut().samples.push(encoded);
    }
    fn local_now(&self) -> Option<mousetroke_core::action_datetime::LocalDateTime> {
        Some(mousetroke_core::action_datetime::LocalDateTime { year: 2026, month: 11, day: 8, hour: 21, minute: 5, second: 0 })
    }
}

fn bind(name: &str, pattern: Vec<Step>) -> Binding {
    Binding {
        id: name.into(),
        name: name.into(),
        name_key: None,
        gesture: None,
        pattern,
        action: Action::Shell { script: name.into() },
        execute_on_match: false,
        hide_label: false,
        secured: false,
        draft: false,
        added_at: None,
        disabled: false,
    }
}

fn press(k: PatternKey) -> Step {
    Step::Press { key: k }
}
const RIGHT: Step = Step::Press { key: PatternKey::Mouse(B::Right) };
fn trace(points: &[i32]) -> Step {
    Step::Trace { points: points.to_vec() }
}
const DOWN: [i32; 4] = [0, 0, 0, 50];
const DOWN_RIGHT: [i32; 6] = [0, 0, 0, 50, 50, 50];

/// 测试配置（接近旧格式默认的几类手势）。
fn config(with_edge_combo: bool) -> Config {
    let mut bindings = vec![
        bind("down", vec![RIGHT, trace(&DOWN)]),
        bind("next_tab", vec![RIGHT, press(PatternKey::Wheel(1))]),
        bind("vol_up", vec![Step::Edge { edge: TOP }, press(PatternKey::Wheel(-1))]),
        bind("start", vec![Step::Edge { edge: LEFT_BOTTOM }]),
    ];
    if with_edge_combo {
        // 旧格式「系统设置」：上边 + 右键 + ↓ + 左键
        bindings.push(bind(
            "settings",
            vec![Step::Edge { edge: TOP }, RIGHT, trace(&DOWN), press(PatternKey::Mouse(B::Left))],
        ));
    }
    let mut cfg = Config::default();
    cfg.settings.language = "zh-CN".into(); // 语言相关的断言不依赖系统设置
    cfg.settings.drag_timeout_ms = 60;
    cfg.scopes = vec![Scope {
        id: "global".into(),
        name: "所有程序".into(),
        name_key: None,
        kind: ScopeKind::Global,
        app: None,
        special: None, members: Vec::new(), icon: None,
        inherit_global: true,
        fullscreen_policy: Default::default(),
        disabled: false,
        disabled_buttons: Vec::new(),
        order: None,
        bindings,
    }];
    cfg
}

/// 当前语言是进程全局，而每个引擎在 apply_config 时都会 set_lang：
/// T 在整个生命周期里持有这把锁，引擎测试因此串行，语言断言不会被并行测试改掉。
static LANG_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct T {
    e: Engine,
    log: Shared,
    under: Under,
    fullscreen: Rc<RefCell<Option<Target>>>,
    mods: Rc<RefCell<Vec<u16>>>,
    retarget: Rc<std::cell::Cell<bool>>,
    pos: (i32, i32),
    _lang: std::sync::MutexGuard<'static, ()>,
}

impl T {
    /// 直接设置当前语言（绕过 apply_config 的解析，测试专用）。
    fn set_lang(&self, l: mousetroke_core::i18n::Lang) {
        mousetroke_core::i18n::set_lang(l);
    }

    fn new(with_edge_combo: bool) -> Self {
        Self::with_config(config(with_edge_combo))
    }

    fn with_config(cfg: Config) -> Self {
        Self::with_samples(cfg, false)
    }

    fn with_samples(cfg: Config, shape_samples: bool) -> Self {
        Self::build(cfg, shape_samples, Vec::new())
    }

    /// 多显示器布局（x, y, w, h）。
    fn with_screens(cfg: Config, screens: Vec<edge::ScreenRect>) -> Self {
        Self::build(cfg, false, screens)
    }

    fn build(cfg: Config, shape_samples: bool, screens: Vec<edge::ScreenRect>) -> Self {
        // 某个测试失败导致锁中毒时照样拿锁，别把后面的测试连带弄红
        let lang = LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let log = Shared::default();
        let under: Under = Rc::new(RefCell::new(("Chrome_WidgetWin_1".into(), Some(r"C:\app\chrome.exe".into()))));
        let fullscreen = Rc::new(RefCell::new(None));
        let mods = Rc::new(RefCell::new(Vec::new()));
        let retarget = Rc::new(std::cell::Cell::new(false));
        let host = FakeHost { log: log.clone(), under: under.clone(), fullscreen: fullscreen.clone(), screens, mods: mods.clone(), retarget: retarget.clone() };
        let e = Engine::with_parts(cfg, None, Box::new(FakeCanvas(log.clone())), Box::new(host), shape_samples);
        Self { e, log, under, fullscreen, mods, retarget, pos: (960, 540), _lang: lang }
    }
    fn under(&self, class: &str, exe: Option<&str>) {
        *self.under.borrow_mut() = (class.into(), exe.map(Into::into));
    }
    fn fullscreen(&self, exe: Option<&str>) {
        *self.fullscreen.borrow_mut() = Some(Target { wid: 1, pid: 1, exe: exe.map(Into::into), is_desktop: false, class: String::new(), keep_focus: false });
    }
    fn down(&mut self, btn: B) -> Verdict {
        let (x, y) = self.pos;
        self.e.handle(InputEvent::MouseDown { btn, x, y })
    }
    fn up(&mut self, btn: B) -> Verdict {
        let (x, y) = self.pos;
        self.e.handle(InputEvent::MouseUp { btn, x, y })
    }
    fn to(&mut self, x: i32, y: i32) -> Verdict {
        self.pos = (x, y);
        self.e.handle(InputEvent::MouseMove { x, y })
    }
    /// 每 10px 一个移动事件，平滑地拖到 (x, y)。
    fn drag(&mut self, x: i32, y: i32) {
        let (x0, y0) = self.pos;
        let n = ((x - x0).abs().max((y - y0).abs()) / 10).max(1);
        for i in 1..=n {
            self.to(x0 + (x - x0) * i / n, y0 + (y - y0) * i / n);
        }
    }
    fn wheel(&mut self, d: i32) -> Verdict {
        self.e.handle(InputEvent::Wheel(d))
    }
    /// 到达边/角并驻留，触发边缘检测。
    fn dwell(&mut self, x: i32, y: i32) {
        self.to(x, y);
        std::thread::sleep(EDGE_DWELL + Duration::from_millis(10));
        self.to(x, y);
    }
    fn executed(&self) -> Vec<String> {
        self.log.borrow().executed.clone()
    }
    fn replays(&self) -> Vec<(B, bool)> {
        self.log.borrow().replays.clone()
    }
    fn releases(&self) -> Vec<B> {
        self.log.borrow().releases.clone()
    }
    fn key(&mut self, vk: u16) -> Verdict {
        self.e.handle(InputEvent::KeyDown(vk))
    }
    fn key_up(&mut self, vk: u16) -> Verdict {
        self.e.handle(InputEvent::KeyUp(vk))
    }
    /// 按下并抬起一个键，返回两次裁决。
    fn tap(&mut self, vk: u16) -> (Verdict, Verdict) {
        (self.key(vk), self.key_up(vk))
    }
    fn lines(&self) -> usize {
        self.log.borrow().lines
    }
    /// 每次反向移动形成一段，按键和沿边摩擦共用。
    fn zigzag(&mut self, segments: usize) {
        let (x, y) = self.pos;
        for i in 0..segments {
            self.to(if i % 2 == 0 { x + 120 } else { x }, y);
        }
    }
    fn draw_path(&mut self, path: &[(i32, i32)]) {
        self.to(path[0].0, path[0].1);
        assert_eq!(self.down(B::Right), Verdict::Swallow);
        for &(x, y) in &path[1..] {
            self.to(x, y);
        }
    }
}

fn fullscreen_config(policy: FullscreenPolicy) -> Config {
    let mut cfg = config(false);
    let mut app = cfg.scopes[0].clone();
    app.id = "chrome".into();
    app.kind = ScopeKind::App;
    app.app = Some(AppMatch::new("chrome.exe"));
    app.fullscreen_policy = policy;
    app.bindings.clear(); // 程序只设置例外，动作继承通用手势。
    cfg.scopes.push(app);
    cfg
}

#[test]
fn fullscreen_blocks_and_allows_button() {
    for allow in [false, true] {
        let mut t = T::with_config(fullscreen_config(if allow { FullscreenPolicy::Allow } else { FullscreenPolicy::Inherit }));
        t.fullscreen(Some("chrome.exe"));
        assert_eq!(t.down(B::Right), if allow { Verdict::Swallow } else { Verdict::Pass });
        t.drag(960, 740);
        t.up(B::Right);
        assert_eq!(t.executed(), if allow { vec!["down"] } else { vec![] });
        // 非全屏时无需例外。
        *t.fullscreen.borrow_mut() = None;
        t.to(960, 540);
        assert_eq!(t.down(B::Right), Verdict::Swallow);
        t.drag(960, 740);
        t.up(B::Right);
        assert_eq!(t.executed().last().map(String::as_str), Some("down"));
    }
}

#[test]
fn fullscreen_blocks_and_allows_edge() {
    for allow in [false, true] {
        for stationary in [false, true] {
            let mut t = T::with_config(fullscreen_config(if allow { FullscreenPolicy::Allow } else { FullscreenPolicy::Inherit }));
            t.fullscreen(Some("chrome.exe"));
            t.to(0, 1079);
            t.e.edge_pending.as_mut().unwrap().1 -= EDGE_DWELL;
            if stationary { t.e.settle_edges(0, 1079); } else { t.to(0, 1079); }
            assert_eq!(t.executed(), if allow { vec!["start"] } else { vec![] });
        }
    }
}

#[test]
fn fullscreen_uses_foreground_identity() {
    let mut t = T::with_config(fullscreen_config(FullscreenPolicy::Allow));
    t.fullscreen(Some("game.exe"));
    assert_eq!(t.down(B::Right), Verdict::Pass);
    t.fullscreen(None);
    assert_eq!(t.down(B::Right), Verdict::Pass);
    t.e.cfg.settings.pause_on_fullscreen = false;
    assert_eq!(t.down(B::Right), Verdict::Swallow);
}

#[test]
fn fullscreen_allow_keeps_manual_pause() {
    let mut t = T::with_config(fullscreen_config(FullscreenPolicy::Allow));
    t.fullscreen(Some("chrome.exe"));
    t.e.set_paused(true);
    assert_eq!(t.down(B::Right), Verdict::Pass);
    t.dwell(0, 1079);
    assert!(t.executed().is_empty());
    t.e.set_paused(false);
    t.e.cfg.scopes[1].disabled = true;
    assert_eq!(t.down(B::Right), Verdict::Pass);
}

/// 与 core 的 G 样本相同：逆时针 C 弧线，向上回钩，再向左收笔。
fn g_path(count: usize, noise: bool) -> Vec<(i32, i32)> {
    use std::f64::consts::PI;
    let arc = |t: f64| {
        let a = PI / 4.0 + 1.5 * PI * t;
        (a.cos(), -a.sin())
    };
    let lerp = |a: (f64, f64), b: (f64, f64), t: f64| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
    (0..=count).map(|i| {
        let t = i as f64 / count as f64;
        let (x, y) = if t < 0.78 { arc(t / 0.78) }
            else if t < 0.89 { lerp(arc(1.0), (0.82, 0.0), (t - 0.78) / 0.11) }
            else { lerp((0.82, 0.0), (0.05, 0.0), (t - 0.89) / 0.11) };
        let (jx, jy) = if noise { ((i as f64 * 1.73).sin() * 3.0, (i as f64 * 2.91).sin() * 3.0) } else { (0.0, 0.0) };
        ((960.0 + x * 160.0 + jx).round() as i32, (540.0 + y * 160.0 + jy).round() as i32)
    }).collect()
}

fn shape_step(path: &[(i32, i32)]) -> Step {
    let raw = path.iter().map(|&(x, y)| (x as f64, y as f64)).collect::<Vec<_>>();
    Step::shape_from_samples(&[raw]).unwrap()
}

fn shape_config() -> Config {
    let mut cfg = config(false);
    cfg.scopes[0].bindings.extend([
        bind("G", vec![RIGHT, shape_step(&g_path(160, false))]),
        bind("close", vec![RIGHT, trace(&DOWN_RIGHT)]),
    ]);
    cfg
}

/// 从左侧起笔、顺时针画的椭圆。
fn oval_path(w: i32, h: i32) -> Vec<(i32, i32)> {
    (0..=80).map(|i| {
        let a = std::f64::consts::PI + i as f64 / 80.0 * std::f64::consts::TAU;
        (900 + (w as f64 / 2.0 * a.cos()) as i32, 500 + (h as f64 / 2.0 * a.sin()) as i32)
    }).collect()
}

/// 圈一行字是扁圈，按折线会认成 →←：录过圈就认作圈，没录过保持原样。
#[test]
fn flat_circle_wins_over_right_left() {
    let right_left = bind("delete", vec![RIGHT, trace(&[0, 0, 50, 0, 0, 0])]);
    for recorded in [false, true] {
        let mut cfg = config(false);
        cfg.scopes[0].bindings = vec![right_left.clone()];
        if recorded {
            cfg.scopes[0].bindings.push(bind("circle", vec![RIGHT, shape_step(&oval_path(200, 200))]));
        }
        let mut t = T::with_config(cfg);
        t.draw_path(&oval_path(700, 60));
        t.up(B::Right);
        assert_eq!(t.executed(), [if recorded { "circle" } else { "delete" }]);
        assert_eq!(t.log.borrow().labels.last().map(String::as_str), Some(if recorded { "circle" } else { "delete" }));
        // 真的画 →← 仍是“删除”
        t.to(600, 500);
        t.down(B::Right);
        t.drag(900, 500);
        t.drag(610, 505);
        t.up(B::Right);
        assert_eq!(t.executed().last().unwrap(), "delete");
    }
}

#[test]
fn shape_g_straight_scribble_and_plain_click() {
    let mut t = T::with_config(shape_config());
    t.draw_path(&g_path(80, true));
    assert!(t.executed().is_empty());
    t.up(B::Right);
    assert_eq!(t.executed(), ["G"]);
    assert_eq!(t.log.borrow().labels.last().map(String::as_str), Some("G"));

    t.to(960, 540);
    t.down(B::Right);
    t.drag(960, 740);
    t.drag(1160, 740);
    t.up(B::Right);
    assert_eq!(t.executed(), ["G", "close"]);

    let scribble: Vec<_> = (0..150).map(|i| {
        ((960.0 + (i as f64 * 1.73).sin() * 150.0) as i32, (540.0 + (i as f64 * 2.91).sin() * 150.0) as i32)
    }).collect();
    t.draw_path(&scribble);
    t.up(B::Right);
    assert_eq!(t.executed(), ["G", "close"]);
    assert_eq!(t.log.borrow().labels.last().map(String::as_str), Some("你小子想干嘛！"));
    assert!(t.replays().is_empty());

    t.down(B::Right);
    t.to(t.pos.0 + 1, t.pos.1 + 1);
    t.up(B::Right);
    assert_eq!(t.replays(), [(B::Right, true)]);
    assert_eq!(echo_back(&mut t, true), 1);
    assert_eq!(t.executed(), ["G", "close"]);
}

#[test]
fn shape_execute_on_match_waits_for_release() {
    let mut cfg = shape_config();
    cfg.scopes[0].bindings.iter_mut().find(|b| b.name == "G").unwrap().execute_on_match = true;
    let mut t = T::with_config(cfg);
    t.draw_path(&g_path(160, false));
    t.e.after_input();
    assert!(t.executed().is_empty());
    assert_eq!(t.e.capture.as_ref().unwrap().state, CaptureState::Active);
    assert_eq!(t.log.borrow().labels.last().map(String::as_str), Some("G"));
    t.up(B::Right);
    assert_eq!(t.executed(), ["G"]);
    assert!(t.replays().is_empty());
}

#[test]
fn partial_g_does_not_execute_a_c_shape() {
    let g = g_path(200, false);
    let mut cfg = shape_config();
    let mut c = bind("C", vec![RIGHT, shape_step(&g[..=156])]);
    c.execute_on_match = true;
    cfg.scopes[0].bindings.push(c);
    let mut t = T::with_config(cfg);
    t.draw_path(&g[..=156]);
    t.e.after_input();
    assert_eq!(t.log.borrow().labels.last().map(String::as_str), Some("C"));
    assert!(t.executed().is_empty());
    for &(x, y) in &g[157..] { t.to(x, y); }
    t.up(B::Right);
    assert_eq!(t.executed(), ["G"]);
}

#[test]
fn shape_with_wheel_waits_for_release() {
    let mut cfg = shape_config();
    cfg.scopes[0].bindings.retain(|b| b.name != "G");
    let mut b = bind("G-wheel", vec![RIGHT, shape_step(&g_path(160, false)), press(PatternKey::Wheel(1))]);
    b.execute_on_match = true;
    cfg.scopes[0].bindings.push(b);
    let mut t = T::with_config(cfg);
    t.draw_path(&g_path(80, true));
    assert_eq!(t.wheel(1), Verdict::Swallow);
    assert!(t.executed().is_empty(), "滚轮不能让形状在笔画结束前执行");
    t.up(B::Right);
    assert_eq!(t.executed(), ["G-wheel"]);
}

#[test]
fn app_shape_wheel_precedes_global_straight_wheel() {
    let mut cfg = shape_config();
    cfg.scopes[0].bindings.push(bind("global-wheel", vec![RIGHT, trace(&DOWN_RIGHT), press(PatternKey::Wheel(1))]));
    let mut app = cfg.scopes[0].clone();
    app.kind = ScopeKind::App;
    app.app = Some(mousetroke_core::schema::AppMatch { exe: "chrome.exe".into(), win_class: None, win_title: None, regex: false, order: None });
    app.bindings = vec![bind("app-wheel", vec![RIGHT, shape_step(&[(960, 540), (960, 740), (1160, 740)]), press(PatternKey::Wheel(1))])];
    cfg.scopes.push(app);
    let mut t = T::with_config(cfg);
    t.down(B::Right);
    t.drag(960, 740);
    t.drag(1160, 740);
    assert_eq!(t.wheel(1), Verdict::Swallow);
    assert!(t.executed().is_empty());
    t.up(B::Right);
    assert_eq!(t.executed(), ["app-wheel"]);
}

#[test]
fn shape_capture_still_allows_drag_timeout_and_escape() {
    let mut t = T::with_samples(shape_config(), true);
    t.down(B::Right);
    t.e.capture.as_mut().unwrap().started = Instant::now() - Duration::from_millis(100);
    assert_eq!(t.to(961, 540), Verdict::Pass);
    assert_eq!(t.replays(), [(B::Right, false)]);
    assert_eq!(t.up(B::Right), Verdict::Pass);
    assert!(t.log.borrow().samples.is_empty());
    t.draw_path(&g_path(160, false));
    assert_eq!(t.e.handle(InputEvent::KeyDown(0x1B)), Verdict::Swallow);
    t.up(B::Right);
    assert!(t.executed().is_empty());
    assert_eq!(t.replays(), [(B::Right, false)]);
}

#[test]
fn app_shape_precedes_global_straight_and_allows_fallback() {
    let mut cfg = shape_config();
    let down_right = [(960, 540), (960, 740), (1160, 740)];
    let mut app = cfg.scopes[0].clone();
    app.kind = ScopeKind::App;
    app.app = Some(mousetroke_core::schema::AppMatch { exe: "chrome.exe".into(), win_class: None, win_title: None, regex: false, order: None });
    app.bindings = vec![bind("app-shape", vec![RIGHT, shape_step(&down_right)])];
    cfg.scopes.push(app);
    let mut t = T::with_config(cfg);
    t.to(960, 540);
    t.down(B::Right);
    t.drag(960, 740);
    t.drag(1160, 740);
    t.up(B::Right);
    assert_eq!(t.executed(), ["app-shape"], "应用形状优先于全局精确折线");

    t.e.cfg.scopes[1].bindings[0].pattern[1] = shape_step(&g_path(160, false));
    t.to(960, 540);
    t.down(B::Right);
    t.drag(960, 740);
    t.drag(1160, 740);
    t.up(B::Right);
    assert_eq!(t.executed(), ["app-shape", "close"]);
    t.draw_path(&g_path(80, true));
    t.up(B::Right);
    assert_eq!(t.executed(), ["app-shape", "close", "app-shape"]);
}

#[test]
fn disabled_shape_and_app_gestures_off_are_respected() {
    let mut cfg = shape_config();
    cfg.scopes[0].bindings.iter_mut().find(|b| b.name == "G").unwrap().disabled = true;
    let mut app = cfg.scopes[0].clone();
    app.kind = ScopeKind::App;
    app.app = Some(mousetroke_core::schema::AppMatch { exe: "game.exe".into(), win_class: None, win_title: None, regex: false, order: None });
    app.disabled = true;
    cfg.scopes.push(app);
    let mut t = T::with_config(cfg);
    t.draw_path(&g_path(160, false));
    t.up(B::Right);
    assert!(t.executed().is_empty());
    assert!(t.log.borrow().labels.last().unwrap().starts_with("未识别"));
    t.under("Game", Some(r"C:\game.exe"));
    assert_eq!(t.down(B::Right), Verdict::Pass);
    for (x, y) in g_path(80, true) { t.to(x, y); }
    assert_eq!(t.up(B::Right), Verdict::Pass);
    assert!(t.executed().is_empty());
    assert!(t.replays().is_empty());
}

#[test]
fn shape_edge_button_reset_and_plain_click_fallback() {
    let mut cfg = shape_config();
    cfg.scopes[0].bindings.push(bind("edge-G", vec![Step::Edge { edge: TOP }, RIGHT, shape_step(&g_path(160, false))]));
    let mut t = T::with_config(cfg);
    t.dwell(960, 0);
    // 首次按键之前的边缘轨迹不能混入按下后的形状。
    t.to(961, 0);
    t.down(B::Right);
    assert_eq!(t.e.path, [(961.0, 0.0)]);
    t.up(B::Right);
    assert_eq!(t.replays(), [(B::Right, true)]);

    let g = g_path(160, false);
    t.to(900, 300);
    t.dwell(g[0].0, 0);
    t.down(B::Right);
    let y0 = g[0].1;
    for &(x, y) in &g[1..] { t.to(x, y - y0); }
    assert!(t.executed().is_empty());
    t.up(B::Right);
    assert_eq!(t.executed(), ["edge-G"]);
}

#[test]
fn raw_path_skips_nearby_points_decimates_and_resets() {
    let mut t = T::with_config(shape_config());
    t.down(B::Right);
    let storage = t.e.path.as_ptr();
    t.to(961, 541);
    assert_eq!(t.e.path.len(), 1);
    t.to(962, 540);
    assert_eq!(t.e.path.len(), 2);
    for i in 2..SHAPE_PATH_CAP { t.to(960 + i as i32 * 2, 540); }
    assert_eq!(t.e.path.len(), SHAPE_PATH_CAP);
    let before = t.e.path.clone();
    t.to(960 + SHAPE_PATH_CAP as i32 * 2, 540);
    assert_eq!(t.e.path.len(), SHAPE_PATH_CAP / 2 + 1);
    for (kept, original) in t.e.path.iter().zip(before.iter().step_by(2)) { assert_eq!(kept, original); }
    assert_eq!(t.e.path.as_ptr(), storage);
    t.up(B::Right);
    t.draw_path(&g_path(160, false));
    assert_eq!(t.e.path.first(), Some(&(g_path(160, false)[0].0 as f64, g_path(160, false)[0].1 as f64)));
    assert_eq!(t.e.path.as_ptr(), storage);
    t.up(B::Right);
    assert_eq!(t.executed(), ["G"]);
}

#[test]
fn raw_path_stays_bounded_for_50000_moves_and_finishes() {
    let mut t = T::with_config(shape_config());
    t.down(B::Right);
    let storage = t.e.path.as_ptr();
    for i in 1..=50_000 {
        t.to(960 + i * 3, 540);
        assert!(t.e.path.len() <= SHAPE_PATH_CAP);
        assert_eq!(t.e.path.capacity(), SHAPE_PATH_CAP);
        assert_eq!(t.e.path.as_ptr(), storage);
    }
    for (x, y) in g_path(160, false) { t.to(x + 150_000, y); }
    assert!(t.e.path.len() <= SHAPE_PATH_CAP);
    let start = Instant::now();
    t.up(B::Right);
    assert!(start.elapsed() < Duration::from_millis(100));
    assert!(t.e.capture.is_none());
    assert!(t.replays().is_empty());
}

#[test]
fn shape_samples_switch_logs_once_only_for_strokes() {
    for enabled in [false, true] {
        let mut t = T::with_samples(shape_config(), enabled);
        t.down(B::Right);
        t.to(962, 541);
        t.up(B::Right);
        assert!(t.log.borrow().samples.is_empty());
        t.draw_path(&g_path(160, false));
        assert!(t.log.borrow().samples.is_empty());
        let expected = shape::encode(&shape::normalize(&t.e.path).unwrap());
        t.up(B::Right);
        assert_eq!(t.log.borrow().samples, if enabled { vec![expected] } else { vec![] });
        t.up(B::Right);
        assert_eq!(t.log.borrow().samples.len(), enabled as usize);
        // 未识别的笔画也用于校准，不只记录命中的 G。
        t.to(960, 540);
        t.down(B::Right);
        t.drag(1200, 540);
        t.up(B::Right);
        assert_eq!(t.log.borrow().samples.len(), 2 * enabled as usize);
    }
}

#[test]
#[ignore = "本地 release 校准：满路径与 100 个形状模板的完整释放处理"]
fn shape_finish_timing_100_templates() {
    use mousetroke_core::shape::{self, StrokeKind};
    for (kind, g) in [(StrokeKind::Shape, g_path(160, false)), (StrokeKind::Polyline, vec![(0, 0), (320, 0)])] {
        let normalized = shape::normalize(&g.iter().map(|&(x, y)| (x as f64, y as f64)).collect::<Vec<_>>()).unwrap();
        assert_eq!(shape::classify_normalized_stroke(&normalized), kind);
        let mut cfg = shape_config();
        cfg.scopes[0].bindings = (0..100).map(|i| bind(&format!("shape-{i}"), vec![RIGHT, shape_step(&g)])).collect();
        let mut t = T::with_config(cfg);
        let full_path: Vec<_> = (0..SHAPE_PATH_CAP).map(|i| {
            let position = i as f64 * (g.len() - 1) as f64 / (SHAPE_PATH_CAP - 1) as f64;
            let index = (position as usize).min(g.len() - 2);
            let (a, b, fraction) = (g[index], g[index + 1], position - index as f64);
            (((a.0 as f64 + (b.0 - a.0) as f64 * fraction) * 10.0).round(),
                ((a.1 as f64 + (b.1 - a.1) as f64 * fraction) * 10.0).round())
        }).collect();
        for accepted in [false, true] {
            if accepted {
                let mut b = bind("100-samples", vec![RIGHT, shape_step(&g)]);
                if let Step::Shape { templates } = &mut b.pattern[1] { templates.resize(100, templates[0].clone()); }
                t.e.cfg.scopes[0].bindings = vec![b];
            }
            let mut times = Vec::new();
            for _ in 0..101 {
                // 计时包含归一化、64 点分类与完整释放回调；满路径无重复点，100 个模板均参与评分。
                t.draw_path(&g);
                t.e.path.clone_from(&full_path);
                let start = Instant::now();
                std::hint::black_box(t.up(B::Right));
                times.push(start.elapsed());
            }
            times.sort();
            println!("full-cap path + classification + 100 shape templates ({kind:?}, accepted={accepted}): median {:.3} us, maximum {:.3} us (101 releases)", times[50].as_secs_f64() * 1e6, times[100].as_secs_f64() * 1e6);
            assert!(times[100] < Duration::from_millis(1), "释放回调应远低于 1ms: {:?}", times[100]);
            assert_eq!(t.executed().len(), if accepted { 101 } else { 0 });
        }
    }
}

#[test]
fn every_trigger_is_recorded_for_usage_stats() {
    let mut t = T::new(false);
    let (tx, rx) = std::sync::mpsc::channel();
    t.e.stats = Some(crate::stats::Recorder::from_sender(tx));
    // 画手势
    t.down(B::Right);
    t.drag(960, 700);
    t.up(B::Right);
    // 屏幕边角
    t.to(0, 1079);
    t.e.edge_pending.as_mut().unwrap().1 -= EDGE_DWELL;
    t.e.settle_edges(0, 1079);
    assert_eq!(t.executed(), ["down", "start"]);
    let events: Vec<_> = rx.try_iter().collect();
    assert_eq!(events.iter().map(|e| e.binding.as_str()).collect::<Vec<_>>(), ["down", "start"]);
    let e = &events[0];
    assert_eq!((e.date.as_str(), e.hour, e.app.as_deref()), ("2026-11-08", 21, Some(r"C:\app\chrome.exe")));
    assert_eq!((e.seen.name.as_str(), e.seen.scope.as_str()), ("down", "global"));
    // 识别失败不计
    t.to(960, 540);
    t.down(B::Right);
    t.drag(1160, 540);
    t.up(B::Right);
    assert!(rx.try_iter().next().is_none());
}

#[test]
fn right_gesture_executes_and_swallows() {
    let mut t = T::new(false);
    assert_eq!(t.down(B::Right), Verdict::Swallow);
    t.drag(960, 700);
    assert_eq!(t.up(B::Right), Verdict::Swallow);
    assert_eq!(t.executed(), ["down"]);
    assert!(t.replays().is_empty());
    assert!(t.lines() > 0);
}

#[test]
fn overlong_stroke_cancels_without_replay_and_next_gesture_works() {
    let mut cfg = config(false);
    cfg.scopes[0].bindings.push(bind("close_tab", vec![RIGHT, trace(&DOWN_RIGHT)]));
    let mut t = T::with_samples(cfg, true);
    assert_eq!(t.down(B::Right), Verdict::Swallow);
    t.zigzag(MAX_STROKE_SEGMENTS + 1);
    assert_eq!(t.e.live_label.as_deref(), Some("你小子想干嘛！"));
    let deadline = t.e.label_deadline.unwrap();
    assert!(deadline > Instant::now() + Duration::from_secs(1));
    assert!(deadline <= Instant::now() + Duration::from_millis(1500));
    assert_eq!(t.log.borrow().finishes, 1, "取消应立即清除轨迹");
    assert_eq!(t.log.borrow().fades, 0);
    assert!(t.executed().is_empty());
    let labels = t.log.borrow().labels.clone();
    assert_eq!(t.up(B::Right), Verdict::Swallow);
    assert!(t.e.capture.is_none());
    assert!(t.e.target.is_none());
    assert!(t.executed().is_empty());
    assert!(t.replays().is_empty());
    assert!(t.log.borrow().samples.is_empty(), "取消的笔画不用于校准");
    assert_eq!(t.log.borrow().labels, labels, "释放不应显示未识别");
    assert_eq!(t.e.label_deadline, Some(deadline));
    assert_eq!(t.log.borrow().finishes, 1, "释放不再操作绘制面");
    assert_eq!(t.log.borrow().fades, 0);

    t.to(960, 540);
    assert_eq!(t.down(B::Right), Verdict::Swallow);
    t.drag(960, 700);
    t.drag(1160, 700);
    assert_eq!(t.up(B::Right), Verdict::Swallow);
    assert_eq!(t.executed(), ["close_tab"]);
    assert!(t.replays().is_empty());
}

#[test]
fn overlong_stroke_stops_tracking_drawing_and_live_labels_until_release() {
    let mut t = T::new(false);
    t.down(B::Right);
    t.zigzag(MAX_STROKE_SEGMENTS);
    // 超限的那一段是去噪会删掉的短收笔：必须按原始段数取消。
    t.to(t.pos.0, t.pos.1 + t.e.cfg.settings.min_stroke_px as i32);
    assert_eq!(t.e.tracker.segments().len(), MAX_STROKE_SEGMENTS + 1);
    assert_eq!(t.e.tracker.strokes().len(), MAX_STROKE_SEGMENTS);
    let segments = t.e.tracker.segments().to_vec();
    let path = t.e.path.clone();
    let lines = t.lines();
    let labels = t.log.borrow().labels.clone();
    let finishes = t.log.borrow().finishes;
    for i in 0..10_000 {
        assert_eq!(t.to(960 + i % 200, 540 + i % 160), Verdict::Pass);
    }
    assert_eq!(t.wheel(1), Verdict::Swallow);
    assert_eq!(t.e.handle(InputEvent::KeyDown(0x41)), Verdict::Pass);
    assert_eq!(t.e.tracker.segments(), segments);
    assert_eq!(t.e.path, path);
    assert_eq!(t.lines(), lines);
    assert_eq!(t.log.borrow().labels, labels);
    assert_eq!(t.log.borrow().finishes, finishes);
    assert!(t.executed().is_empty());
    assert!(t.replays().is_empty());

    // 不必等松键，提示也应按时消失；后续移动不能把它重新画出来。
    let clears = t.log.borrow().label_clears;
    t.e.label_deadline = Some(Instant::now() - Duration::from_millis(1));
    t.e.toast_tick();
    assert_eq!(t.log.borrow().label_clears, clears + 1);
    assert!(t.e.live_label.is_none());
    assert!(t.e.label_deadline.is_none());
    t.to(1200, 800);
    assert_eq!(t.log.borrow().labels, labels);
    assert_eq!(t.up(B::Right), Verdict::Swallow);
    assert!(t.e.capture.is_none());
    assert!(t.replays().is_empty());
}

#[test]
fn overlong_stroke_label_follows_language_and_visibility() {
    for show in [true, false] {
        let mut cfg = config(false);
        cfg.settings.language = "en-US".into();
        cfg.settings.label.show = show;
        cfg.settings.scribble_bomb = false;
        let mut t = T::with_config(cfg);
        t.down(B::Right);
        t.zigzag(MAX_STROKE_SEGMENTS + 1);
        assert_eq!(t.e.live_label.as_deref(), show.then_some("Hey, what are you up to?!"));
        assert_eq!(t.e.label_deadline.is_some(), show);
        assert_eq!(t.up(B::Right), Verdict::Swallow);
        assert!(t.e.capture.is_none());
        assert!(t.executed().is_empty());
        assert!(t.replays().is_empty());
    }
}

#[test]
fn overlong_scribble_throws_a_bomb_with_cooldown_and_opt_out() {
    use mousetroke_core::presets::native::FunEffect;
    let scribble = |t: &mut T| {
        t.down(B::Right);
        t.zigzag(MAX_STROKE_SEGMENTS + 1);
        let at = t.pos;
        assert_eq!(t.up(B::Right), Verdict::Swallow);
        assert!(t.executed().is_empty() && t.replays().is_empty());
        at
    };
    let mut cfg = config(false);
    cfg.settings.language = "en-US".into();
    let mut t = T::with_config(cfg.clone());
    let at = scribble(&mut t);
    // 在光标处扔炸弹，“手势过长”提示照常显示
    assert_eq!(t.log.borrow().effects, [(FunEffect::Bomb, at.0, at.1)]);
    assert_eq!(t.log.borrow().labels.last().map(String::as_str), Some("Hey, what are you up to?!"));
    // 冷却期内再乱画：只提示，不再扔
    scribble(&mut t);
    assert_eq!(t.log.borrow().effects.len(), 1);
    // 冷却过后又可以扔
    t.e.last_scribble_bomb = Some(Instant::now() - Duration::from_secs(31));
    scribble(&mut t);
    assert_eq!(t.log.borrow().effects.len(), 2);

    // 关闭偏好后不扔（每个 T 持有语言锁，先释放旧的）
    drop(t);
    cfg.settings.scribble_bomb = false;
    let mut t = T::with_config(cfg.clone());
    scribble(&mut t);
    assert!(t.log.borrow().effects.is_empty());

    // 前台全屏时不扔（关闭全屏暂停，确保手势本身仍可用）
    cfg.settings.scribble_bomb = true;
    cfg.settings.pause_on_fullscreen = false;
    drop(t);
    let mut t = T::with_config(cfg);
    *t.fullscreen.borrow_mut() = Some(Target { wid: 0, pid: 0, exe: Some("game.exe".into()), is_desktop: false, class: String::new(), keep_focus: false });
    scribble(&mut t);
    assert!(t.log.borrow().effects.is_empty());
}

#[test]
fn stroke_at_segment_limit_still_matches_on_release() {
    let mut points = vec![0, 0];
    for i in 0..MAX_STROKE_SEGMENTS {
        points.extend([if i % 2 == 0 { 50 } else { 0 }, 0]);
    }
    let mut cfg = config(false);
    cfg.scopes[0].bindings.push(bind("hundred_segments", vec![RIGHT, trace(&points)]));
    let mut t = T::with_config(cfg);
    t.down(B::Right);
    t.zigzag(MAX_STROKE_SEGMENTS);
    assert_eq!(t.e.tracker.segments().len(), MAX_STROKE_SEGMENTS);
    assert_eq!(t.e.capture.as_ref().unwrap().state, CaptureState::Active);
    assert_eq!(t.log.borrow().finishes, 0);
    assert_eq!(t.e.live_label.as_deref(), Some("hundred_segments"));
    assert_eq!(t.up(B::Right), Verdict::Swallow);
    assert_eq!(t.executed(), ["hundred_segments"]);
    assert!(t.replays().is_empty());
}

#[test]
fn overlong_edge_rubbing_ends_and_stays_disarmed_until_leaving() {
    let mut cfg = config(false);
    cfg.scopes[0].bindings.push(bind("rub", vec![Step::Edge { edge: TOP }, trace(&[0, 0, 50, 0, 0, 0])]));
    let mut t = T::with_config(cfg);
    t.dwell(960, 0);
    assert!(t.e.capture.is_some());
    t.zigzag(MAX_STROKE_SEGMENTS + 1);
    assert!(t.e.capture.is_none());
    assert!(t.e.edge_disarmed);
    assert!(t.e.edge_pending.is_none());
    assert_eq!(t.e.live_label.as_deref(), Some("你小子想干嘛！"));
    assert_eq!(t.log.borrow().finishes, 1);
    assert_eq!(t.lines(), 0);
    assert!(t.executed().is_empty());
    assert!(t.replays().is_empty());
    let segments = t.e.tracker.segments().to_vec();
    let path = t.e.path.clone();
    t.zigzag(4);
    t.dwell(960, 0);
    assert!(t.e.capture.is_none());
    assert_eq!(t.e.tracker.segments(), segments);
    assert_eq!(t.e.path, path);
    t.to(960, 100);
    assert!(!t.e.edge_disarmed);
    t.dwell(960, 0);
    assert!(t.e.capture.is_some());
    assert!(t.e.tracker.is_empty());
    t.zigzag(2);
    assert_eq!(t.e.live_label.as_deref(), Some("rub"));
    // 不按键贴边来回蹭不算乱画，不扔炸弹
    assert!(t.log.borrow().effects.is_empty());
}

#[test]
fn overlong_edge_stroke_with_button_waits_for_swallowed_release() {
    let mut t = T::new(true);
    t.dwell(960, 0);
    assert_eq!(t.down(B::Right), Verdict::Swallow);
    t.zigzag(MAX_STROKE_SEGMENTS + 1);
    assert!(t.e.capture.is_some());
    assert_eq!(t.e.live_label.as_deref(), Some("你小子想干嘛！"));
    let lines = t.lines();
    t.to(960, 500);
    assert_eq!(t.lines(), lines);
    assert_eq!(t.up(B::Right), Verdict::Swallow);
    assert!(t.e.capture.is_none());
    assert!(t.e.edge_disarmed);
    assert!(t.executed().is_empty());
    assert!(t.replays().is_empty());
    assert_eq!(t.log.borrow().finishes, 1);
    assert_eq!(t.log.borrow().fades, 0);
}

#[test]
fn plain_click_replays_menu_and_draws_nothing() {
    let mut t = T::new(false);
    t.down(B::Right);
    t.to(962, 541); // 手抖
    t.to(963, 543);
    t.up(B::Right);
    assert_eq!(t.replays(), [(B::Right, true)]);
    assert_eq!(t.lines(), 0, "点击时的手抖不应画出轨迹");
    assert!(t.executed().is_empty());
}

#[test]
fn click_with_slip_is_not_lost() {
    for btn in [B::Right, B::Middle] {
        let mut t = T::new(false);
        t.e.cfg.scopes[0].bindings.push(bind("mid", vec![Step::Press { key: PatternKey::Mouse(B::Middle) }, trace(&DOWN)]));
        t.e.apply_config(t.e.cfg.clone());
        t.down(btn);
        t.drag(985, 540); // 手滑 25px：不足一格
        t.up(btn);
        assert_eq!(t.replays(), [(btn, true)], "{btn:?}：没形成笔画的点击必须补发");
    }
}

#[test]
fn drawn_but_unrecognized_does_not_pop_menu() {
    let mut t = T::new(false);
    t.down(B::Right);
    t.drag(1100, 540); // 一段 →，没有对应手势
    t.up(B::Right);
    assert!(t.replays().is_empty(), "画了没识别不应补发右键（会弹出菜单）");
    assert!(t.executed().is_empty());
}

#[test]
fn slow_start_is_not_mistaken_for_drag() {
    let mut t = T::new(false);
    t.down(B::Right);
    t.drag(960, 555); // 先慢慢移动一点
    std::thread::sleep(Duration::from_millis(100)); // 超过拖拽超时
    t.drag(960, 700);
    t.up(B::Right);
    assert!(t.replays().is_empty(), "已经开始移动就不应回落为原生拖拽");
    assert_eq!(t.executed(), ["down"]);
}

#[test]
fn holding_still_falls_back_to_native_drag() {
    let mut t = T::new(false);
    t.down(B::Right);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(t.to(961, 540), Verdict::Pass);
    assert_eq!(t.replays(), [(B::Right, false)], "只补发按下，交还原生拖拽");
    t.drag(960, 700);
    assert_eq!(t.up(B::Right), Verdict::Pass);
    assert!(t.executed().is_empty());
    // 之后的新手势不受影响
    t.to(960, 540);
    t.down(B::Right);
    t.drag(960, 700);
    t.up(B::Right);
    assert_eq!(t.executed(), ["down"]);
}

#[test]
fn taskbar_and_tray_are_left_to_the_shell() {
    let mut t = T::new(false);
    for class in ["Shell_TrayWnd", "NotifyIconOverflowWindow", "TopLevelWindowForOverflowXamlIsland", "#32768"] {
        t.under(class, Some(r"C:\Windows\explorer.exe"));
        assert_eq!(t.down(B::Right), Verdict::Pass, "{class}");
        t.drag(970, 560);
        assert_eq!(t.up(B::Right), Verdict::Pass, "{class}");
    }
    assert_eq!(t.lines(), 0);
    assert!(t.replays().is_empty());
}

#[test]
fn settings_window_passes_only_its_recorder_canvas() {
    let mut t = T::new(false);
    t.under("Chrome_WidgetWin_1", Some(r"D:\x\mousetroke-settings.exe"));
    // 没有画布时，设置窗口和其他程序一样识别手势
    assert_eq!(t.down(B::Right), Verdict::Swallow);
    t.drag(960, 740);
    t.up(B::Right);
    assert_eq!(t.executed(), ["down"]);

    // 画布内按下放行，画布外照常识别
    t.e.set_settings_canvas(Some((900, 500, 1000, 600)));
    t.to(950, 550);
    assert_eq!(t.down(B::Right), Verdict::Pass);
    assert_eq!(t.up(B::Right), Verdict::Pass);
    t.to(960, 340);
    assert_eq!(t.down(B::Right), Verdict::Swallow);
    t.drag(960, 540);
    t.up(B::Right);
    assert_eq!(t.executed(), ["down", "down"]);

    // 同一区域里的其他程序不受影响；清除后画布位置也照常识别
    t.under("Chrome_WidgetWin_1", Some(r"C:\app\chrome.exe"));
    t.to(950, 550);
    assert_eq!(t.down(B::Right), Verdict::Swallow);
    t.up(B::Right);
    t.under("Chrome_WidgetWin_1", Some(r"D:\x\mousetroke-settings.exe"));
    t.e.set_settings_canvas(None);
    assert_eq!(t.down(B::Right), Verdict::Swallow);
    t.up(B::Right);
}

#[test]
fn wheel_repeats_and_release_is_silent() {
    let mut t = T::new(false);
    t.down(B::Right);
    assert_eq!(t.wheel(1), Verdict::Swallow);
    assert_eq!(t.wheel(1), Verdict::Swallow);
    t.up(B::Right);
    assert_eq!(t.executed(), ["next_tab", "next_tab"]);
    assert!(t.replays().is_empty(), "连续滚轮后松开不应弹右键菜单");
}

#[test]
fn wheel_keeps_working_past_the_drag_timeout_in_both_directions() {
    let mut cfg = config(false);
    cfg.scopes[0].bindings.push(bind("prev_tab", vec![RIGHT, press(PatternKey::Wheel(-1))]));
    let mut t = T::with_config(cfg);
    t.to(960, 540);
    t.down(B::Right);
    assert_eq!(t.wheel(1), Verdict::Swallow);
    // 滚了一会儿超过“按住不动”超时，手抖了一下：已执行过滚轮手势，不交还原生拖拽（#199）
    t.e.capture.as_mut().unwrap().started = Instant::now() - Duration::from_secs(2);
    assert_eq!(t.to(961, 540), Verdict::Pass);
    assert!(t.replays().is_empty());
    // 缩过头往回滚也行，不用重新按右键
    assert_eq!(t.wheel(-1), Verdict::Swallow);
    assert_eq!(t.wheel(1), Verdict::Swallow);
    t.up(B::Right);
    assert_eq!(t.executed(), ["next_tab", "prev_tab", "next_tab"]);
    assert!(t.replays().is_empty(), "松开不弹右键菜单");
}

#[test]
fn esc_cancels_capture() {
    let mut t = T::new(false);
    t.down(B::Right);
    t.drag(960, 700);
    assert_eq!(t.e.handle(InputEvent::KeyDown(0x1B)), Verdict::Swallow);
    t.up(B::Right);
    assert!(t.executed().is_empty());
    assert!(t.replays().is_empty());
}

#[test]
fn right_gesture_near_top_edge_still_works() {
    for combo in [false, true] {
        let mut t = T::new(combo);
        t.dwell(960, 0); // 进入上边缘捕获（存在 上边+滚轮 手势）
        t.to(960, 8);
        assert_eq!(t.down(B::Right), Verdict::Swallow, "combo={combo}");
        t.drag(960, 200);
        t.up(B::Right);
        assert_eq!(t.executed(), ["down"], "combo={combo}：贴着上沿划线应回落为普通手势");
        assert!(t.replays().is_empty(), "combo={combo}");
        assert!(t.lines() > 0, "combo={combo}");
    }
}

/// 宿主认不清的桌面（Mac）：先贴着上边停一会儿再按右键，也照样放行；不按键的触发角和认得清的桌面不变。
#[test]
fn unclear_desktop_is_left_alone_from_the_edge_too() {
    for (class, verdict, executed) in [("UnclearDesktop", Verdict::Pass, vec![]), ("Progman", Verdict::Swallow, vec!["down"])] {
        for dwell in [false, true] {
            let mut t = T::new(true);
            t.retarget.set(true);
            t.under(class, None);
            if dwell { t.dwell(960, 0) } else { t.pos = (960, 0) }
            assert_eq!(t.down(B::Right), verdict, "{class} {dwell}");
            t.drag(960, 200);
            assert_eq!(t.up(B::Right), verdict, "{class} {dwell}");
            assert_eq!(t.executed(), executed, "{class} {dwell}");
        }
        let mut t = T::new(true);
        t.under(class, None);
        t.dwell(960, 0);
        t.wheel(-1);
        t.drag(960, 540);
        t.dwell(0, 1079);
        assert_eq!(t.executed(), ["vol_up", "start"], "{class}");
    }
}

/// 在上边 (400,0) 停住，沿边移到 (700,0) 按下右键；两处的窗口类分别是 `dwelt`、`pressed`。
fn slide_and_press(mac: bool, dwelt: &str, pressed: &str) -> (T, Verdict) {
    let mut t = T::new(true);
    t.retarget.set(mac);
    t.under(dwelt, None);
    t.dwell(400, 0);
    t.drag(700, 0);
    t.under(pressed, None);
    let verdict = t.down(B::Right);
    t.drag(700, 200);
    (t, verdict)
}

/// Mac：普通手势的目标和起笔点以按下时为准（桌面动作要在起笔处生效）。其他平台、不涉及桌面时仍用停住处的。
#[test]
fn desktop_gesture_after_sliding_along_the_edge_starts_where_pressed() {
    for (dwelt, pressed) in [("Progman", "Progman"), ("Progman", "Finder"), ("Finder", "Progman"), ("Finder", "Chrome")] {
        for mac in [true, false] {
            let start = if mac && (dwelt, pressed) != ("Finder", "Chrome") { (pressed.into(), "700".into(), "0".into()) } else { (dwelt.into(), "400".into(), "0".into()) };
            let (mut t, verdict) = slide_and_press(mac, dwelt, pressed);
            assert_eq!(verdict, Verdict::Swallow);
            t.up(B::Right);
            assert_eq!(t.executed(), ["down"]);
            assert_eq!(t.log.borrow().starts, [start], "{mac} {dwelt} → {pressed}");
            drop(t);
            // 边缘组合手势在移开之后照样可用
            let (mut t, _) = slide_and_press(mac, dwelt, pressed);
            t.down(B::Left);
            t.up(B::Left);
            t.up(B::Right);
            assert_eq!(t.executed(), ["settings"]);
            assert_eq!(t.log.borrow().keep_focus, [true]);
        }
    }
}

/// 沿边换目标遇到系统外壳或认不清的桌面：结束边缘捕获并放行，不写入目标，不把动作（如“强制结束程序”）交给它。
#[test]
fn sliding_from_the_desktop_onto_a_shell_window_passes() {
    for (dwelt, shell) in [("Progman", "Shell_TrayWnd"), ("Progman", "#32768"), ("Progman", "UnclearDesktop"), ("Finder", "UnclearDesktop")] {
        let (mut t, verdict) = slide_and_press(true, dwelt, shell);
        assert_eq!(verdict, Verdict::Pass, "{dwelt} → {shell}");
        assert!(t.e.target.is_none(), "{dwelt} → {shell}");
        t.down(B::Left);
        t.up(B::Left);
        assert_eq!(t.up(B::Right), Verdict::Pass, "{dwelt} → {shell}");
        assert!(t.log.borrow().starts.is_empty(), "{dwelt} → {shell}");
    }
    // 未开启换目标（Windows、Linux 基线）：仍沿用停住处的桌面，不会把外壳写成目标
    let (mut t, verdict) = slide_and_press(false, "Progman", "Shell_TrayWnd");
    assert_eq!(verdict, Verdict::Swallow);
    t.up(B::Right);
    assert_eq!(t.log.borrow().starts, [("Progman".into(), "400".into(), "0".into())]);
}

#[test]
fn right_click_near_top_edge_keeps_context_menu() {
    for combo in [false, true] {
        let mut t = T::new(combo);
        t.dwell(960, 0);
        t.to(960, 6);
        t.down(B::Right);
        t.up(B::Right);
        assert_eq!(t.replays(), [(B::Right, true)], "combo={combo}");
        assert!(t.executed().is_empty(), "combo={combo}");
    }
}

/// #81 布局：左 1080p，右 2K，大屏上下各多出 180。
const SMALL_BIG: [edge::ScreenRect; 2] = [(0, 0, 1920, 1080), (1920, -180, 2560, 1440)];

#[test]
fn smaller_monitor_edges_and_corners_trigger() {
    let mut cfg = config(false);
    cfg.scopes[0].bindings.push(bind("left_top", vec![Step::Edge { edge: edge::LEFT_TOP }]));
    let mut t = T::with_screens(cfg, SMALL_BIG.to_vec());
    t.dwell(0, 1079);
    t.to(500, 500);
    t.dwell(0, 0);
    t.to(500, 500);
    t.dwell(500, 0);
    assert_eq!(t.wheel(-1), Verdict::Swallow);
    assert_eq!(t.executed(), ["start", "left_top", "vol_up"]);
}

#[test]
fn edge_capture_measures_distance_from_its_own_monitor() {
    let mut t = T::with_screens(config(false), SMALL_BIG.to_vec());
    // 小屏上边离虚拟屏上沿 180px；按虚拟屏算会立即判为离开
    t.dwell(500, 0);
    t.to(500, 10);
    t.to(500, 0);
    assert_eq!(t.wheel(-1), Verdict::Swallow);
    // 大屏上边同样可用
    t.to(500, 300);
    t.to(500, 400);
    t.dwell(3000, -180);
    assert_eq!(t.wheel(-1), Verdict::Swallow);
    assert_eq!(t.executed(), ["vol_up", "vol_up"]);
}

#[test]
fn edge_capture_ends_when_moving_onto_another_monitor() {
    // 两屏顶边对齐时沿上边移到另一块屏，按起始屏算仍贴边，但已换屏
    let mut t = T::with_screens(config(false), vec![(0, 0, 1920, 1080), (1920, 0, 1920, 1080)]);
    t.dwell(1900, 0);
    t.to(1960, 0);
    assert_eq!(t.wheel(-1), Verdict::Pass);
    // #81 布局：从小屏上边横移进大屏中部，滚轮必须放行
    drop(t);
    let mut t = T::with_screens(config(false), SMALL_BIG.to_vec());
    t.dwell(1900, 0);
    t.to(2000, 0);
    assert_eq!(t.wheel(-1), Verdict::Pass);
    assert!(t.executed().is_empty());
}

#[test]
fn first_press_requires_an_exposed_edge() {
    // 小屏右上角附近沿上边贴到交界：上边仍有效
    let mut t = T::with_screens(config(false), SMALL_BIG.to_vec());
    t.dwell(1900, 0);
    t.to(1919, 0);
    assert_eq!(t.wheel(-1), Verdict::Swallow);
    assert_eq!(t.executed(), ["vol_up"]);
}

#[test]
fn monitor_seam_is_not_an_edge() {
    let mut cfg = config(false);
    for (name, e) in [("left", edge::LEFT), ("right", edge::RIGHT), ("right_top", edge::RIGHT_TOP)] {
        cfg.scopes[0].bindings.push(bind(name, vec![Step::Edge { edge: e }]));
    }
    let mut t = T::with_screens(cfg, SMALL_BIG.to_vec());
    t.dwell(1919, 500);
    t.dwell(1920, 500);
    // 小屏右上角靠着大屏，降级为上边
    t.dwell(1919, 0);
    assert!(t.executed().is_empty());
    assert_eq!(t.wheel(-1), Verdict::Swallow);
    assert_eq!(t.executed(), ["vol_up"]);
}

#[test]
fn display_change_rereads_monitors_and_rearms_edges() {
    let mut t = T::with_screens(config(false), SMALL_BIG.to_vec());
    t.to(0, 1079);
    t.e.edge_pending.as_mut().unwrap().1 -= EDGE_DWELL;
    t.e.on_display_change();
    assert!(t.e.edge_pending.is_none());
    t.dwell(0, 1079);
    assert_eq!(t.executed(), ["start"]);
}

#[test]
fn top_edge_combo_and_wheel() {
    let mut t = T::new(true);
    t.dwell(960, 0);
    assert_eq!(t.wheel(-1), Verdict::Swallow);
    assert_eq!(t.wheel(-1), Verdict::Swallow);
    assert_eq!(t.executed(), ["vol_up", "vol_up"]);

    // 上边 + 右键 + ↓ + 左键 = 系统设置
    t.down(B::Right);
    t.drag(960, 200);
    assert_eq!(t.down(B::Left), Verdict::Swallow);
    assert_eq!(t.up(B::Left), Verdict::Swallow);
    assert_eq!(t.up(B::Right), Verdict::Swallow);
    assert_eq!(t.executed(), ["vol_up", "vol_up", "settings"]);
    assert!(t.replays().is_empty());

    // 贴着上沿按住右键滚轮 → 回落为 右键+滚轮
    drop(t); // 先释放语言锁：重新绑定不会提前 drop 旧值，同一线程再拿锁会死锁
    let mut t = T::new(true);
    t.dwell(960, 0);
    t.down(B::Right);
    t.wheel(1);
    t.up(B::Right);
    assert_eq!(t.executed(), ["next_tab"]);
    assert!(t.replays().is_empty());
}

/// #249：按住忽略键时按下鼠标键直接放行，松开恢复；进行中的手势不受影响。
#[test]
fn ignore_keys_pass_mouse_buttons_through() {
    let mut cfg = config(false);
    cfg.settings.ignore_keys = vec![0x5B];
    cfg.scopes[0].bindings.push(bind("play", vec![Step::Edge { edge: TOP }, RIGHT]));
    let mut t = T::with_config(cfg);
    *t.mods.borrow_mut() = vec![0x5B];
    assert_eq!(t.down(B::Right), Verdict::Pass);
    t.drag(960, 740);
    assert_eq!(t.up(B::Right), Verdict::Pass);
    // 贴着上沿也放行
    t.dwell(960, 0);
    assert_eq!(t.down(B::Right), Verdict::Pass);
    assert_eq!(t.up(B::Right), Verdict::Pass);
    assert!(t.executed().is_empty() && t.replays().is_empty());

    // 没按忽略键：照常；已开始的捕获不因忽略键取消（真实按键还会按附加键记入手势，与忽略键无关）
    t.mods.borrow_mut().clear();
    t.to(960, 540);
    assert_eq!(t.down(B::Right), Verdict::Swallow);
    *t.mods.borrow_mut() = vec![0x5B];
    t.drag(960, 740);
    assert_eq!(t.up(B::Right), Verdict::Swallow);
    assert_eq!(t.executed(), ["down"]);
}

/// 忽略键与手势冲突时手势优先；停用那个手势后忽略键生效。
#[test]
fn conflicting_ignore_key_is_inactive() {
    let mut cfg = config(false);
    cfg.settings.ignore_keys = vec![0x11];
    cfg.scopes[0].bindings.push(bind("ctrl_down", vec![RIGHT, press(PatternKey::Keyboard(0xA2)), trace(&DOWN)]));
    let mut t = T::with_config(cfg.clone());
    *t.mods.borrow_mut() = vec![0x11];
    assert_eq!(t.down(B::Right), Verdict::Swallow);
    t.drag(960, 740);
    t.up(B::Right);
    assert_eq!(t.executed(), ["ctrl_down"]);

    cfg.scopes[0].bindings.last_mut().unwrap().disabled = true;
    t.e.apply_config(cfg);
    *t.mods.borrow_mut() = vec![0x11];
    assert_eq!(t.down(B::Right), Verdict::Pass);
    assert_eq!(t.up(B::Right), Verdict::Pass);
}

/// 光晕（#269）、渐变（#276）和提示的字号、背景、描边（#331）在启动、热加载、显示器变化重建覆盖层时都要传给绘制面。
#[test]
fn trail_style_reaches_canvas() {
    let mut cfg = config(false);
    let mut t = T::with_config(cfg.clone());
    cfg.settings.trail.glow = false;
    cfg.settings.trail.gradient = Gradient::Rainbow;
    cfg.settings.trail.gray_unmatched = true;
    cfg.settings.label.font_size = 40;
    cfg.settings.label.background = "#FFFFFF00".into();
    cfg.settings.label.outline = false;
    t.e.apply_config(cfg);
    t.e.on_display_change();
    assert_eq!(t.log.borrow().glows, [true, false, false]);
    let rainbow = (Some([255, 0, 0]), true);
    assert_eq!(t.log.borrow().gradients, [(None, false), rainbow, rainbow]);
    assert_eq!(t.log.borrow().label_styles, ["24", "#14181CC8 true", "40", "#FFFFFF00 false", "40", "#FFFFFF00 false"]);
}

/// #274：开启后没对上手势时轨迹变灰，对上恢复原色；松手时按最终结果定。默认关闭时从不换色。
#[test]
fn unmatched_trail_turns_gray() {
    const GRAY: &str = "#8C8C8C80";
    const NORMAL: &str = "#11223380";
    let gray = || (GRAY.to_string(), false);
    let mut cfg = config(false);
    cfg.settings.trail.color_normal = NORMAL.into();
    cfg.scopes[0].bindings.push(bind("dr", vec![RIGHT, trace(&DOWN_RIGHT)]));
    let mut off = bind("right", vec![RIGHT, trace(&[0, 0, 50, 0])]);
    off.disabled = true;
    cfg.scopes[0].bindings.push(off);
    // 画出几段折线再松开，返回换过的颜色
    let run = |t: &mut T, legs: &[(i32, i32)]| {
        t.log.borrow_mut().recolors.clear();
        t.pos = (500, 500);
        t.down(B::Right);
        for (dx, dy) in legs {
            let (x, y) = t.pos;
            t.drag(x + dx, y + dy);
        }
        t.up(B::Right);
        t.log.borrow().recolors.clone()
    };

    let mut t = T::with_config(cfg.clone());
    assert!(run(&mut t, &[(-200, 0)]).is_empty(), "默认关闭");
    drop(t);

    cfg.settings.trail.gray_unmatched = true;
    let mut t = T::with_config(cfg);
    assert!(run(&mut t, &[(0, 200)]).is_empty(), "一直对得上：起笔也不闪灰");
    assert_eq!(run(&mut t, &[(-200, 0)]), [gray()], "没有这个手势");
    assert_eq!(run(&mut t, &[(200, 0)]), [gray()], "停用的手势不算对上");
    assert_eq!(run(&mut t, &[(0, 200), (-200, 0)]), [gray()], "对上后又画错");

    // 当前程序里禁用了全局手势：同一笔在这里就是对不上
    // 顺带把颜色写成不带 # 的格式，不透明度要保留
    let mut cfg = t.e.cfg.clone();
    cfg.settings.trail.color_normal = NORMAL[1..].into();
    let mut app = cfg.scopes[0].clone();
    app.id = "chrome".into();
    app.kind = ScopeKind::App;
    app.app = Some(AppMatch::new("chrome.exe"));
    app.inherit_global = false;
    app.bindings = vec![bind("lr", vec![RIGHT, trace(&[50, 0, 0, 0, 50, 0])])];
    cfg.scopes.push(app);
    t.e.apply_config(cfg);
    assert_eq!(run(&mut t, &[(0, 200)]), [gray()]);
    assert_eq!(run(&mut t, &[(-200, 0), (200, 0)]), [gray(), (NORMAL[1..].to_string(), true)], "先灰，对上后恢复");
}

/// #253：上边 + 右键执行后，指针没离开上沿就能接着点右键或滚滚轮。
#[test]
fn edge_button_repeats_without_leaving_edge() {
    let mut cfg = config(false);
    cfg.scopes[0].bindings.push(bind("play", vec![Step::Edge { edge: TOP }, RIGHT]));
    let mut t = T::with_config(cfg);
    t.dwell(960, 0);
    for _ in 0..2 {
        assert_eq!(t.down(B::Right), Verdict::Swallow);
        assert_eq!(t.up(B::Right), Verdict::Swallow);
    }
    assert_eq!(t.wheel(-1), Verdict::Swallow);
    assert_eq!(t.down(B::Right), Verdict::Swallow);
    assert_eq!(t.up(B::Right), Verdict::Swallow);
    assert_eq!(t.executed(), ["play", "play", "vol_up", "play"]);
    assert!(t.replays().is_empty(), "不应补发右键弹出菜单");

    // 离开上沿后是普通滚轮和普通右键
    t.to(960, 60);
    assert_eq!(t.wheel(-1), Verdict::Pass);
    t.down(B::Right);
    t.up(B::Right);
    assert_eq!(t.replays(), [(B::Right, true)]);
    assert_eq!(t.log.borrow().actions.len(), 4);
}

#[test]
fn left_click_at_top_edge_passes() {
    let mut t = T::new(true);
    t.dwell(960, 0);
    assert_eq!(t.down(B::Left), Verdict::Pass, "点浏览器标签不应被吞");
    assert_eq!(t.up(B::Left), Verdict::Pass);
}

#[test]
fn corner_fires_once_until_leaving() {
    let mut t = T::new(false);
    t.dwell(0, 1079);
    assert_eq!(t.executed(), ["start"]);
    t.dwell(1, 1078);
    t.dwell(0, 1079);
    assert_eq!(t.executed(), ["start"], "停在角落不应反复触发");
    t.drag(300, 700);
    t.drag(0, 1079);
    t.dwell(0, 1079);
    assert_eq!(t.executed(), ["start", "start"]);
}

#[test]
fn stationary_corner_settle_respects_dwell_pause_and_rearm() {
    let mut t = T::new(false);
    t.to(0, 1079);
    t.e.settle_edges(0, 1079);
    assert!(t.executed().is_empty());
    t.e.edge_pending.as_mut().unwrap().1 = Instant::now() - EDGE_DWELL;
    t.e.settle_edges(1, 1079);
    assert!(t.executed().is_empty(), "过期坐标不能触发");
    t.e.set_paused(true);
    t.e.settle_edges(0, 1079);
    assert!(t.executed().is_empty());
    t.e.set_paused(false);
    t.e.settle_edges(0, 1079);
    assert_eq!(t.executed(), ["start"]);
    t.e.settle_edges(0, 1079);
    assert_eq!(t.executed(), ["start"]);
    t.to(300, 700);
    t.to(0, 1079);
    t.e.edge_pending.as_mut().unwrap().1 = Instant::now() - EDGE_DWELL;
    t.e.settle_edges(0, 1079);
    assert_eq!(t.executed(), ["start", "start"]);
}

#[test]
fn mac_default_right_edge_rubbing_executes_without_a_button_release() {
    let mut cfg = Config::builtin_for(mousetroke_core::caps::Platform::Macos);
    let binding = cfg.scopes[0].bindings.iter_mut().find(|b| b.name_key.as_deref() == Some("builtin.gesture.task_manager")).unwrap();
    assert!(matches!(&binding.action, Action::Preset { id, .. } if id == "system.task_manager"));
    binding.action = Action::Shell { script: "activity_monitor".into() };
    let mut t = T::with_config(cfg);
    t.dwell(1919, 600);
    assert!(t.e.capture.is_some());
    for y in [400, 600, 400, 600] { t.drag(1919, y); }
    t.e.settle_edges(1919, 600);
    assert_eq!(t.executed(), ["activity_monitor"], "segments={:?}, strokes={:?}, label={:?}, capture={:?}", t.e.tracker.segments(), t.e.tracker.strokes(), t.e.live_label, t.e.capture.as_ref().map(|c| (c.trigger, c.state)));
    assert!(t.e.capture.is_none());
    for y in [400, 600, 400, 600] { t.drag(1919, y); }
    t.e.settle_edges(1919, 600);
    assert_eq!(t.executed(), ["activity_monitor"], "segments={:?}, strokes={:?}, label={:?}, capture={:?}", t.e.tracker.segments(), t.e.tracker.strokes(), t.e.live_label, t.e.capture.as_ref().map(|c| (c.trigger, c.state)));
    t.to(1500, 600);
    t.dwell(1919, 600);
    for y in [400, 600, 400, 600] { t.drag(1919, y); }
    t.e.settle_edges(1919, 600);
    assert_eq!(t.executed(), ["activity_monitor", "activity_monitor"]);
}

#[test]
fn lost_release_does_not_wedge_the_engine() {
    let mut t = T::new(false);
    t.down(B::Right);
    t.drag(960, 700);
    // 抬起事件丢失；用户再次按下右键画手势
    t.to(960, 300);
    assert_eq!(t.down(B::Right), Verdict::Swallow);
    t.drag(960, 500);
    t.up(B::Right);
    assert_eq!(t.executed(), ["down"]);
}

#[test]
fn unrecognized_gesture_gives_feedback() {
    let mut t = T::new(false);
    t.down(B::Right);
    t.drag(1160, 540);
    t.drag(1160, 740);
    t.drag(1360, 740);
    t.up(B::Right);
    assert!(t.executed().is_empty());
    assert!(t.replays().is_empty());
    let labels = t.log.borrow().labels.clone();
    assert!(labels.contains(&"→ ↓".to_string()), "画的过程中显示识别出的方向: {labels:?}");
    assert_eq!(labels.last().map(String::as_str), Some("未识别  → ↓ →"));
}

#[test]
fn matched_gesture_shows_its_name() {
    let mut t = T::new(false);
    t.down(B::Right);
    t.drag(960, 700);
    t.up(B::Right);
    assert_eq!(t.log.borrow().labels.last().map(String::as_str), Some("down"));
}


#[test]
fn unrecognized_label_follows_language() {
    let mut t = T::new(false);
    t.set_lang(mousetroke_core::i18n::Lang::EnUs);
    t.down(B::Right);
    t.drag(1160, 540);
    t.drag(1160, 740);
    t.drag(1360, 740);
    t.up(B::Right);
    assert_eq!(t.log.borrow().labels.last().map(String::as_str), Some("Unrecognized  → ↓ →"));
    mousetroke_core::i18n::set_lang(mousetroke_core::i18n::Lang::ZhCn);
}

#[test]
fn builtin_name_key_label_is_translated() {
    let mut t = T::new(false);
    // 内置名（有 name_key 且未改名）按当前语言显示；zh 下 name 存的是英文也不影响
    let mut b = bind("Close", vec![RIGHT, trace(&DOWN_RIGHT)]);
    b.name_key = Some("builtin.gesture.close_tab".into());
    t.e.cfg.scopes[0].bindings.push(b);
    t.e.apply_config(t.e.cfg.clone());
    t.set_lang(mousetroke_core::i18n::Lang::ZhCn);
    t.down(B::Right);
    t.drag(960, 700);
    t.drag(1160, 700);
    t.up(B::Right);
    assert_eq!(t.log.borrow().labels.last().map(String::as_str), Some("关闭标签页"));
    t.set_lang(mousetroke_core::i18n::Lang::EnUs);
    t.to(960, 540); // 回到起点（pos 跨手势保留）
    t.down(B::Right);
    t.drag(960, 700);
    t.drag(1160, 700);
    t.up(B::Right);
    assert_eq!(t.log.borrow().labels.last().map(String::as_str), Some("Close tab"));
    mousetroke_core::i18n::set_lang(mousetroke_core::i18n::Lang::ZhCn);
}

#[test]
fn disabled_bindings_are_ignored_and_release_their_button() {
    let mut t = T::new(false);
    let mut cfg = t.e.cfg.clone();
    cfg.scopes[0].bindings.push(Binding { disabled: true, ..bind("mid", vec![Step::Press { key: PatternKey::Mouse(B::Middle) }, trace(&DOWN)]) });
    cfg.scopes[0].bindings[0].disabled = true; // 「down」停用
    t.e.apply_config(cfg);
    // 中键只有一条停用的手势 → 完全不拦截
    t.pos = (960, 540);
    assert_eq!(t.down(B::Middle), Verdict::Pass);
    assert_eq!(t.up(B::Middle), Verdict::Pass);
    // 右键还有别的启用手势 → 照常捕获，但停用的「down」不会执行
    t.down(B::Right);
    t.drag(960, 700);
    t.up(B::Right);
    assert!(t.executed().is_empty());
}

#[test]
fn clicks_just_below_top_edge_do_not_fire_edge_combos() {
    // 旧格式默认：上边+右键=播放/暂停，上边+中键=静音，上边+滚轮=音量
    let mut t = T::new(false);
    let mut cfg = t.e.cfg.clone();
    cfg.scopes[0].bindings.push(bind("play", vec![Step::Edge { edge: TOP }, RIGHT]));
    cfg.scopes[0].bindings.push(bind("mute", vec![Step::Edge { edge: TOP }, press(PatternKey::Mouse(B::Middle))]));
    t.e.apply_config(cfg);

    // 碰到上沿后回到标签栏（y=12）右键标签 → 普通右键菜单
    t.dwell(960, 0);
    t.to(960, 12);
    assert_eq!(t.down(B::Right), Verdict::Swallow);
    assert_eq!(t.up(B::Right), Verdict::Swallow);
    assert_eq!(t.replays(), [(B::Right, true)]);
    // 中键关标签 → 原样放行
    t.to(900, 60); // 先离开边缘（重新武装）
    t.dwell(900, 0);
    assert!(t.e.capture.is_some(), "应已进入上边缘捕获");
    t.to(900, 12);
    assert_eq!(t.down(B::Middle), Verdict::Pass);
    assert_eq!(t.up(B::Middle), Verdict::Pass);
    // 标签栏上滚轮 → 普通滚动
    t.to(800, 60); // 先离开边缘（重新武装）
    t.dwell(800, 0);
    t.to(800, 12);
    assert_eq!(t.wheel(-1), Verdict::Pass);
    assert!(t.executed().is_empty(), "{:?}", t.executed());

    // 真的贴在上沿：照常触发
    t.to(700, 60); // 先离开边缘（重新武装）
    t.dwell(700, 0);
    t.down(B::Right);
    t.up(B::Right);
    t.to(600, 60); // 先离开边缘（重新武装）
    t.dwell(600, 0);
    t.wheel(-1);
    assert_eq!(t.executed(), ["play", "vol_up"]);
}

#[test]
fn slipping_click_draws_no_trail() {
    let mut t = T::new(false);
    t.down(B::Right);
    t.drag(972, 540); // 手滑 12px
    t.up(B::Right);
    assert_eq!(t.lines(), 0, "点击时手滑不应闪出轨迹");
    assert_eq!(t.replays(), [(B::Right, true)]);
}

/// 模拟 uTools 这类工具：截下我们补发的点击，去掉标记后重发（系统仍标"注入"）。
fn echo_back(t: &mut T, injected: bool) -> usize {
    let mut rounds = 0;
    for _ in 0..50 {
        let pending: Vec<(B, bool)> = std::mem::take(&mut t.log.borrow_mut().replays);
        if pending.is_empty() {
            break;
        }
        rounds += 1;
        for (btn, click) in pending {
            let (x, y) = t.pos;
            t.e.handle_input(InputEvent::MouseDown { btn, x, y }, injected);
            if click {
                t.e.handle_input(InputEvent::MouseUp { btn, x, y }, injected);
            }
        }
    }
    rounds
}

#[test]
fn replayed_click_echoed_by_another_tool_does_not_loop() {
    let mut t = T::new(false);
    t.down(B::Right);
    t.up(B::Right);
    assert_eq!(t.replays(), [(B::Right, true)]);
    assert_eq!(echo_back(&mut t, true), 1, "回声应被识别并放行，不再补发");
    // 之后的真实手势照常
    t.down(B::Right);
    t.drag(960, 700);
    t.up(B::Right);
    assert_eq!(t.executed(), ["down"]);
}

#[test]
fn replay_loop_is_broken_even_without_injected_flag() {
    let mut t = T::new(false);
    t.down(B::Right);
    t.up(B::Right);
    // 最坏情况：重发的事件连"注入"标志都没有 → 靠熔断打断
    let rounds = echo_back(&mut t, false);
    assert!(rounds <= 7, "补发循环应在几次内被熔断，实际 {rounds} 轮");
}

#[test]
fn app_with_gestures_disabled_is_left_alone() {
    let mut t = T::new(false);
    let mut cfg = t.e.cfg.clone();
    cfg.scopes.push(Scope {
        id: "game".into(),
        name: "game".into(),
        name_key: None,
        kind: ScopeKind::App,
        app: Some(mousetroke_core::schema::AppMatch { exe: "game.exe".into(), win_class: None, win_title: None, regex: false, order: None }),
        special: None, members: Vec::new(), icon: None,
        inherit_global: true,
        fullscreen_policy: Default::default(),
        disabled: true,
        disabled_buttons: Vec::new(),
        order: None,
        bindings: vec![],
    });
    t.e.apply_config(cfg);

    t.under("UnityWndClass", Some(r"D:\Games\game.exe"));
    assert_eq!(t.down(B::Right), Verdict::Pass, "禁用的程序里右键原样放行");
    t.drag(960, 700);
    assert_eq!(t.up(B::Right), Verdict::Pass);
    t.dwell(0, 1079); // 左下角
    assert!(t.executed().is_empty(), "禁用的程序里不画轨迹、不触发边角");
    assert_eq!(t.lines(), 0);

    // 其他程序照常
    t.under("Chrome_WidgetWin_1", Some(r"C:\app\chrome.exe"));
    t.to(960, 540);
    t.down(B::Right);
    t.drag(960, 700);
    t.up(B::Right);
    assert_eq!(t.executed(), ["down"]);
}

/// 只有 chrome.exe 有手势（`bindings`），所有程序的手势都停用（#283）。
fn only_chrome(bindings: Vec<Binding>) -> Config {
    let mut cfg = config(false);
    for b in &mut cfg.scopes[0].bindings {
        b.disabled = true;
    }
    cfg.scopes.push(Scope { id: "chrome".into(), name: "chrome".into(), kind: ScopeKind::App, app: Some(AppMatch::new("chrome.exe")), bindings, ..cfg.scopes[0].clone() });
    cfg
}

#[test]
fn buttons_without_gestures_in_the_target_app_are_left_alone() {
    let middle = press(PatternKey::Mouse(B::Middle));
    let mut cfg = only_chrome(vec![bind("down", vec![RIGHT, trace(&DOWN)])]);
    let notepad = Scope { id: "notepad".into(), name: "notepad".into(), app: Some(AppMatch::new("notepad.exe")), bindings: vec![bind("mid", vec![middle, trace(&DOWN)])], ..cfg.scopes[1].clone() };
    cfg.scopes.push(notepad);
    let mut t = T::with_config(cfg);

    // 没有任何手势的程序、只有中键手势的程序：右键单击、拖拽、滚轮都原样交给程序
    for exe in [r"C:\app\paint.exe", r"C:\app\notepad.exe"] {
        t.under("X", Some(exe));
        t.to(960, 540);
        assert_eq!((t.down(B::Right), t.up(B::Right)), (Verdict::Pass, Verdict::Pass), "{exe} 单击");
        assert_eq!(t.down(B::Right), Verdict::Pass, "{exe} 拖拽");
        assert_eq!(t.wheel(1), Verdict::Pass, "{exe} 滚轮");
        t.drag(960, 700);
        assert_eq!(t.up(B::Right), Verdict::Pass);
    }
    assert_eq!(t.lines(), 0, "不画轨迹");
    assert!(t.log.borrow().labels.is_empty(), "不提示未识别");
    assert!(t.replays().is_empty(), "没有扣下，也就没有补发");

    // 同一个程序里有手势的中键照常；从没有手势的程序换到有手势的程序照常
    t.to(960, 540);
    t.down(B::Middle);
    t.drag(960, 700);
    t.up(B::Middle);
    t.under("X", Some(r"C:\app\chrome.exe"));
    t.to(960, 540);
    assert_eq!(t.down(B::Right), Verdict::Swallow);
    t.drag(960, 700);
    t.up(B::Right);
    assert_eq!(t.executed(), ["mid", "down"]);
}

/// 所有程序都有中键手势，只在 cad.exe（及分组成员 creo.exe）里禁用中键（#290）。
#[test]
fn disabled_buttons_go_straight_to_the_app() {
    let middle = press(PatternKey::Mouse(B::Middle));
    let mut cfg = config(false);
    cfg.scopes[0].bindings.extend([
        bind("mid", vec![middle.clone(), trace(&DOWN)]),
        bind("mid_wheel", vec![middle.clone(), press(PatternKey::Wheel(1))]),
        bind("edge_mid", vec![Step::Edge { edge: TOP }, middle.clone()]),
        bind("right_mid", vec![RIGHT, middle.clone()]),
    ]);
    let off = Scope { disabled_buttons: vec![B::Middle], bindings: vec![], ..cfg.scopes[0].clone() };
    cfg.scopes.push(Scope { id: "cad".into(), kind: ScopeKind::App, app: Some(AppMatch::new("cad.exe")), bindings: vec![bind("own", vec![middle, trace(&DOWN)])], ..off.clone() });
    cfg.scopes.push(Scope { id: "3d".into(), kind: ScopeKind::Group, members: vec![AppMatch::new("creo.exe")], ..off });
    let mut t = T::with_config(cfg);

    for exe in [r"C:\app\cad.exe", r"C:\app\creo.exe"] {
        t.under("X", Some(exe));
        t.to(960, 540);
        assert_eq!((t.down(B::Middle), t.up(B::Middle)), (Verdict::Pass, Verdict::Pass), "{exe} 单击");
        assert_eq!(t.down(B::Middle), Verdict::Pass, "{exe} 拖拽");
        assert_eq!(t.wheel(1), Verdict::Pass, "{exe} 滚轮");
        t.drag(960, 700);
        assert_eq!(t.up(B::Middle), Verdict::Pass);
        // 贴着屏幕边按下：边缘捕获已经开始，也要交给程序
        t.dwell(960, 0);
        assert_eq!((t.down(B::Middle), t.up(B::Middle)), (Verdict::Pass, Verdict::Pass), "{exe} 贴边");
    }
    assert_eq!(t.lines(), 0, "不画轨迹");
    assert!(t.executed().is_empty() && t.replays().is_empty() && t.log.borrow().labels.is_empty());

    // 同一个程序里：右键手势、右键 + 中键、触发角、边 + 滚轮照常
    t.to(960, 540);
    t.down(B::Right);
    t.drag(960, 700);
    t.up(B::Right);
    t.down(B::Right);
    assert_eq!(t.down(B::Middle), Verdict::Swallow);
    t.up(B::Middle);
    t.up(B::Right);
    t.dwell(0, 1079);
    t.to(960, 540);
    t.dwell(960, 0);
    t.wheel(-1);
    assert_eq!(t.executed(), ["down", "right_mid", "start", "vol_up"]);

    // 其他程序里中键手势照常
    t.under("X", Some(r"C:\app\chrome.exe"));
    t.to(960, 540);
    t.down(B::Middle);
    t.drag(960, 700);
    t.up(B::Middle);
    t.to(960, 540); // 上一次边缘捕获已结束，离开边缘后才重新检测
    t.dwell(960, 0);
    t.down(B::Middle);
    t.up(B::Middle);
    assert_eq!(t.executed()[4..], ["mid", "edge_mid"]);

    // 在 chrome 上方开始边缘捕获，沿着边移到 cad 上方再按：按 cad 的设置放行
    t.to(960, 540);
    t.to(960, 541);
    t.dwell(960, 0);
    t.under("X", Some(r"C:\app\cad.exe"));
    t.to(1000, 0);
    assert_eq!((t.down(B::Middle), t.up(B::Middle)), (Verdict::Pass, Verdict::Pass));
    assert_eq!(t.executed().len(), 6);
}

/// 右键只出现在组合里时照常触发：开头是右键的要捕获，“边 + 右键”“左键 + 右键”走各自的路径（#283）。
#[test]
fn button_combos_still_work_without_plain_strokes() {
    let left = press(PatternKey::Mouse(B::Left));
    let mut t = T::with_config(only_chrome(vec![bind("right_left", vec![RIGHT, left.clone()])]));
    t.down(B::Right);
    t.down(B::Left);
    t.up(B::Left);
    t.up(B::Right);
    assert_eq!(t.executed(), ["right_left"]);
    drop(t);

    let mut t = T::with_config(only_chrome(vec![bind("edge_right", vec![Step::Edge { edge: TOP }, RIGHT]), bind("left_right", vec![left, RIGHT])]));
    assert_eq!(t.down(B::Right), Verdict::Pass, "单独的右键没有手势");
    t.up(B::Right);
    t.down(B::Left);
    t.down(B::Right);
    t.up(B::Right);
    t.up(B::Left);
    t.dwell(960, 0);
    t.down(B::Right);
    t.up(B::Right);
    assert_eq!(t.executed(), ["left_right", "edge_right"]);
}

/// 左键 + E 之后又点了接不上的右键：右键交给程序，这次的左键手势照旧作废（#204、#283）。
#[test]
fn passed_button_still_voids_a_started_left_hold() {
    let left = press(PatternKey::Mouse(B::Left));
    let mut cfg = only_chrome(vec![bind("left_e", vec![left.clone(), press(PatternKey::Keyboard(0x45))]), bind("left_right", vec![left, RIGHT])]);
    cfg.scopes.push(Scope { id: "other".into(), app: Some(AppMatch::new("other.exe")), bindings: vec![bind("down", vec![RIGHT, trace(&DOWN)])], ..cfg.scopes[1].clone() });
    let mut t = T::with_config(cfg);
    t.down(B::Left);
    assert_eq!(t.e.handle(InputEvent::KeyDown(0x45)), Verdict::Swallow);
    for _ in 0..2 {
        assert_eq!((t.down(B::Right), t.up(B::Right)), (Verdict::Pass, Verdict::Pass), "再点一次也不算「左键 + 右键」");
    }
    assert_eq!(t.up(B::Left), Verdict::Pass);
    assert!(t.executed().is_empty());
    assert_eq!(t.log.borrow().shown, None, "提示不留在屏幕上");
}

/// 内置默认手势在真实识别流程里能被画出来（首次运行的用户拿到的就是这一套）。
#[test]
fn builtin_defaults_are_drawable() {
    use mousetroke_core::i18n::{keys, t as tr};
    let mut cfg = Config::builtin();
    cfg.settings.language = "zh-CN".into();
    cfg.settings.drag_timeout_ms = 60;
    let mut t = T::with_config(cfg);
    // (轨迹折点, 期望的手势)
    let cases: [(&[(i32, i32)], &str); 6] = [
        (&[(760, 540)], keys::BUILTIN_GESTURE_BACK),
        (&[(960, 740), (1160, 740)], keys::BUILTIN_GESTURE_CLOSE_TAB),
        (&[(1160, 540), (1160, 740)], keys::BUILTIN_GESTURE_NEW_TAB),
        (&[(800, 700)], keys::BUILTIN_GESTURE_MINIMIZE),
        (&[(960, 340)], keys::BUILTIN_GESTURE_COPY),
        (&[(760, 540), (760, 340), (960, 340)], keys::BUILTIN_GESTURE_REFRESH),
    ];
    for (i, (path, want)) in cases.iter().enumerate() {
        t.pos = (960, 540);
        t.to(960, 540);
        t.down(B::Right);
        for &(x, y) in path.iter() {
            t.drag(x, y);
        }
        t.up(B::Right);
        // 假宿主只记录 shell 动作，这里看命中后显示的手势名
        assert_eq!(t.log.borrow().labels.last().map(String::as_str), Some(tr(want)), "第 {i} 个手势");
        assert!(t.replays().is_empty(), "第 {i} 个手势被当成了普通点击");
    }
}

#[test]
fn trail_arrows_and_names_are_independent() {
    for (names, arrows) in [(true, true), (false, false), (true, false), (false, true)] {
        let mut cfg = config(false);
        cfg.settings.label.show = names;
        cfg.settings.label.arrows = arrows;
        let arrows_on = arrows;
        let mut t = T::with_config(cfg);
        let case = format!("names={names} arrows={arrows}");
        t.to(500, 500);
        assert_eq!(t.down(B::Right), Verdict::Swallow);
        t.drag(700, 500); // → 不对应任何手势
        let live = t.log.borrow().labels.clone();
        assert_eq!(live.iter().any(|l| l == "→"), arrows_on, "{case} 画的过程中：{live:?}");
        assert_eq!(t.up(B::Right), Verdict::Swallow);
        let last = t.log.borrow().labels.last().cloned();
        let expected_end = match (names, arrows_on) {
            (true, true) => Some("未识别  →"),
            (true, false) => Some("未识别"),
            (false, _) => last.as_deref().filter(|l| *l == "→"), // 不显示结束提示
        };
        assert_eq!(last.as_deref(), expected_end, "{case} 结束时");
        // 对上手势：显示手势名时显示名称，否则（开着箭头时）显示箭头
        t.log.borrow_mut().labels.clear();
        t.to(500, 500);
        t.down(B::Right);
        t.drag(500, 700);
        let live = t.log.borrow().labels.clone();
        assert_eq!(live.iter().any(|l| l == "down"), names, "{case} 对上时：{live:?}");
        assert_eq!(live.iter().any(|l| l == "↓"), arrows_on && !names, "{case} 对上时：{live:?}");
        t.up(B::Right);
        assert_eq!(t.executed().last().map(String::as_str), Some("down"), "{case}");
    }
}

// #173：手腕带弧度地左划，再水平返回。前两格都被量化成 ↙。
fn curved_return(t: &mut T) {
    t.to(960, 540);
    t.down(B::Right);
    for i in 1..=320 {
        let y = (64.0 * (1.0 - (1.0 - i as f64 / 320.0).powi(4))).round() as i32;
        t.to(960 - i, 540 + y);
    }
    for i in 1..=320 {
        t.to(640 + i, 604);
    }
    assert_eq!(recognizer::arrows(&t.e.tracker.strokes()), "↙ ← →");
}

#[test]
fn curved_return_is_tolerated_once_on_release() {
    let mut cfg = config(false);
    let mut b = bind("backspace", vec![RIGHT, trace(&[50, 0, 0, 0, 50, 0])]);
    b.execute_on_match = true;
    cfg.scopes[0].bindings.push(b);
    let mut t = T::with_config(cfg);
    curved_return(&mut t);
    // 松手前就显示名称，但不提前执行
    assert_eq!(t.log.borrow().labels.last().unwrap(), "backspace");
    assert!(t.executed().is_empty());
    t.up(B::Right);
    assert_eq!(t.executed(), ["backspace"]);
    assert_eq!(t.log.borrow().labels.last().unwrap(), "backspace");
    assert!(t.replays().is_empty());
}

#[test]
fn curved_return_never_overrides_shape_or_uses_a_disabled_binding() {
    let mut cfg = config(false);
    let mut b = bind("backspace", vec![RIGHT, trace(&[50, 0, 0, 0, 50, 0])]);
    b.disabled = true;
    cfg.scopes[0].bindings.push(b);
    let shape = {
        let mut t = T::with_config(cfg.clone());
        curved_return(&mut t);
        let shape = Step::shape_from_samples(&[t.e.path.clone()]).unwrap();
        t.up(B::Right);
        assert!(t.executed().is_empty());
        shape
    };
    cfg.scopes[0].bindings.last_mut().unwrap().disabled = false;
    cfg.scopes[0].bindings.push(bind("shape", vec![RIGHT, shape]));
    let mut t = T::with_config(cfg);
    curved_return(&mut t);
    t.up(B::Right);
    assert_eq!(t.executed(), ["shape"]);
}

#[test]
fn curved_return_respects_explicit_binding_and_ambiguity() {
    let mut cfg = config(false);
    let pattern = vec![RIGHT, trace(&[50, 0, 0, 0, 50, 0])];
    cfg.scopes[0].bindings.push(bind("backspace", pattern.clone()));
    cfg.scopes[0].bindings.push(bind("other", pattern));
    {
        let mut t = T::with_config(cfg.clone());
        curved_return(&mut t);
        t.up(B::Right);
        assert!(t.executed().is_empty(), "容错后有多个匹配，不能猜");
    }
    cfg.scopes[0].bindings.pop();
    // 用户确实绑定了 ↙←→，即使三段长度比例偏差过大，也不能误触发退格。
    cfg.scopes[0].bindings.push(bind("three", vec![RIGHT, trace(&[100, 0, 50, 50, 0, 50, 50, 50])]));
    {
        let mut t = T::with_config(cfg.clone());
        curved_return(&mut t);
        t.up(B::Right);
        assert!(t.executed().is_empty());
    }
    cfg.scopes[0].bindings.pop();
    cfg.scopes[0].bindings.push(bind("explicit", vec![RIGHT, trace(&[550, 0, 450, 100, 0, 100, 500, 100])]));
    let mut t = T::with_config(cfg);
    curved_return(&mut t);
    t.up(B::Right);
    assert_eq!(t.executed(), ["explicit"]);
}

#[test]
fn curved_return_with_modifier_does_not_fall_back_to_the_plain_gesture() {
    let mut cfg = config(false);
    cfg.scopes[0].bindings.push(bind("backspace", vec![RIGHT, trace(&[50, 0, 0, 0, 50, 0])]));
    // 按住 Ctrl 时用户确实绑定了 ↙←→，只是这次比例偏差过大没命中
    cfg.scopes[0].bindings.push(bind("ctrl_three", vec![RIGHT, press(PatternKey::Keyboard(0x11)), trace(&[100, 0, 50, 50, 0, 50, 50, 50])]));
    let mut t = T::with_config(cfg);
    *t.mods.borrow_mut() = vec![0x11];
    curved_return(&mut t);
    t.up(B::Right);
    assert!(t.executed().is_empty(), "不能降级到不带 Ctrl 的退格");
}

#[test]
fn corner_label_follows_raw_points_within_one_grid() {
    let mut cfg = config(false);
    cfg.scopes[0].bindings.push(bind("right_up", vec![RIGHT, trace(&[0, 50, 50, 50, 50, 0])]));
    let mut t = T::with_config(cfg);
    t.to(960, 540);
    t.down(B::Right);
    for x in (965..=1020).step_by(5) {
        t.to(x, 540);
    }
    // 拐回、上提都在原来分段的一格以内：只有按拐点分段能看出 →↑
    for (x, y) in [(1015, 548), (1010, 555), (1005, 560), (1005, 550), (1005, 540), (1005, 530), (1005, 520)] {
        t.to(x, y);
    }
    assert_eq!(t.log.borrow().labels.last().unwrap(), "right_up");
    assert!(t.executed().is_empty(), "拐点分段命中只在松手时执行");
    t.up(B::Right);
    assert_eq!(t.executed(), ["right_up"]);
}

/// #151：画的过程中，提示要跟着最后一段变长重新匹配，而不是停在上一个手势或箭头上。
#[test]
fn live_label_follows_the_growing_last_segment() {
    let mut cfg = config(false);
    let g = &mut cfg.scopes[0].bindings;
    g.push(bind("forward", vec![RIGHT, trace(&[0, 0, 50, 0])]));
    g.push(bind("refresh", vec![RIGHT, trace(&[0, 0, 50, 0, 50, 50])]));
    g.push(bind("topmost", vec![RIGHT, trace(&[0, 50, 0, 0, 50, 0, 0, 0])]));
    let mut t = T::with_config(cfg);

    // 刷新 = → ↓：画完 ↓ 之前显示“forward”没问题，画完 ↓ 后应显示“refresh”
    t.to(300, 300);
    assert_eq!(t.down(B::Right), Verdict::Swallow);
    t.drag(500, 300);
    assert_eq!(t.log.borrow().labels.last().map(String::as_str), Some("forward"));
    t.drag(500, 500);
    assert_eq!(t.log.borrow().labels.last().map(String::as_str), Some("refresh"), "画完 ↓ 还停在上一个手势：{:?}", t.log.borrow().labels);
    t.up(B::Right);
    assert_eq!(t.executed().last().map(String::as_str), Some("refresh"));

    // 窗口置顶 = ↑ → ←：← 刚出现时比例还不对，画够长后应显示“topmost”
    t.log.borrow_mut().labels.clear();
    t.to(300, 500);
    t.down(B::Right);
    t.drag(300, 300);
    t.drag(500, 300);
    t.drag(300, 300);
    assert_eq!(t.log.borrow().labels.last().map(String::as_str), Some("topmost"), "画完 ← 仍显示箭头：{:?}", t.log.borrow().labels);
    t.up(B::Right);
    assert_eq!(t.executed().last().map(String::as_str), Some("topmost"));
}

// ---------------------------------------------------------------- 按住左键 + 键（#163）

const LEFT: Step = Step::Press { key: PatternKey::Mouse(B::Left) };
fn kb(vk: u16) -> Step {
    press(PatternKey::Keyboard(vk))
}
const VK_B: u16 = 0x42;
const VK_E: u16 = 0x45;
const VK_W: u16 = 0x57;
const VK_1: u16 = 0x31;
const VK_Q: u16 = 0x51;

fn left_config() -> Config {
    let mut cfg = config(false);
    cfg.scopes[0].bindings.extend([
        bind("bing", vec![LEFT, kb(VK_B)]),
        bind("e", vec![LEFT, kb(VK_E)]),
        bind("ew", vec![LEFT, kb(VK_E), kb(VK_W)]),
        bind("11", vec![LEFT, kb(VK_1), kb(VK_1)]),
    ]);
    cfg
}

#[test]
fn left_keys_disabled_without_bindings() {
    let mut t = T::new(false);
    assert_eq!(t.down(B::Left), Verdict::Pass);
    assert_eq!(t.tap(VK_B), (Verdict::Pass, Verdict::Pass));
    assert_eq!(t.up(B::Left), Verdict::Pass);
    assert!(t.executed().is_empty() && t.releases().is_empty());
}

#[test]
fn left_plus_key_runs_on_release_then_releases() {
    let mut t = T::with_config(left_config());
    assert_eq!(t.down(B::Left), Verdict::Pass, "左键按下从不拦截");
    t.drag(1100, 600); // 按住拖动后再按键也行
    assert_eq!(t.tap(VK_B), (Verdict::Swallow, Verdict::Swallow));
    assert!(t.executed().is_empty(), "松开左键才执行");
    assert_eq!(t.up(B::Left), Verdict::Swallow, "抬起先拦下，交给平台补发");
    assert_eq!(t.executed(), ["bing"]);
    assert_eq!(t.releases(), [B::Left]);
    // 普通点击不受影响
    assert_eq!(t.down(B::Left), Verdict::Pass);
    assert_eq!(t.up(B::Left), Verdict::Pass);
    assert_eq!(t.executed(), ["bing"]);
}

#[test]
fn left_keys_sequences_match_whole_on_release() {
    let mut t = T::with_config(left_config());
    t.down(B::Left);
    t.tap(VK_E);
    t.tap(VK_W);
    t.up(B::Left);
    t.down(B::Left);
    t.tap(VK_E);
    t.up(B::Left);
    assert_eq!(t.executed(), ["ew", "e"]);

    // 同键连按两次 = 11；按住 1 不放的自动重复不算第二次
    t.down(B::Left);
    assert_eq!(t.key(VK_1), Verdict::Swallow);
    assert_eq!(t.key(VK_1), Verdict::Swallow, "自动重复照样吞");
    assert_eq!(t.key(VK_1), Verdict::Swallow);
    assert_eq!(t.key_up(VK_1), Verdict::Swallow);
    assert_eq!(t.up(B::Left), Verdict::Pass, "只按了一次 1，不匹配 11");
    t.down(B::Left);
    t.tap(VK_1);
    t.tap(VK_1);
    assert_eq!(t.up(B::Left), Verdict::Swallow);
    assert_eq!(t.executed(), ["ew", "e", "11"]);
}

#[test]
fn left_keys_pass_unrelated_and_modifiers() {
    let mut t = T::with_config(left_config());
    t.down(B::Left);
    assert_eq!(t.tap(0x58), (Verdict::Pass, Verdict::Pass), "没配置的键放行");
    for vk in [0x10, 0x11, 0xA0, 0xA2, 0x5B] {
        assert_eq!(t.tap(vk), (Verdict::Pass, Verdict::Pass), "修饰键 {vk:#x} 放行");
    }
    assert_eq!(t.up(B::Left), Verdict::Pass);
    // 前缀吞下后最终没匹配上：左键照常放行，不执行
    t.down(B::Left);
    assert_eq!(t.tap(VK_1), (Verdict::Swallow, Verdict::Swallow), "11 的前缀");
    assert_eq!(t.tap(VK_B), (Verdict::Pass, Verdict::Pass), "1 之后的 B 接不上");
    assert_eq!(t.up(B::Left), Verdict::Pass, "只按了一个 1，没匹配");
    assert!(t.executed().is_empty() && t.releases().is_empty());
    // 已按 E 又按到接不上的 Q：放行 Q，这次作废，提示清掉，之后能接上的 B 也不再拦截，松开不执行 e（#204）
    t.down(B::Left);
    assert_eq!(t.tap(VK_E), (Verdict::Swallow, Verdict::Swallow));
    assert_eq!(t.tap(VK_Q), (Verdict::Pass, Verdict::Pass));
    assert!(t.log.borrow().shown.is_none());
    assert_eq!(t.tap(VK_B), (Verdict::Pass, Verdict::Pass));
    assert_eq!(t.up(B::Left), Verdict::Pass);
    assert!(t.executed().is_empty());
}

#[test]
fn left_keys_ignore_invalid_left_patterns() {
    let mut cfg = left_config();
    // 旧版导入的“左键 + R + 轨迹”不会触发，不能为它吞下 R
    cfg.scopes[0].bindings.push(bind("legacy", vec![LEFT, kb(0x52), trace(&DOWN)]));
    let mut t = T::with_config(cfg);
    t.down(B::Left);
    assert_eq!(t.tap(0x52), (Verdict::Pass, Verdict::Pass));
    assert_eq!(t.up(B::Left), Verdict::Pass);
}

#[test]
fn left_keys_time_out_without_first_key() {
    let mut t = T::with_config(left_config());
    t.down(B::Left);
    t.e.left_hold.as_mut().unwrap().started -= LEFT_KEYS_TIMEOUT + Duration::from_millis(10);
    assert_eq!(t.tap(VK_B), (Verdict::Pass, Verdict::Pass), "超时后不再拦截");
    assert_eq!(t.up(B::Left), Verdict::Pass);
    assert!(t.executed().is_empty());

    // 时限内按了第一个键，之后再慢也能继续
    t.down(B::Left);
    t.tap(VK_E);
    t.e.left_hold.as_mut().unwrap().started -= LEFT_KEYS_TIMEOUT + Duration::from_millis(10);
    assert_eq!(t.tap(VK_W), (Verdict::Swallow, Verdict::Swallow));
    t.up(B::Left);
    assert_eq!(t.executed(), ["ew"]);
}

#[test]
fn left_keys_respect_disabled_apps_and_fullscreen() {
    let mut cfg = left_config();
    let mut off = cfg.scopes[0].clone();
    off.id = "chrome".into();
    off.kind = ScopeKind::App;
    off.app = Some(AppMatch::new("chrome.exe"));
    off.disabled = true;
    off.bindings.clear();
    cfg.scopes.push(off);
    let mut t = T::with_config(cfg);
    t.down(B::Left);
    assert_eq!(t.tap(VK_B), (Verdict::Pass, Verdict::Pass), "禁用手势的程序里不拦");
    t.up(B::Left);
    drop(t); // 先释放语言锁，再建下一个引擎

    let mut t = T::with_config(left_config());
    t.fullscreen(Some("game.exe"));
    t.down(B::Left);
    assert_eq!(t.tap(VK_B), (Verdict::Pass, Verdict::Pass), "全屏暂停时不拦");
    t.up(B::Left);
    assert!(t.executed().is_empty());
}

#[test]
fn left_hold_then_right_click_runs_without_context_menu() {
    let mut cfg = left_config();
    cfg.scopes[0].bindings.push(bind("copy", vec![LEFT, RIGHT]));
    let mut t = T::with_config(cfg);
    // 拖选文字时点一下右键（#190）
    assert_eq!(t.down(B::Left), Verdict::Pass);
    t.drag(1100, 600);
    assert_eq!(t.down(B::Right), Verdict::Swallow, "右键按下不开始右键手势");
    assert_eq!(t.up(B::Right), Verdict::Swallow, "抬起也吞，不弹右键菜单");
    assert!(t.executed().is_empty(), "松开左键才执行");
    assert_eq!(t.up(B::Left), Verdict::Swallow);
    assert_eq!(t.executed(), ["copy"]);
    assert_eq!(t.releases(), [B::Left]);
    assert!(t.replays().is_empty(), "不补发右键单击");

    // 先松开左键、再松开右键：右键抬起照样吞
    t.down(B::Left);
    t.down(B::Right);
    assert_eq!(t.up(B::Left), Verdict::Swallow);
    assert_eq!(t.up(B::Right), Verdict::Swallow);
    assert_eq!(t.executed(), ["copy", "copy"]);

    // 拖选超过 3 秒才点右键也认：超时只针对键盘键
    t.down(B::Left);
    t.e.left_hold.as_mut().unwrap().started -= LEFT_KEYS_TIMEOUT + Duration::from_millis(10);
    assert_eq!(t.down(B::Right), Verdict::Swallow);
    t.up(B::Right);
    t.up(B::Left);
    assert_eq!(t.executed(), ["copy", "copy", "copy"]);
}

#[test]
fn right_click_during_left_hold_passes_without_binding() {
    let mut t = T::with_config(left_config());
    t.down(B::Left);
    assert_eq!(t.down(B::Right), Verdict::Swallow, "没有左键 + 右键手势：照旧开始右键捕获");
    assert_eq!(t.up(B::Right), Verdict::Swallow);
    assert_eq!(t.replays().last(), Some(&(B::Right, true)), "补发右键单击");
    assert_eq!(t.up(B::Left), Verdict::Pass);
    assert!(t.executed().is_empty());
}

#[test]
fn right_gestures_unaffected_by_left_keys() {
    let mut t = T::with_config(left_config());
    assert_eq!(t.down(B::Right), Verdict::Swallow);
    t.drag(960, 740);
    assert_eq!(t.up(B::Right), Verdict::Swallow);
    assert_eq!(t.executed(), ["down"]);
    // 右键单击照常补发
    t.to(500, 500);
    t.down(B::Right);
    t.up(B::Right);
    assert_eq!(t.replays().last(), Some(&(B::Right, true)));
}

// ---------------------------------------------------------------- 在当前程序中禁用手势（#162）

#[test]
fn disable_here_adds_disabled_app_scope_to_config_file() {
    let mut cfg = config(false);
    let mut b = bind("off", vec![RIGHT, trace(&DOWN)]);
    b.action = Action::Preset { id: "mousetroke.disable_here".into(), params: Default::default() };
    let mut left = bind("off-left", vec![LEFT, kb(VK_B)]);
    left.action = b.action.clone();
    cfg.scopes[0].bindings = vec![b, left];
    let path = std::env::temp_dir().join(format!("mousetroke-disable-here-{}.json", std::process::id()));
    cfg.save(&path).unwrap();
    let mut t = T::with_config(cfg);
    t.e.watch = Some(ConfigWatch::new(path.clone()));

    // 左键 + 键也要走到这里（这条路径不经过 run_binding）
    t.down(B::Left);
    t.tap(VK_B);
    assert_eq!(t.up(B::Left), Verdict::Swallow);
    assert_eq!(t.releases(), vec![B::Left], "照常补发左键抬起");
    let saved = Config::load(&path).unwrap();
    let app = saved.scopes.iter().find(|s| s.kind == ScopeKind::App).expect("加了程序作用域");
    assert!(app.disabled);
    assert!(matcher::exe_matches(&app.app.as_ref().unwrap().exe, r"C:\app\chrome.exe"));
    assert!(t.executed().is_empty(), "不交给平台执行");
    // 引擎自己写的改动热加载时不再提示“配置已更新”，免得顶掉“已禁用”的提示
    assert!(matches!(t.e.poll_config(), Some(Reload::Applied { quiet: true, .. })));

    // 再触发一次不会重复添加
    t.e.apply_config(saved.clone());
    t.e.cfg.scopes.retain(|s| s.kind != ScopeKind::App); // 模拟引擎还没热加载
    t.down(B::Right);
    t.drag(960, 940);
    t.up(B::Right);
    let again = Config::load(&path).unwrap();
    assert_eq!(again.scopes.iter().filter(|s| s.kind == ScopeKind::App).count(), 1);

    // 从弹出菜单里选中：平台交回引擎，效果相同
    let action = Action::Preset { id: "mousetroke.disable_here".into(), params: Default::default() };
    assert!(is_engine_action(&action));
    let target = Target { wid: 1, pid: 1, exe: Some(r"C:\app\menu.exe".into()), is_desktop: false, class: String::new(), keep_focus: false };
    t.e.run_engine_action(&action, Some(target), Vars::new(), (0, 0));
    let from_menu = Config::load(&path).unwrap();
    assert!(from_menu.scopes.iter().any(|s| s.disabled && s.app.as_ref().is_some_and(|m| matcher::exe_matches(&m.exe, r"C:\app\menu.exe"))));
    // 提示队列是全局的：清掉，免得被后面的测试取到
    TOASTS.lock().unwrap().clear();
    std::fs::remove_file(&path).unwrap();
}

/// 触发角的按键发给当前前台窗口，不先激活角落下的窗口（#166）；普通手势仍先激活鼠标下的窗口（#159）。
#[test]
fn edge_actions_keep_focus_other_gestures_activate() {
    let mut t = T::new(false);
    t.dwell(0, 1079); // 左下角 = start
    t.to(960, 540);
    t.down(B::Right);
    t.drag(960, 740);
    t.up(B::Right);
    assert_eq!(t.executed(), ["start", "down"]);
    assert_eq!(t.log.borrow().keep_focus, [true, false]);

    // 从边缘开始、回落到普通的 右键+滚轮：照常先激活
    drop(t);
    let mut t = T::new(true);
    t.dwell(960, 0);
    t.down(B::Right);
    t.wheel(1);
    t.up(B::Right);
    assert_eq!(t.executed(), ["next_tab"]);
    assert_eq!(t.log.borrow().keep_focus, [false]);
}

/// 连续滚轮调亮度时每格一条提示：只显示最新的一条，不逐条排队（#166）。
#[test]
fn toast_tick_shows_only_the_newest_toast() {
    let mut t = T::new(false);
    TOASTS.lock().unwrap().clear();
    for v in ["亮度 40%", "亮度 50%", "亮度 60%"] {
        push_toast(v.into(), 900);
    }
    t.e.toast_tick();
    assert_eq!(t.log.borrow().labels, ["亮度 60%"]);
    assert!(TOASTS.lock().unwrap().is_empty());
}

/// 边缘手势执行后鼠标停在边上不动：提示到时间就消失，捕获还在，接着滚动照样触发并重新提示（#315）。
#[test]
fn edge_hit_label_expires_while_the_pointer_stays() {
    let mut cfg = config(false);
    cfg.settings.label.hold_ms = 300;
    let mut t = T::with_config(cfg);
    t.dwell(960, 0);
    for count in 1..=2 {
        t.wheel(-1);
        assert_eq!(t.executed().len(), count);
        assert_eq!(t.log.borrow().shown.as_deref(), Some("vol_up"));
        std::thread::sleep(Duration::from_millis(320));
        t.e.toast_tick();
        assert_eq!(t.log.borrow().shown, None);
        assert!(t.e.capture.is_some(), "边缘捕获要保留");
    }
}

/// 预设、系统功能键和只有音量键的按键序列都算调音量；混了别的键、静音不算（#315）。
#[test]
fn volume_actions_are_recognized_in_every_form() {
    let keys = |k: &str| Action::KeySequence { keys: k.into(), mode: Default::default(), secured: false };
    let preset = |id: &str| Action::Preset { id: id.into(), params: Default::default() };
    let system = |k: &str| Action::SystemKey { key: k.into(), step: None };
    for a in [keys("{VOLUME_UP 2}"), keys("{VOLUME_DOWN}{VOLUME_DOWN}"), preset("media.volume_down"), system("VOLUME_UP")] {
        assert!(adjusts_volume(&a), "{a:?}");
    }
    for a in [keys("{VOLUME_MUTE}"), keys("{VOLUME_UP 2}a"), keys("^{VOLUME_UP}"), keys(""), preset("media.mute"), system("MUTE")] {
        assert!(!adjusts_volume(&a), "{a:?}");
    }
}

/// 副屏看不到 Windows 的音量条：手势名换成音量，连续调时跟着更新；读不到音量时显示手势名，主屏、隐藏提示时不变（#315）。
#[test]
fn volume_label_shows_the_level_off_the_primary_screen() {
    let run = |x: i32, hide: bool| {
        let mut cfg = config(false);
        let mut b = bind("音量加", vec![RIGHT, press(PatternKey::Wheel(-1))]);
        b.action = Action::KeySequence { keys: "{VOLUME_UP 2}".into(), mode: Default::default(), secured: false };
        b.hide_label = hide;
        let mut down = bind("音量减", vec![RIGHT, press(PatternKey::Wheel(1))]);
        down.action = Action::SystemKey { key: "VOLUME_DOWN".into(), step: None };
        cfg.scopes[0].bindings.retain(|b| b.name != "next_tab");
        cfg.scopes[0].bindings.extend([b, down]);
        let mut t = T::with_screens(cfg, vec![(0, 0, 1920, 1080), (1920, 0, 1920, 1080)]);
        t.to(x, 540);
        t.down(B::Right);
        t.wheel(-1);
        t
    };
    let shown = |t: &T| t.log.borrow().shown.clone();

    let mut t = run(2900, false);
    assert_eq!(shown(&t).as_deref(), None, "还没读到音量，先不闪手势名");
    t.e.show_volume(Some(46));
    assert_eq!(shown(&t).as_deref(), Some("46%"));
    t.wheel(-1);
    assert_eq!(shown(&t).as_deref(), Some("46%"), "等新数字时不变");
    t.wheel(1);
    assert_eq!(shown(&t).as_deref(), Some("46%"), "换方向也不变");
    t.e.show_volume(Some(44));
    assert_eq!(shown(&t).as_deref(), Some("44%"));
    t.wheel(-1);
    t.e.show_volume(Some(80));
    t.up(B::Right);
    assert_eq!(shown(&t).as_deref(), Some("80%"), "松开后照常停留");
    t.down(B::Right);
    t.wheel(-1);
    assert_eq!(shown(&t).as_deref(), Some("80%"), "停留期内再次触发也不闪回");
    let hide = |t: &mut T, on| t.e.cfg.scopes[0].bindings.iter_mut().for_each(|b| b.hide_label = on);
    hide(&mut t, true);
    t.wheel(1);
    t.e.show_volume(Some(98));
    assert_eq!(shown(&t).as_deref(), Some("80%"), "隐藏提示的手势不更新上一条提示");
    hide(&mut t, false);
    t.wheel(-1);
    push_toast("已复制".into(), 900);
    t.e.toast_tick();
    let deadline = t.e.label_deadline;
    t.e.show_volume(Some(98));
    assert_eq!(shown(&t).as_deref(), Some("已复制"), "晚到的音量不盖掉普通提示");
    assert_eq!(t.e.label_deadline, deadline);
    drop(t);

    let mut t = run(2900, false);
    t.e.show_volume(None);
    assert_eq!(shown(&t).as_deref(), Some("音量加"), "读不到音量");
    drop(t);

    // 彩蛋：到头后继续调，数字往 200 / -100 走（音量加每次 4，音量减每次 2），走满放动画并结束手势
    for (limit, d, step, full) in [(100, -1, 4, "200%"), (0, 1, -2, "-100%")] {
        let mut t = run(2900, false);
        let is = |t: &T, v: i32, why: &str| assert_eq!(shown(t), Some(format!("{v}%")), "{limit}: {why}");
        let fill = |t: &mut T| (0..60).for_each(|_| assert_eq!(t.wheel(d), Verdict::Swallow));
        t.e.show_volume(Some(50));
        t.wheel(d);
        t.wheel(d);
        is(&t, 50, "还没读到新音量");
        t.e.show_volume(Some(limit as u8));
        is(&t, limit, "刚到头不算");
        t.wheel(d);
        is(&t, limit + step, "到头后继续调");
        t.e.show_volume(Some(limit as u8));
        is(&t, limit + step, "晚到的读数不影响");
        t.wheel(-d);
        is(&t, limit, "反方向立即退出");
        t.wheel(d);
        is(&t, limit, "反方向之后还没读到新音量，不算到头");
        t.e.show_volume(Some(limit as u8));
        let before = t.log.borrow().actions.len();
        fill(&mut t);
        assert_eq!(t.log.borrow().actions.len() - before, (100 / step.unsigned_abs()) as usize, "走满后的滚轮吞掉、不再调音量");
        assert_eq!(t.log.borrow().eggs, [full], "只放一次");
        t.e.show_volume(Some(limit as u8));
        assert_eq!(shown(&t), None, "晚到的读数不会让提示又出现");
        assert_eq!(t.up(B::Right), Verdict::Swallow);
        assert!(t.replays().is_empty(), "松开不弹右键菜单");
        t.down(B::Right);
        t.wheel(d);
        assert_eq!(shown(&t), None, "松开后重新开始，先读真实音量");
        t.e.show_volume(Some(limit as u8));
        fill(&mut t);
        assert_eq!(t.log.borrow().eggs, [full, full], "可以再次触发");
        // 走到一半按 Esc 取消，不带进下一次
        t.up(B::Right);
        t.down(B::Right);
        t.wheel(d);
        t.e.show_volume(Some(limit as u8));
        t.wheel(d);
        t.key(0x1B);
        t.up(B::Right);
        t.down(B::Right);
        t.wheel(d);
        assert_eq!(shown(&t), None);
    }
    // 贴边滚（没按键）：动画期间的滚轮吞掉、不调音量，放完恢复
    let mut cfg = config(false);
    let edge = cfg.scopes[0].bindings.iter_mut().find(|b| b.name == "vol_up").unwrap();
    edge.action = Action::SystemKey { key: "VOLUME_UP".into(), step: Some(50) };
    let mut t = T::with_screens(cfg, vec![(0, 0, 1920, 1080), (1920, 0, 1920, 1080)]);
    t.dwell(2900, 0);
    t.wheel(-1);
    t.e.show_volume(Some(100));
    (0..5).for_each(|_| assert_eq!(t.wheel(-1), Verdict::Swallow));
    assert_eq!((t.log.borrow().actions.len(), t.log.borrow().eggs.len()), (3, 1));
    t.e.capture.as_mut().unwrap().wheel_off_until = Some(Instant::now());
    t.wheel(-1);
    assert_eq!(t.log.borrow().actions.len(), 4);
    drop(t);
    // 在边上按住右键滚到走满，移到屏幕中间才松开：不再算贴边，滚轮交给程序
    let mut cfg = config(false);
    let mut up = bind("音量加", vec![Step::Edge { edge: TOP }, RIGHT, press(PatternKey::Wheel(-1))]);
    up.action = Action::SystemKey { key: "VOLUME_UP".into(), step: Some(50) };
    cfg.scopes[0].bindings.push(up);
    let mut t = T::with_screens(cfg, vec![(0, 0, 1920, 1080), (1920, 0, 1920, 1080)]);
    t.dwell(2900, 0);
    t.down(B::Right);
    t.wheel(-1);
    t.e.show_volume(Some(100));
    (0..3).for_each(|_| assert_eq!(t.wheel(-1), Verdict::Swallow));
    assert_eq!((t.log.borrow().actions.len(), t.log.borrow().eggs.len()), (3, 1));
    t.to(2900, 540);
    assert_eq!(t.up(B::Right), Verdict::Swallow);
    assert_eq!(t.wheel(-1), Verdict::Pass);
    drop(t);
    // 按住左键滚到走满后暂停，暂停期间松开左键：恢复后滚轮照常交给程序
    let mut cfg = config(false);
    let mut up = bind("音量加", vec![LEFT, press(PatternKey::Wheel(-1))]);
    up.action = Action::SystemKey { key: "VOLUME_UP".into(), step: Some(50) };
    cfg.scopes[0].bindings.push(up);
    let mut t = T::with_screens(cfg, vec![(0, 0, 1920, 1080), (1920, 0, 1920, 1080)]);
    t.to(2900, 540);
    t.down(B::Left);
    t.wheel(-1);
    t.e.show_volume(Some(100));
    (0..3).for_each(|_| assert_eq!(t.wheel(-1), Verdict::Swallow));
    assert_eq!((t.log.borrow().actions.len(), t.log.borrow().eggs.len()), (3, 1));
    t.e.set_paused(true);
    assert_eq!(t.up(B::Left), Verdict::Pass);
    t.e.set_paused(false);
    assert_eq!(t.wheel(-1), Verdict::Pass);
    drop(t);
    let mut t = run(960, false);
    t.e.show_volume(Some(100));
    for _ in 0..60 {
        t.wheel(-1);
    }
    assert_eq!((shown(&t).as_deref(), t.log.borrow().eggs.len()), (Some("音量加"), 0), "主屏没有彩蛋");
    drop(t);

    // 在主屏按下，移到副屏才调：音量显示在副屏
    let mut t = run(1915, false);
    t.to(1922, 540);
    t.wheel(-1);
    t.e.show_volume(Some(46));
    assert_eq!((shown(&t).as_deref(), t.log.borrow().volume_at), (Some("46%"), Some((2880, 864))));
    drop(t);

    for (x, hide, expected) in [(960, false, Some("音量加")), (2900, true, None)] {
        let mut t = run(x, hide);
        t.e.show_volume(Some(46));
        assert_eq!(shown(&t).as_deref(), expected, "x={x} hide={hide}");
    }
}

/// 按住修饰键再按右键画：优先匹配“右键 + 修饰键”的手势，修饰键不分左右；
/// 没有这样的手势时照旧按不带修饰键匹配；按着不放的自动重复不算新键（#72）。
#[test]
fn modifiers_held_before_the_trigger_select_modifier_gestures() {
    let mut cfg = config(false);
    // 设置界面录下的是左 Ctrl（0xA2）
    cfg.scopes[0].bindings.push(bind("ctrl_down", vec![RIGHT, press(PatternKey::Keyboard(0xA2)), trace(&DOWN)]));
    let mut t = T::with_config(cfg);
    let gesture = |t: &mut T, mods: &[u16], repeat: Option<u16>| {
        *t.mods.borrow_mut() = mods.to_vec();
        t.to(960, 540);
        t.down(B::Right);
        if let Some(vk) = repeat {
            t.key(vk);
        }
        t.drag(960, 740);
        t.up(B::Right);
    };
    gesture(&mut t, &[0x11], None);
    gesture(&mut t, &[0x11], Some(0xA3)); // 右 Ctrl 的自动重复
    gesture(&mut t, &[], None);
    gesture(&mut t, &[0x10], None); // 没有 Shift 手势：照旧，执行前同样松开 Shift
    assert_eq!(t.e.handle(InputEvent::KeyUp(0x10)), Verdict::Swallow);
    assert_eq!(t.executed(), ["ctrl_down", "ctrl_down", "down", "down"]);
    // 右键单击照常补发
    *t.mods.borrow_mut() = vec![0x11];
    t.down(B::Right);
    t.up(B::Right);
    assert_eq!(t.replays(), [(B::Right, true)]);

    // 只有修饰键 + 单击（StrokesPlus 默认的 Shift+右键单击）
    drop(t);
    let mut cfg = config(false);
    cfg.scopes[0].bindings.push(bind("shift_click", vec![RIGHT, press(PatternKey::Keyboard(0x10))]));
    let mut t = T::with_config(cfg);
    *t.mods.borrow_mut() = vec![0x10];
    t.down(B::Right);
    t.up(B::Right);
    assert_eq!(t.executed(), ["shift_click"]);
    assert!(t.replays().is_empty());
}

#[test]
fn modifier_gesture_waits_for_the_wheel_past_the_drag_timeout() {
    let mut cfg = config(false);
    cfg.scopes[0].bindings.push(bind("alt_wheel", vec![RIGHT, press(PatternKey::Keyboard(0x12)), press(PatternKey::Wheel(-1))]));
    let mut t = T::with_config(cfg);
    *t.mods.borrow_mut() = vec![0x12];
    t.to(960, 540);
    t.down(B::Right);
    t.key(0xA4); // 按住 Alt 的自动重复
    // 伸手去拨滚轮超过了“按住不动”超时，手抖了一下也不交还原生拖拽
    t.e.capture.as_mut().unwrap().started = Instant::now() - Duration::from_secs(2);
    assert_eq!(t.to(961, 540), Verdict::Pass);
    assert!(t.replays().is_empty());
    assert_eq!(t.wheel(-1), Verdict::Swallow);
    // 执行前已松开 Alt：之后的自动重复和物理抬起都吞掉
    assert_eq!(t.e.handle(InputEvent::KeyDown(0x12)), Verdict::Swallow);
    assert_eq!(t.wheel(-1), Verdict::Swallow);
    t.up(B::Right);
    assert_eq!(t.executed(), ["alt_wheel", "alt_wheel"]);
    assert!(t.replays().is_empty());
    assert_eq!(t.e.handle(InputEvent::KeyUp(0x12)), Verdict::Swallow);
    assert_eq!(t.e.handle(InputEvent::KeyUp(0x12)), Verdict::Pass);

    // 没有带 Shift 的手势：按住 Shift 照旧按超时交还原生拖拽
    *t.mods.borrow_mut() = vec![0x10];
    t.down(B::Right);
    t.e.capture.as_mut().unwrap().started = Instant::now() - Duration::from_secs(2);
    t.to(962, 540);
    assert_eq!(t.replays(), [(B::Right, false)]);
}

// ---------------------------------------------------------------- 按住触发键时按的键

#[test]
fn keys_that_continue_a_gesture_are_kept_from_the_app_while_the_trigger_is_held() {
    let mut cfg = config(false);
    cfg.scopes[0].bindings.extend([bind("r11", vec![RIGHT, kb(VK_1), kb(VK_1)]), bind("rb_down", vec![RIGHT, kb(VK_B), trace(&DOWN)])]);
    let mut t = T::with_config(cfg);
    t.down(B::Right);
    assert_eq!(t.tap(VK_1), (Verdict::Swallow, Verdict::Swallow), "接得上手势的键不能输入到程序里（会替换选中的文字）");
    assert_eq!(t.tap(VK_1), (Verdict::Swallow, Verdict::Swallow));
    t.up(B::Right);
    assert_eq!(t.executed(), ["r11"]);

    // 接不上任何手势的键照常输入；修饰键从不拦截
    t.down(B::Right);
    assert_eq!(t.tap(VK_W), (Verdict::Pass, Verdict::Pass));
    assert_eq!(t.tap(0x11), (Verdict::Pass, Verdict::Pass));
    t.up(B::Right);

    // 按着不放的自动重复与抬起也拦下
    t.down(B::Right);
    assert_eq!(t.key(VK_B), Verdict::Swallow);
    assert_eq!(t.key(VK_B), Verdict::Swallow, "自动重复");
    t.drag(960, 700);
    assert_eq!(t.key_up(VK_B), Verdict::Swallow);
    t.up(B::Right);
    assert_eq!(t.executed(), ["r11", "rb_down"]);
}

#[test]
fn left_hold_shows_keys_live_before_release() {
    let mut t = T::with_config(left_config());
    // 按住左键还没按键：不提示，不影响平常拖选
    t.down(B::Left);
    t.drag(1100, 600);
    assert!(t.log.borrow().labels.is_empty());
    // 按下 E：还有 e、ew 两个可能 → 显示已按的键（#204）
    t.tap(VK_E);
    let keys = t.log.borrow().labels.last().cloned().unwrap();
    assert!(keys.ends_with('E') && keys != "e", "{keys}");
    // 再按 W：只剩 ew 且已按完 → 显示手势名，松开左键执行
    t.tap(VK_W);
    assert_eq!(t.log.borrow().labels.last().map(String::as_str), Some("ew"));
    assert_eq!(t.up(B::Left), Verdict::Swallow);
    assert_eq!(t.executed(), ["ew"]);
    // 唯一的手势：按下即显示名称
    t.down(B::Left);
    t.tap(VK_B);
    assert_eq!(t.log.borrow().labels.last().map(String::as_str), Some("bing"));
    t.up(B::Left);
    // 没按完就松开：不执行，提示清掉
    t.down(B::Left);
    t.tap(VK_1);
    assert_eq!(t.up(B::Left), Verdict::Pass);
    assert!(t.e.live_label.is_none());
}

#[test]
fn hit_label_stays_for_configured_time() {
    let mut cfg = left_config();
    cfg.settings.label.hold_ms = 2000;
    let mut t = T::with_config(cfg);
    t.down(B::Left);
    t.tap(VK_B);
    t.up(B::Left);
    let left = t.e.label_deadline.unwrap().saturating_duration_since(Instant::now());
    assert!(left > Duration::from_millis(1500), "{left:?}");
    assert_eq!(t.log.borrow().shown.as_deref(), Some("bing"), "结束轨迹后手势名仍在屏幕上");
    // 超出范围按 3 秒算
    t.e.cfg.settings.label.hold_ms = 60_000;
    assert_eq!(t.e.hit_label(), Duration::from_secs(3));
}

/// 命中的手势名不跟着轨迹淡出一闪而过（#204）：右键手势、边角直接执行都留在屏幕上。
#[test]
fn hit_label_survives_trail_end() {
    let mut t = T::with_config(shape_config());
    t.e.cfg.settings.trail.fade_out = true;
    t.to(960, 540);
    t.down(B::Right);
    t.drag(960, 740);
    t.drag(1160, 740);
    t.up(B::Right);
    assert_eq!(t.executed(), ["close"]);
    assert!(t.log.borrow().shown.is_some(), "命中后手势名仍显示");
    // 停留期满由定时器清掉
    t.e.label_deadline = Some(Instant::now());
    t.e.toast_tick();
    assert!(t.log.borrow().shown.is_none());
}

/// 连续两次同一个左键手势：第二次按键时也要立即提示，不能因为上一次的同名标签还在停留而跳过（#204）。
#[test]
fn left_hold_live_label_repeats() {
    let mut t = T::with_config(left_config());
    for i in 0..2 {
        t.down(B::Left);
        let before = t.log.borrow().labels.len();
        t.tap(VK_B);
        assert_eq!(t.log.borrow().labels.len(), before + 1, "第 {i} 次按键时提示");
        assert_eq!(t.log.borrow().shown.as_deref(), Some("bing"));
        t.up(B::Left);
    }
    assert_eq!(t.executed(), ["bing", "bing"]);
}


/// 上一个手势的名称还在停留时画下一个不显示名称的手势：松开后不能把画的过程中的方向箭头当名称留着（#205 审查）。
#[test]
fn previous_hit_deadline_does_not_keep_arrows() {
    let mut cfg = shape_config();
    cfg.settings.label.arrows = true;
    for b in &mut cfg.scopes[0].bindings {
        b.hide_label = b.name == "close";
    }
    let mut t = T::with_config(cfg);
    t.e.label_deadline = Some(Instant::now() + Duration::from_secs(3)); // 上一个手势的名称还在停留
    t.to(960, 540);
    t.down(B::Right);
    t.drag(960, 740);
    t.drag(1160, 740);
    assert!(t.log.borrow().shown.is_some(), "画的过程中显示方向");
    t.up(B::Right);
    assert_eq!(t.executed(), ["close"]);
    assert!(t.log.borrow().shown.is_none(), "{:?}", t.log.borrow().shown);
}

// ---------------------------------------------------------------- 侧键长按、短按（#209）

const X1: Step = Step::Press { key: PatternKey::Mouse(B::X1) };

fn long_press_config(bindings: Vec<Binding>) -> Config {
    let mut cfg = config(false);
    cfg.settings.long_press_ms = 150;
    cfg.settings.drag_timeout_ms = 100;
    cfg.scopes[0].bindings.extend(bindings);
    cfg
}

fn hold(t: &mut T, btn: B, ms: u64) {
    t.down(btn);
    std::thread::sleep(Duration::from_millis(ms));
    t.up(btn);
}

#[test]
fn side_button_short_and_long_press_run_their_own_bindings() {
    let mut t = T::with_config(long_press_config(vec![bind("short", vec![X1]), bind("long", vec![X1, Step::LongPress])]));
    hold(&mut t, B::X1, 0);
    hold(&mut t, B::X1, 200);
    assert_eq!(t.executed(), ["short", "long"]);
    assert!(t.replays().is_empty(), "命中就不补发侧键");
}

#[test]
fn long_press_alone_keeps_the_native_click_for_short_presses() {
    let mut t = T::with_config(long_press_config(vec![bind("long", vec![X1, Step::LongPress])]));
    hold(&mut t, B::X1, 0);
    assert!(t.executed().is_empty());
    assert_eq!(t.replays(), [(B::X1, true)], "短按照旧补发侧键（浏览器后退）");
    hold(&mut t, B::X1, 200);
    assert_eq!(t.executed(), ["long"]);
}

#[test]
fn slow_click_falls_back_to_the_short_press_binding() {
    let mut t = T::with_config(long_press_config(vec![bind("short", vec![X1])]));
    hold(&mut t, B::X1, 200);
    assert_eq!(t.executed(), ["short"], "没绑长按时，按久了也算短按");
}

#[test]
fn long_press_does_not_count_once_the_hold_continues_another_gesture() {
    let mut t = T::with_config(long_press_config(vec![
        bind("long", vec![X1, Step::LongPress]),
        bind("x1_k", vec![X1, kb(0x4B)]),
        bind("x1_down", vec![X1, trace(&DOWN)]),
    ]));
    t.down(B::X1);
    std::thread::sleep(Duration::from_millis(200));
    t.tap(0x4B);
    t.up(B::X1);
    t.to(960, 540);
    t.down(B::X1);
    std::thread::sleep(Duration::from_millis(200));
    t.drag(960, 700);
    t.up(B::X1);
    assert_eq!(t.executed(), ["x1_k", "x1_down"]);
}

#[test]
fn a_bound_long_press_survives_a_jitter_after_the_drag_timeout() {
    let mut t = T::with_config(long_press_config(vec![bind("long", vec![X1, Step::LongPress])]));
    t.down(B::X1);
    std::thread::sleep(Duration::from_millis(200));
    t.to(961, 540);
    t.up(B::X1);
    assert_eq!(t.executed(), ["long"]);
    assert!(t.replays().is_empty(), "绑了长按：手抖不交还原生");
}

#[test]
fn long_press_needs_a_side_button() {
    // 只有侧键能长按；右键的长按步骤不生效，右键单击照旧补发
    let mut t = T::with_config(long_press_config(vec![bind("r_long", vec![RIGHT, Step::LongPress])]));
    hold(&mut t, B::Right, 0);
    hold(&mut t, B::Right, 200);
    assert!(t.executed().is_empty());
}

#[test]
fn modifiers_count_for_short_and_long_press_whether_held_before_or_after_the_side_button() {
    let mut t = T::with_config(long_press_config(vec![
        bind("ctrl_short", vec![X1, kb(0x11)]),
        bind("ctrl_long", vec![X1, kb(0x11), Step::LongPress]),
    ]));
    // 先按 Ctrl 再按侧键（执行动作时假宿主会清空按住的修饰键，每次重设）
    for ms in [0, 200] {
        *t.mods.borrow_mut() = vec![0x11];
        hold(&mut t, B::X1, ms);
        t.key_up(0x11);
    }
    // 先按侧键再按 Ctrl
    for ms in [0, 200] {
        t.down(B::X1);
        t.key(0x11);
        std::thread::sleep(Duration::from_millis(ms));
        t.up(B::X1);
        t.key_up(0x11);
    }
    assert_eq!(t.executed(), ["ctrl_short", "ctrl_long", "ctrl_short", "ctrl_long"]);
}

#[test]
fn only_a_long_press_reachable_here_keeps_the_hold_from_the_system() {
    // 只在 Chrome 里绑了侧键长按，全局只绑 Ctrl + 侧键长按
    let mut cfg = long_press_config(vec![bind("ctrl_long", vec![X1, kb(0x11), Step::LongPress])]);
    let mut app = cfg.scopes[0].clone();
    app.kind = ScopeKind::App;
    app.app = Some(mousetroke_core::schema::AppMatch { exe: "chrome.exe".into(), win_class: None, win_title: None, regex: false, order: None });
    app.bindings = vec![bind("chrome_long", vec![X1, Step::LongPress])];
    cfg.scopes.push(app);
    let mut t = T::with_config(cfg);
    let jitter_hold = |t: &mut T| {
        t.down(B::X1);
        std::thread::sleep(Duration::from_millis(200));
        t.to(961, 540);
        t.up(B::X1);
        t.to(960, 540);
    };
    // 别的程序里按住（如按住说话）：超时照旧交还系统
    t.under("", Some("discord.exe"));
    jitter_hold(&mut t);
    assert_eq!(t.replays(), [(B::X1, false)]);
    // Chrome 里在等长按：不交还
    t.under("", Some("chrome.exe"));
    jitter_hold(&mut t);
    assert_eq!(t.executed(), ["chrome_long"]);
    assert_eq!(t.replays().len(), 1);
}

// ---------------------------------------------------------------- 手势列表面板（#210）

/// 全局手势加一个「显示手势列表」（右键 →），Chrome 有一个专属手势。
fn cheatsheet_config() -> Config {
    let mut cfg = config(false);
    // Linux 没有触发边角，这类手势不会列出：换成各平台都能触发的手势
    cfg.scopes[0].bindings[2] = bind("vol_up", vec![RIGHT, press(PatternKey::Wheel(-1))]);
    cfg.scopes[0].bindings[3] = bind("start", vec![RIGHT, trace(&[50, 0, 0, 0])]);
    let mut list = bind("list", vec![RIGHT, trace(&[0, 0, 50, 0])]);
    list.action = Action::Preset { id: mousetroke_core::cheatsheet::PRESET_ID.into(), params: Default::default() };
    cfg.scopes[0].bindings.push(list);
    let mut app = cfg.scopes[0].clone();
    app.id = "chrome".into();
    app.name = "Chrome".into();
    app.kind = ScopeKind::App;
    app.app = Some(AppMatch::new("chrome.exe"));
    app.bindings = vec![bind("app_up", vec![RIGHT, trace(&[0, 50, 0, 0])])];
    cfg.scopes.push(app);
    cfg
}

impl T {
    /// 右键向右画，触发「显示手势列表」。
    fn open_list(&mut self) {
        self.to(960, 540);
        self.down(B::Right);
        self.drag(1160, 540);
        self.up(B::Right);
    }
    fn panel(&self) -> Option<Panel> {
        self.log.borrow().panel.clone()
    }
    /// 移到面板第 k 个可见行的中间。
    fn hover_row(&mut self, k: usize) {
        let p = self.panel().expect("面板已显示");
        let (_, top) = p.rows()[k];
        self.to(p.origin.0 + 160, p.origin.1 + (top + 16.) as i32);
    }
    fn click(&mut self, btn: B) -> (Verdict, Verdict) {
        (self.down(btn), self.up(btn))
    }
}

#[test]
fn cheatsheet_opens_a_panel_and_runs_the_clicked_gesture_on_the_original_target() {
    let mut t = T::with_config(cheatsheet_config());
    t.open_list();
    assert!(t.executed().is_empty(), "显示列表本身不交给平台执行");
    let p = t.panel().expect("显示面板");
    assert_eq!(p.title, "Chrome");
    let names = |g: usize| p.sheet.groups[g].entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>();
    assert_eq!((names(0), names(1)), (vec!["app_up"], vec!["down", "next_tab", "vol_up", "start"]));
    assert_eq!(p.rows().len(), 1 + 1 + 4, "不超过名额：全部展开");
    // 光标挪到别的窗口上方再点：动作仍作用在打开列表时的程序上
    t.under("Notepad", Some(r"C:\Windows\notepad.exe"));
    assert_eq!(p.selected, Some(Row::Entry(0)), "默认选中第一条");
    let draws = t.log.borrow().panel_draws;
    t.hover_row(1);
    assert_eq!(t.panel().unwrap().selected, Some(Row::Header(1)));
    assert_eq!(t.log.borrow().panel_draws, draws + 1, "悬停换行时重画");
    t.hover_row(0);
    assert_eq!(t.click(B::Left), (Verdict::Swallow, Verdict::Swallow));
    assert_eq!(t.executed(), ["app_up"]);
    assert_eq!(t.log.borrow().targets.last().unwrap().as_deref(), Some(r"C:\app\chrome.exe"));
    assert!(t.panel().is_none(), "选中后关闭");
}

#[test]
fn panel_header_toggles_and_the_wheel_scrolls_only_over_the_panel() {
    let mut t = T::with_config(cheatsheet_config());
    t.open_list();
    t.hover_row(1);
    assert_eq!(t.panel().unwrap().selected, Some(Row::Header(1)));
    assert_eq!(t.click(B::Left), (Verdict::Swallow, Verdict::Swallow));
    assert_eq!(t.panel().unwrap().rows().len(), 1 + 1, "点组标题收起整组");
    t.click(B::Left);
    assert_eq!(t.panel().unwrap().rows().len(), 1 + 1 + 4, "再点展开");
    assert_eq!(t.wheel(1), Verdict::Swallow, "面板上的滚轮滚动面板");
    t.to(100, 100);
    assert_eq!(t.wheel(1), Verdict::Pass, "面板外的滚轮照常交给程序");
    assert!(t.executed().is_empty() && t.panel().is_some());
    // 按下和抬起不在同一行：不执行
    t.hover_row(2);
    assert_eq!(t.down(B::Left), Verdict::Swallow);
    t.hover_row(3);
    assert_eq!(t.up(B::Left), Verdict::Swallow);
    assert!(t.executed().is_empty() && t.panel().is_some());
}

#[test]
fn esc_or_a_click_outside_closes_the_panel() {
    let mut t = T::with_config(cheatsheet_config());
    t.open_list();
    assert_eq!(t.tap(0x1B), (Verdict::Swallow, Verdict::Swallow), "Esc 关闭面板，不交给前台程序");
    assert!(t.panel().is_none());
    // 面板外点左键：关闭，点击照常交给程序
    t.open_list();
    t.to(100, 100);
    assert_eq!(t.click(B::Left), (Verdict::Pass, Verdict::Pass));
    assert!(t.panel().is_none());
    // 面板外按右键：关闭，并照常开始画手势
    t.open_list();
    t.to(100, 100);
    assert_eq!(t.down(B::Right), Verdict::Swallow);
    assert!(t.panel().is_none());
    t.drag(100, 300);
    t.up(B::Right);
    assert_eq!(t.executed(), ["down"]);
    assert_eq!(t.tap(0x1B), (Verdict::Pass, Verdict::Pass), "面板关闭后 Esc 照常放行");
}

#[test]
fn cheatsheet_without_gestures_shows_a_toast_instead_of_a_panel() {
    let mut cfg = cheatsheet_config();
    cfg.scopes[0].bindings.retain(|b| b.name == "list");
    cfg.scopes.truncate(1);
    let mut t = T::with_config(cfg);
    TOASTS.lock().unwrap().clear();
    t.open_list();
    assert!(t.panel().is_none() && t.log.borrow().panel_draws == 0);
    t.e.toast_tick();
    assert_eq!(t.log.borrow().labels.last().map(String::as_str), Some(mousetroke_core::i18n::t("preset.cheatsheet.empty")));
}

/// 嵌在菜单里的「显示手势列表」：菜单原样交给平台，平台选中后请求引擎打开面板。
#[test]
fn cheatsheet_inside_a_menu_opens_when_the_platform_asks() {
    let mut cfg = cheatsheet_config();
    let list = cfg.scopes[0].bindings.iter_mut().find(|b| b.name == "list").unwrap();
    let menu = Action::Menu { columns: 1, items: vec![mousetroke_core::schema::MenuItem::new("x", list.action.clone())] };
    list.action = menu.clone();
    let mut t = T::with_config(cfg);
    t.open_list();
    assert_eq!(t.log.borrow().actions, [menu]);
    assert!(t.panel().is_none());
    let chrome = t.e.host.target_at(0, 0);
    t.e.show_cheatsheet(Some(chrome), Vars::new(), (960, 540));
    let p = t.panel().expect("显示面板");
    assert_eq!((p.title.as_str(), p.sheet.own().len(), p.sheet.groups.len()), ("Chrome", 1, 2));
    t.hover_row(0);
    t.click(B::Left);
    assert_eq!(t.executed(), ["app_up"]);
}

/// 没有专属手势的程序：标题用程序文件名，通用手势直接展开。
#[test]
fn panel_for_an_app_without_own_gestures_lists_shared_ones_open() {
    let mut t = T::with_config(cheatsheet_config());
    t.under("Notepad", Some(r"C:\Windows\notepad.exe"));
    t.open_list();
    let p = t.panel().unwrap();
    assert_eq!(p.title, "notepad.exe");
    assert!(!p.named, "没有程序设置：平台取到系统显示名时用它");
    assert_eq!(p.app.as_deref(), Some(r"C:\Windows\notepad.exe"));
    assert!(p.sheet.own().is_empty());
    t.hover_row(2);
    t.click(B::Left);
    assert_eq!(t.executed(), ["next_tab"]);
    assert_eq!(t.log.borrow().targets.last().unwrap().as_deref(), Some(r"C:\Windows\notepad.exe"));
}

/// 程序有自己的设置但没有可列出的手势：标题仍用用户起的名字。
#[test]
fn panel_title_uses_the_app_scope_name_even_without_own_gestures() {
    let mut cfg = cheatsheet_config();
    cfg.scopes[1].bindings.clear();
    let mut t = T::with_config(cfg);
    t.open_list();
    let p = t.panel().unwrap();
    assert_eq!((p.title.as_str(), p.named, p.app.as_deref()), ("Chrome", true, Some(r"C:\app\chrome.exe")));
    assert!(p.sheet.own().is_empty());
}

const VK_N: u16 = 0x4E;
const VK_X: u16 = 0x58;

#[test]
fn typing_filters_the_panel_and_enter_runs_the_selected_gesture() {
    let mut t = T::with_config(cheatsheet_config());
    t.open_list();
    for vk in [VK_N, VK_E, VK_X] {
        assert_eq!(t.tap(vk), (Verdict::Swallow, Verdict::Swallow), "面板打开时按键喂给搜索，前台程序收不到");
    }
    let p = t.panel().unwrap();
    assert_eq!(p.query, "nex");
    assert_eq!(p.rows().into_iter().map(|r| r.0).collect::<Vec<_>>(), [Row::Entry(2)]);
    assert_eq!(p.entry(2).name, "next_tab");
    assert_eq!(t.tap(0x0D), (Verdict::Swallow, Verdict::Swallow));
    assert_eq!(t.executed(), ["next_tab"]);
    assert!(t.panel().is_none());
    assert_eq!(t.tap(VK_N), (Verdict::Pass, Verdict::Pass), "面板关闭后按键照常放行");
}

#[test]
fn backspace_esc_and_arrows_edit_the_search_and_selection() {
    let mut t = T::with_config(cheatsheet_config());
    t.open_list();
    t.tap(VK_Q);
    assert_eq!(t.panel().unwrap().rows()[0].0, Row::Empty, "没有匹配");
    assert_eq!(t.tap(0x08), (Verdict::Swallow, Verdict::Swallow));
    assert_eq!(t.panel().unwrap().query, "");
    // ↓ 从第一条走到“通用”标题，Enter 收起、再 Enter 展开
    t.tap(0x28);
    assert_eq!(t.panel().unwrap().selected, Some(Row::Header(1)));
    t.tap(0x0D);
    assert_eq!(t.panel().unwrap().visible(1), 0);
    t.tap(0x0D);
    assert_eq!(t.panel().unwrap().visible(1), 4);
    assert!(t.executed().is_empty());
    t.tap(0x28);
    t.tap(0x28);
    t.tap(0x26);
    assert_eq!(t.panel().unwrap().selected, Some(Row::Entry(1)));
    // Esc：有输入时先清空，再按才关闭
    t.tap(VK_N);
    assert_eq!(t.tap(0x1B), (Verdict::Swallow, Verdict::Swallow));
    assert_eq!(t.panel().unwrap().query, "");
    t.tap(0x1B);
    assert!(t.panel().is_none() && t.executed().is_empty());
}

/// Ctrl、Alt、Cmd 组合键不是输入：交给前台程序，面板不变。Shift 不影响输入。
#[test]
fn modifier_chords_pass_through_the_search() {
    let mut t = T::with_config(cheatsheet_config());
    t.open_list();
    *t.mods.borrow_mut() = vec![0x10];
    assert_eq!(t.tap(VK_N), (Verdict::Swallow, Verdict::Swallow));
    assert_eq!(t.panel().unwrap().query, "n");
    // 按着 Ctrl 等按键：交给前台程序，并关闭面板
    *t.mods.borrow_mut() = vec![0x11];
    assert_eq!(t.tap(VK_N), (Verdict::Pass, Verdict::Pass));
    assert!(t.panel().is_none());
}

#[test]
fn modifier_keys_close_the_panel_and_reach_the_system() {
    // Cmd+Tab / Alt+Tab 切走、Win+D 回桌面：面板不能留着继续吃输入
    for vk in [0x11u16, 0x12, 0x5B] {
        let mut t = T::with_config(cheatsheet_config());
        t.open_list();
        assert!(t.panel().is_some());
        assert_eq!(t.key(vk), Verdict::Pass, "{vk:#x}");
        assert!(t.panel().is_none(), "{vk:#x}");
        assert_eq!(t.key_up(vk), Verdict::Pass);
        assert_eq!(t.key(0x44), Verdict::Pass, "关闭后的字母照常交给程序");
    }
    // Shift 不关闭：大写也是输入
    let mut t = T::with_config(cheatsheet_config());
    t.open_list();
    assert_eq!(t.key(0x10), Verdict::Pass);
    assert!(t.panel().is_some());
}

#[test]
fn pausing_reloading_or_a_display_change_closes_the_panel() {
    let mut t = T::with_config(cheatsheet_config());
    t.open_list();
    t.e.set_paused(true);
    assert!(t.panel().is_none());
    t.e.set_paused(false);
    t.open_list();
    t.e.apply_config(t.e.cfg.clone());
    assert!(t.panel().is_none());
    t.open_list();
    t.e.on_display_change();
    assert!(t.panel().is_none());
    assert_eq!(t.key(0x41), Verdict::Pass, "面板关了，不再接住按键");
}

#[test]
fn a_key_still_held_from_the_opening_gesture_is_not_typed() {
    let mut cfg = cheatsheet_config();
    let mut list = bind("list_g", vec![RIGHT, kb(0x47)]);
    list.action = Action::Preset { id: mousetroke_core::cheatsheet::PRESET_ID.into(), params: Default::default() };
    cfg.scopes[0].bindings.push(list);
    let mut t = T::with_config(cfg);
    t.down(B::Right);
    t.key(0x47);
    t.up(B::Right);
    assert!(t.panel().is_some());
    assert_eq!(t.key(0x47), Verdict::Swallow, "G 还按着：自动重复吞掉");
    assert_eq!(t.panel().unwrap().query, "");
    assert_eq!(t.key_up(0x47), Verdict::Swallow);
    t.key(0x47);
    assert_eq!(t.panel().unwrap().query, "g", "松开后再按才是输入");
}

#[test]
fn an_unnamed_app_scope_titles_the_panel_with_the_file_name() {
    let mut cfg = cheatsheet_config();
    cfg.scopes[1].name = String::new();
    let mut t = T::with_config(cfg);
    t.under("", Some(r"C:\Program Files\chrome.exe"));
    t.open_list();
    let p = t.panel().unwrap();
    assert_eq!((p.title.as_str(), p.named), ("chrome.exe", false));
}

// ------------------------------------------------------------ 悬浮按钮（#215）

impl T {
    /// 从悬浮按钮 (x, y) 起笔，每 10px 一个点画到 (x2, y2)；返回起笔是否成功。
    fn floater_stroke(&mut self, (x, y): (i32, i32), (x2, y2): (i32, i32)) -> bool {
        if !self.e.floater_begin(B::Right, x, y) {
            return false;
        }
        let n = ((x2 - x).abs().max((y2 - y).abs()) / 10).max(1);
        for i in 1..=n {
            self.e.floater_move(x + (x2 - x) * i / n, y + (y2 - y) * i / n);
        }
        true
    }
}

#[test]
fn floater_strokes_run_right_button_gestures_on_the_foreground_app() {
    let mut t = T::new(false);
    assert!(t.floater_stroke((1800, 600), (1800, 900)));
    t.e.floater_end();
    assert_eq!(t.executed(), ["down"]);
    assert_eq!(t.log.borrow().targets, [Some(r"C:\app\chrome.exe".to_string())]);
    assert!(t.replays().is_empty(), "悬浮按钮不补发任何按键");
}

#[test]
fn floater_without_a_stroke_does_nothing_and_never_replays_a_click() {
    let mut t = T::new(false);
    assert!(t.e.floater_begin(B::Right, 1800, 600));
    t.e.floater_end();
    assert!(t.executed().is_empty());
    assert!(t.replays().is_empty());
    assert!(t.e.capture.is_none());
}

#[test]
fn floater_strokes_survive_pauses_longer_than_the_drag_timeout() {
    let mut t = T::new(false);
    assert!(t.e.floater_begin(B::Right, 1800, 600));
    // 手指停在按钮上超过拖拽超时（测试配置 60ms）再画：不交还原生拖拽，也不补发按下
    std::thread::sleep(Duration::from_millis(80));
    for y in (610..=900).step_by(10) {
        assert!(t.e.floater_move(1800, y));
    }
    t.e.floater_end();
    assert_eq!(t.executed(), ["down"]);
    assert!(t.replays().is_empty());
}

#[test]
fn floater_does_not_start_when_paused_busy_or_on_ignored_windows() {
    let mut t = T::new(false);
    t.e.toggle_paused();
    assert!(!t.e.floater_begin(B::Right, 1800, 600), "暂停时不起笔");
    t.e.toggle_paused();
    t.under("Shell_TrayWnd", None);
    assert!(!t.e.floater_begin(B::Right, 1800, 600), "前台是任务栏等放行的窗口时不起笔");
    t.under("Chrome_WidgetWin_1", Some(r"C:\app\chrome.exe"));
    t.down(B::Right);
    assert!(!t.e.floater_begin(B::Right, 1800, 600), "鼠标手势进行中不起笔");
    assert!(!t.e.floater_move(1800, 700), "不是悬浮按钮的捕获，不接收它的点");
}

#[test]
fn interrupted_floater_strokes_run_nothing() {
    let mut t = T::new(false);
    assert!(t.floater_stroke((1800, 600), (1800, 900)));
    t.e.floater_cancel();
    t.e.floater_end();
    assert!(t.executed().is_empty());
    // 画到一半暂停：捕获被打断，之后的点不再接收
    assert!(t.floater_stroke((1800, 600), (1800, 700)));
    t.e.toggle_paused();
    assert!(!t.e.floater_move(1800, 800));
    t.e.floater_end();
    assert!(t.executed().is_empty());
}

// ---------------------------------------------------------------- 按住左键 + 滚轮（#217）

fn left_wheel_config(both: bool) -> Config {
    let mut cfg = config(false);
    cfg.scopes[0].bindings.push(bind("vol_up", vec![LEFT, press(PatternKey::Wheel(-1))]));
    if both {
        cfg.scopes[0].bindings.push(bind("vol_down", vec![LEFT, press(PatternKey::Wheel(1))]));
    }
    cfg
}

#[test]
fn left_wheel_runs_every_notch_while_held_and_leaves_the_click_alone() {
    let mut t = T::with_config(left_wheel_config(true));
    assert_eq!(t.down(B::Left), Verdict::Pass, "左键按下照常交给程序");
    assert_eq!(t.wheel(-1), Verdict::Swallow);
    assert_eq!(t.wheel(-1), Verdict::Swallow);
    assert_eq!(t.wheel(1), Verdict::Swallow);
    assert_eq!(t.executed(), ["vol_up", "vol_up", "vol_down"], "每格立即执行，不等松开");
    assert_eq!(t.log.borrow().labels.last().map(String::as_str), Some("vol_down"));
    assert_eq!(t.up(B::Left), Verdict::Pass, "松开照常交给程序");
    assert!(t.releases().is_empty() && t.replays().is_empty());
    assert!(t.log.borrow().finishes + t.log.borrow().fades > 0, "松开后结束这次显示，手势名按停留时长淡出");
    assert_eq!(t.wheel(-1), Verdict::Pass, "没按左键时正常滚动");
    assert_eq!(t.executed().len(), 3);
}

#[test]
fn left_wheel_leaves_scrolling_alone_once_the_pointer_moved() {
    let mut t = T::with_config(left_wheel_config(true));
    t.down(B::Left);
    t.drag(1100, 600); // 拖选文字时滚动翻页、扩大选区
    assert_eq!(t.wheel(-1), Verdict::Pass);
    assert_eq!(t.up(B::Left), Verdict::Pass);
    assert!(t.executed().is_empty());
}

#[test]
fn left_wheel_stops_intercepting_after_one_notch_reached_the_app() {
    let mut t = T::with_config(left_wheel_config(false));
    t.down(B::Left);
    assert_eq!(t.wheel(1), Verdict::Pass, "这个方向没有绑定，交给程序");
    assert_eq!(t.wheel(-1), Verdict::Pass, "同一次按住里不再一半翻页、一半执行");
    t.up(B::Left);
    t.down(B::Left);
    assert_eq!(t.wheel(-1), Verdict::Swallow, "下一次按住重新开始");
    assert_eq!(t.executed(), ["vol_up"]);
}

#[test]
fn left_wheel_follows_the_scope_under_the_pointer() {
    let mut cfg = config(false);
    let mut scope = cfg.scopes[0].clone();
    scope.bindings = vec![bind("vol_up", vec![LEFT, press(PatternKey::Wheel(-1))])];
    scope.kind = ScopeKind::App;
    scope.app = Some(mousetroke_core::schema::AppMatch { exe: "chrome.exe".into(), win_class: None, win_title: None, regex: false, order: None });
    cfg.scopes.push(scope);
    let mut t = T::with_config(cfg);
    t.under("", Some("discord.exe"));
    t.down(B::Left);
    assert_eq!(t.wheel(-1), Verdict::Pass);
    t.up(B::Left);
    t.under("Chrome_WidgetWin_1", Some(r"C:\app\chrome.exe"));
    t.down(B::Left);
    assert_eq!(t.wheel(-1), Verdict::Swallow);
    assert_eq!(t.executed(), ["vol_up"]);
}

#[test]
fn keys_after_a_left_wheel_action_pass_through() {
    let mut cfg = left_config();
    cfg.scopes[0].bindings.push(bind("vol_up", vec![LEFT, press(PatternKey::Wheel(-1))]));
    cfg.scopes[0].bindings.push(bind("middle", vec![LEFT, press(PatternKey::Mouse(B::Middle))]));
    let mut t = T::with_config(cfg);
    t.down(B::Left);
    assert_eq!(t.wheel(-1), Verdict::Swallow);
    assert_eq!(t.tap(VK_B), (Verdict::Pass, Verdict::Pass), "这次按住已经用来滚轮");
    assert_eq!(t.down(B::Middle), Verdict::Pass);
    assert_eq!(t.up(B::Middle), Verdict::Pass);
    assert_eq!(t.up(B::Left), Verdict::Pass);
    assert_eq!(t.executed(), ["vol_up"]);
}

#[test]
fn path_bounds_become_gesture_vars() {
    let mut vars = Vars::new();
    insert_path_bounds(&mut vars, &[(100.0, 200.0), (340.4, 180.0), (90.0, 420.6)]);
    let get = |k: &str| vars[k].clone();
    assert_eq!((get("MS_GESTURE_LEFT"), get("MS_GESTURE_TOP"), get("MS_GESTURE_RIGHT"), get("MS_GESTURE_BOTTOM")), ("90".into(), "180".into(), "340".into(), "421".into()));
    let mut empty = Vars::new();
    insert_path_bounds(&mut empty, &[]);
    assert!(empty.is_empty());
}

// ---------------------------------------------------------------- 画到一半停住就取消（#246、#284）

fn stall_config(ms: u32, bindings: Vec<Binding>) -> Config {
    let mut cfg = config(false);
    cfg.settings.stall_cancel_ms = ms;
    cfg.scopes[0].bindings.extend(bindings);
    cfg
}

/// 停住 `ms` 后轮询一次；直接把计时起点往前拨，不真的等。
fn stall(t: &mut T, ms: u64) {
    if let Some(cap) = &mut t.e.capture {
        cap.still.0 -= Duration::from_millis(ms);
    }
    t.e.toast_tick();
}

#[test]
fn stalling_mid_stroke_cancels_like_escape() {
    let mut t = T::with_config(stall_config(2000, vec![]));
    t.down(B::Right);
    t.drag(960, 700);
    stall(&mut t, 1900);
    assert_eq!(t.e.capture.as_ref().unwrap().state, CaptureState::Active, "没到时间不取消");
    assert_eq!(t.e.stall_deadline(), Some(t.e.capture.as_ref().unwrap().still.0 + Duration::from_secs(2)));
    stall(&mut t, 200);
    assert_eq!(t.e.stall_deadline(), None, "取消后不再计时");
    assert!(t.log.borrow().finishes > 0 && t.log.borrow().shown.is_none(), "轨迹和提示立即消失");
    t.drag(960, 900);
    assert_eq!(t.up(B::Right), Verdict::Swallow);
    assert!(t.executed().is_empty() && t.replays().is_empty(), "不执行，也不弹右键菜单");
    t.down(B::Right);
    t.drag(960, 1050);
    t.up(B::Right);
    assert_eq!(t.executed(), ["down"], "下一次手势照常");
}

#[test]
fn stall_is_also_checked_on_release_between_polls() {
    let mut t = T::with_config(stall_config(2000, vec![]));
    t.down(B::Right);
    t.drag(960, 700);
    t.e.capture.as_mut().unwrap().still.0 -= Duration::from_millis(2100);
    assert_eq!(t.up(B::Right), Verdict::Swallow);
    assert!(t.executed().is_empty() && t.replays().is_empty());
}

#[test]
fn real_movement_and_keys_restart_the_stall_clock_but_jitter_does_not() {
    let mut t = T::with_config(stall_config(2000, vec![]));
    let active = |t: &T| t.e.capture.as_ref().unwrap().state == CaptureState::Active;
    t.down(B::Right);
    t.drag(960, 700);
    stall(&mut t, 1500);
    t.drag(960, 730);
    stall(&mut t, 1500);
    assert!(active(&t), "移动后重新计时");
    t.wheel(-1);
    stall(&mut t, 1500);
    assert!(active(&t), "滚轮后重新计时");
    t.key(0x4B);
    stall(&mut t, 1500);
    assert!(active(&t), "按键后重新计时");
    for i in 0..10 {
        t.to(960 + i % 2 * 3, 730);
    }
    stall(&mut t, 600);
    assert!(!active(&t), "手抖几个像素不续命");
}

#[test]
fn stall_cancel_defaults_to_ten_seconds_and_zero_turns_it_off() {
    for (ms, wait, ran) in [(None, 9_000, true), (None, 10_100, false), (Some(0), 60_000, true)] {
        let mut cfg = config(false);
        if let Some(ms) = ms {
            cfg.settings.stall_cancel_ms = ms;
        }
        let mut t = T::with_config(cfg);
        t.down(B::Right);
        t.drag(960, 700);
        stall(&mut t, wait);
        t.up(B::Right);
        assert_eq!(t.executed().len(), ran as usize, "{ms:?} 停住 {wait}ms");
    }
}

#[test]
fn deliberate_holds_are_never_stall_cancelled() {
    // 默认就生效：这些按住再久也不能取消
    let mut cfg = config(false);
    cfg.scopes[0].bindings.push(bind("long", vec![X1, Step::LongPress]));
    let mut t = T::with_config(cfg);
    // 按住右键滚动：没画轨迹时不计时；滚过之后手抖出一小段也不取消
    t.down(B::Right);
    stall(&mut t, 60_000);
    t.wheel(1);
    t.drag(980, 540);
    stall(&mut t, 60_000);
    t.wheel(1);
    t.up(B::Right);
    assert_eq!(t.executed(), ["next_tab", "next_tab"]);
    // 侧键长按：不动，或手抖出一小段
    for x in [980, 1000] {
        t.down(B::X1);
        t.drag(x, 540);
        t.e.capture.as_mut().unwrap().started -= Duration::from_secs(60);
        stall(&mut t, 60_000);
        t.up(B::X1);
    }
    assert_eq!(t.executed(), ["next_tab", "next_tab", "long", "long"]);
    // 按住不动交还给程序拖拽：之后停多久都由程序处理
    t.down(B::Right);
    t.e.capture.as_mut().unwrap().started -= Duration::from_secs(1);
    t.to(1001, 540);
    t.drag(1100, 540);
    stall(&mut t, 60_000);
    assert_eq!(t.up(B::Right), Verdict::Pass);
    // 贴着边缘但没按键：不计时
    t.dwell(700, 0);
    t.drag(800, 0);
    stall(&mut t, 60_000);
    t.wheel(-1);
    assert_eq!(t.executed().last().unwrap(), "vol_up");
}

#[test]
fn cancelling_drops_a_held_left_combo() {
    let mut t = T::with_config(left_config());
    t.down(B::Left);
    t.tap(VK_B);
    t.e.cancel_capture();
    assert_eq!(t.up(B::Left), Verdict::Pass, "按下没拦，抬起也放行");
    assert!(t.executed().is_empty(), "框选接管后仍执行了 {:?}", t.executed());
    t.down(B::Left);
    t.tap(VK_B);
    t.up(B::Left);
    assert_eq!(t.executed(), ["bing"], "之后照常");
}
