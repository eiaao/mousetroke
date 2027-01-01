//! Windows 引擎适配：线程局部单例、绘制面、系统查询与异步动作执行。

use std::path::PathBuf;

use mousetroke_core::gradient::Palette;
use mousetroke_core::matcher;
use mousetroke_core::presets::native::PreparedAction;
use mousetroke_core::schema::{Action, Config, MouseButton};
use mousetroke_core::vars::{self, Vars};
use mousetroke_engine::{Canvas, Engine, Host, Target};

use crate::input;
use crate::overlay::Overlay;
use crate::targeting;

pub use mousetroke_engine::{push_toast, PAUSED};

/// 手势名显示在显示器工作区的高度比例（0 = 顶，1 = 底）：中下方，固定不动。
const LABEL_Y: f64 = 0.8;

/// 初始化共享引擎；宿主与日志接收器均由 Windows 层提供。
pub fn new(cfg: Config, cfg_path: Option<PathBuf>) -> Option<Engine> {
    Engine::new(cfg, cfg_path, Box::new(SystemHost))
}

impl Canvas for Overlay {
    fn set_color(&mut self, color: &str) {
        Overlay::set_color(self, color)
    }
    fn recolor(&mut self, color: &str, gradient: bool) {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::Overlay, 8);
        Overlay::recolor(self, color, gradient)
    }
    fn set_gradient(&mut self, palette: Option<Box<Palette>>, recolors: bool) {
        Overlay::set_gradient(self, palette, recolors)
    }
    fn set_width(&mut self, width_px: f64) {
        Overlay::set_width(self, width_px)
    }
    fn set_glow(&mut self, on: bool) {
        Overlay::set_glow(self, on)
    }
    fn set_label_font_size(&mut self, size_px: u32) {
        Overlay::set_label_font_size(self, size_px)
    }
    fn set_label_background(&mut self, color: &str, outline: bool) {
        Overlay::set_label_background(self, color, outline)
    }
    fn start_session(&mut self, x: i32, y: i32) {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::Overlay, 1);
        Overlay::start_session(self, x, y)
    }
    fn line_to(&mut self, x: i32, y: i32) {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::Overlay, 2);
        Overlay::line_to(self, x, y)
    }
    fn finish(&mut self) {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::Overlay, 3);
        Overlay::finish(self)
    }
    fn fade_out(&mut self) {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::Overlay, 4);
        Overlay::fade_out(self)
    }
    fn tick_fade(&mut self) {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::Overlay, 5);
        Overlay::tick_fade(self)
    }
    fn draw_label(&mut self, text: &str, x: i32, y: i32, color: &str) {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::Overlay, 6);
        Overlay::draw_label(self, text, x, y, color)
    }
    fn draw_volume(&mut self, level: i32, x: i32, y: i32) {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::Overlay, 6);
        Overlay::draw_volume(self, level, x, y)
    }
    fn end_volume(&mut self) {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::Effect, 0);
        Overlay::end_volume(self)
    }
    fn clear_label(&mut self) {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::Overlay, 7);
        Overlay::clear_label(self)
    }
    fn virtual_rect(&self) -> (i32, i32, i32, i32) {
        Overlay::virtual_rect(self)
    }
}

pub(crate) struct SystemHost;

impl Host for SystemHost {
    fn play_effect(&self, effect: mousetroke_core::presets::native::FunEffect, x: i32, y: i32) {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::Effect, 0);
        crate::fx::play(effect, Some((x, y)));
    }
    fn screens(&self) -> Vec<mousetroke_core::edge::ScreenRect> {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::Screens, 0);
        input::monitor_rects()
    }
    fn target_at(&self, x: i32, y: i32) -> Target {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::Target, 0);
        targeting::resolve_under_cursor(x, y).into()
    }
    fn ignore_target(&self, target: &Target) -> bool {
        // 引擎自身的窗口（弹出菜单、托盘菜单等）始终放行；设置窗口只放行录制画布，见 is_settings_target
        target.pid == std::process::id() || targeting::is_shell_ui_class(&target.class)
    }
    fn is_settings_target(&self, target: &Target) -> bool {
        target.pid != std::process::id() && is_own_settings(target)
    }
    fn window_title(&self, wid: usize) -> String {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::Target, 0);
        targeting::window_title(windows::Win32::Foundation::HWND(wid as *mut _))
    }
    fn foreground_target(&self) -> Option<Target> {
        targeting::foreground_target().map(Into::into)
    }
    fn fullscreen_target(&self) -> Option<Target> {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::Fullscreen, 0);
        targeting::fullscreen_target().map(Into::into)
    }
    fn replay(&self, btn: MouseButton, click: bool) {
        std::thread::spawn(move || if click { input::replay_click(btn) } else { input::replay_down(btn) });
    }
    fn execute(&self, action: Action, target: Option<Target>, vars: Vars, pos: (i32, i32)) {
        crate::labs::gesture(&action);
        std::thread::spawn(move || execute(action, target.map(Into::into), vars, pos));
    }
    fn release_then_execute(&self, action: Option<Action>, target: Option<Target>, mut vars: Vars, pos: (i32, i32), btn: MouseButton) {
        if let Some(a) = &action { crate::labs::gesture(a); }
        std::thread::spawn(move || {
            let (platform, lang) = (mousetroke_core::caps::Platform::Windows, mousetroke_core::i18n::lang());
            if let Some((action, command)) = action.clone().and_then(|a| vars::clipboard_command(&a, platform, lang).map(|c| (a, c))) {
                // 复制、剪切：抬起被当成单击会清掉选区，仍先执行，完成后（最多约 500 ms）再补发。
                // 先发 WM_COPY / WM_CUT：左键按着时 Notepad++ 等不理会按键；不处理消息的程序再发按键
                if input::clipboard_message(command == vars::ClipboardCommand::Cut) {
                    input::send_mouse(btn, false);
                    return;
                }
                let (done, wait) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    execute(action, target.map(Into::into), vars, pos);
                    let _ = done.send(());
                });
                let _ = wait.recv_timeout(std::time::Duration::from_millis(500));
                input::send_mouse(btn, false);
                return;
            }
            let reads = action.as_ref().is_some_and(|a| vars::reads_selection(a, platform, lang));
            if reads {
                // 补发的抬起会被当成单击、可能清掉选区：先读（最多约 500 ms）。没读到记为空，执行时按“没读到”处理
                vars.insert("MS_SELECTED_TEXT".into(), input::capture_selected_text_held().unwrap_or_default());
            }
            input::send_mouse(btn, false);
            if let Some(action) = action {
                execute(action, target.map(Into::into), vars, pos);
            }
        });
    }
    fn volume_bar_hidden_at(&self, x: i32, y: i32) -> bool {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::Screens, 0);
        input::off_primary_screen(x, y)
    }
    fn label_anchor(&self, x: i32, y: i32) -> (i32, i32) {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::Screens, 0);
        use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        unsafe {
            let mon = MonitorFromPoint(windows::Win32::Foundation::POINT { x, y }, MONITOR_DEFAULTTONEAREST);
            if !GetMonitorInfoW(mon, &mut mi).as_bool() {
                return (x, y - 40);
            }
        }
        let w = mi.rcWork;
        ((w.left + w.right) / 2, w.top + ((w.bottom - w.top) as f64 * LABEL_Y) as i32)
    }
    fn new_canvas(&self, color: &str, width: f64) -> Option<Box<dyn Canvas>> {
        Overlay::new(color, width).map(|o| Box::new(o) as Box<dyn Canvas>)
    }
    fn panel_area(&self, x: i32, y: i32) -> mousetroke_core::panel::Area {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::Screens, 0);
        // 物理像素坐标：逻辑像素乘显示器缩放即屏幕坐标，也是绘制像素
        let screen = crate::labs::window::screen_at(x, y).unwrap_or_else(|| crate::labs::window::screens().remove(0));
        let [l, t, r, b] = screen.area;
        mousetroke_core::panel::Area { work: (l, t, r - l, b - t), unit: screen.scale, scale: screen.scale }
    }
    fn show_panel(&self, panel: &mousetroke_core::panel::Panel) {
        crate::panel::show(panel);
    }
    fn hide_panel(&self) {
        crate::panel::hide();
    }
    fn trim_memory(&self) {
        let _stage = crate::watchdog::enter(crate::watchdog::Stage::TrimMemory, 0);
        use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
        unsafe {
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }
    fn cursor_pos(&self) -> (i32, i32) {
        input::get_cursor_pos()
    }
    fn release_held_modifiers(&self) -> Vec<u16> {
        // 分左右查：引擎按物理键码吞抬起
        let held: Vec<u16> = [0xA2u16, 0xA3, 0xA0, 0xA1, 0xA4, 0xA5, 0x5B, 0x5C]
            .into_iter()
            .filter(|vk| input::is_vk_pressed(mousetroke_core::keyseq::Key::Vk(*vk)))
            .collect();
        input::release_modifiers(&held);
        held
    }
    fn held_modifiers(&self) -> Vec<u16> {
        [0x11u16, 0x10, 0x12].into_iter().filter(|vk| input::is_vk_pressed(mousetroke_core::keyseq::Key::Vk(*vk))).collect()
    }
    fn modifier_down(&self, class: u16) -> bool {
        let down = |vk| input::is_vk_pressed(mousetroke_core::keyseq::Key::Vk(vk));
        // Win 没有不分左右的键码
        down(class) || (class == 0x5B && down(0x5C)) || crate::hooks::hidden_modifier_down(class)
    }
    fn system_langs(&self) -> Vec<String> {
        crate::system_langs()
    }
    fn refresh_texts(&self) {
        crate::tray::refresh_texts();
    }
    fn shape_sample(&self, encoded: Vec<i32>) {
        mousetroke_engine::log::shape_sample(encoded);
    }
    fn local_now(&self) -> Option<mousetroke_core::action_datetime::LocalDateTime> {
        Some(crate::preset_datetime::local_now())
    }
}

/// LL 钩子回调与托盘消息都在引擎线程执行。
pub(crate) use mousetroke_engine::with_engine;

/// 目标是否 Mousetroke 自己的设置界面（与引擎同一个 exe 的另一个进程；开发版为单独的设置程序）。
fn is_own_settings(t: &Target) -> bool {
    static OWN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let own = OWN.get_or_init(targeting::own_exe_name);
    t.exe.as_deref().is_some_and(|e| {
        let name = matcher::file_name(e);
        name.eq_ignore_ascii_case("mousetroke-settings.exe") || name.eq_ignore_ascii_case(own)
    })
}

/// 显示器休眠/唤醒时的布局通知可能带过渡尺寸，之后不再通知；
/// 定时与按下时核对，覆盖层与当前虚拟屏不一致就重建（否则轨迹画在屏幕外、边角失灵）。
pub fn sync_display() {
    let current = crate::overlay::system_virtual_rect();
    with_engine(|e| {
        if e.virtual_rect() != current {
            crate::log!("覆盖层与当前屏幕不一致，重建");
            e.on_display_change();
        }
    });
}

/// 进程以管理员身份运行而本程序没有：系统（UIPI）会拦下发给它的注入输入，
/// 它在前台时也不把输入交给我们的 LL 钩子。打不开进程时按否处理。
pub(crate) fn elevated_beyond_us(pid: u32) -> bool {
    !targeting::self_elevated() && targeting::is_elevated(pid) == Some(true)
}

/// 管理员窗口会让按键等动作静默失效、手势也无法在其中触发：本次运行只提示一次，
/// 用系统通知（可点"以管理员身份重启"），通知不可用时退回光标旁提示。
pub(crate) fn warn_if_elevated(pid: u32) {
    static WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !elevated_beyond_us(pid) || WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    crate::log!("前台/目标进程 {pid} 以管理员身份运行，已提示");
    let restart = || {
        std::thread::spawn(crate::tray::restart_elevated);
    };
    if let Err(e) = crate::toast::show_elevated(restart) {
        crate::log!("系统通知失败，改用光标旁提示: {e}");
        push_toast(mousetroke_core::i18n::t(mousetroke_core::i18n::keys::OVERLAY_ELEVATED_TARGET).into(), 4000);
    }
}

/// 执行动作（工作线程）。
fn execute(action: Action, target: Option<targeting::Target>, vars: Vars, pos: (i32, i32)) {
    // 弹出菜单里选中的动作也走这里，与引擎 run_action 一样在桌面上跳过
    if target.as_ref().is_some_and(|t| t.is_desktop) && mousetroke_core::action_geometry::skipped_on_desktop(&action) {
        crate::log!("桌面上跳过窗口操作、退出与结束程序");
        return;
    }
    // 嵌在菜单里的「显示手势列表」「在当前程序中禁用手势」：选中后交给引擎线程（直接触发的引擎已处理）
    if mousetroke_engine::is_engine_action(&action) {
        crate::tray::request_engine_action(action, target.map(Into::into), vars, pos);
        return;
    }
    // 只有会向目标窗口发送输入或操作窗口的动作才受 UIPI 影响；启动程序、打开网址等不提示。
    // 放在这里而不是 Host::execute：弹出菜单里选中的动作也走这里，同样要检查。
    // 趣味特效只是盖一层动画，不向目标发输入，不用提示。
    let to_window = matches!(&action, Action::KeySequence { .. } | Action::WindowOp { .. } | Action::Lua { .. })
        || matches!(&action, Action::Preset { id, .. } if !id.starts_with("fun."));
    if let (true, Some(t)) = (to_window, &target) {
        warn_if_elevated(t.pid);
    }
    let Some(action) = mousetroke_engine::prepare_action(action, mousetroke_core::caps::Platform::Windows, mousetroke_core::i18n::lang()) else { return };
    let action = match action {
        PreparedAction::Advanced(action) => action,
        PreparedAction::Native(action) => {
            let id = action.id();
            if let Err(error) = crate::preset_actions::execute(action, target.as_ref(), &vars) {
                mousetroke_engine::report_action_failure(id, &error);
            }
            return;
        }
    };
    let activate_identity = action.activates_app_identity();
    // Windows 的音量条只出现在主屏：在副屏调音量时把新音量交给手势提示显示（#315）
    let report = mousetroke_engine::adjusts_volume(&action) && input::off_primary_screen(pos.0, pos.1);
    let send = |press: &dyn Fn()| if report { crate::volume::report_after(press) } else { press() };
    match action {
        Action::KeySequence { keys, .. } => {
            // 按键发给手势开始时鼠标下的窗口：它不在前台就先激活（#159）；
            // 触发角发给当前前台窗口（#166：角落下的最大化窗口被激活后 Alt+Tab 只会切回原窗口）
            if let Some(t) = target.as_ref().filter(|t| !t.keep_focus) {
                if input::bring_to_front(t.hwnd) {
                    std::thread::sleep(std::time::Duration::from_millis(30));
                }
            }
            match mousetroke_core::keyseq::parse(&keys, false) {
                Ok(seq) => send(&|| input::inject_keyseq(&seq)),
                Err(e) => crate::log!("按键序列解析失败 {keys:?}: {e:?}"),
            }
        }
        Action::Shell { script } => {
            let mut v = vars.clone();
            fill_lazy_vars(&script, &mut v);
            input::run_shell(&vars::expand(&script, &v));
        }
        Action::WindowOp { op, allow_child } => {
            if let Some(t) = &target {
                input::apply_window_op(t.hwnd, op, allow_child);
            }
        }
        Action::OpenUrl { url_template, browser, search } => {
            let mut v = vars.clone();
            // 搜索、翻译、打开选中的链接：没读到这次选中的文字就提示并停止，不打开网页
            if !fill_lazy_vars(&url_template, &mut v) {
                crate::log!("没有读到选中的文字，未打开网页");
                push_toast(mousetroke_core::i18n::t(mousetroke_core::i18n::keys::OVERLAY_NO_SELECTION).into(), 1600);
                return;
            }
            input::open_url(&vars::expand_url(&url_template, search, &v), browser.as_deref());
        }
        Action::LaunchApp { exe, args, elevate, win_class, win_title, regex, if_running, .. } => {
            let mut v = vars.clone();
            fill_lazy_vars(&exe, &mut v);
            fill_lazy_vars(args.as_deref().unwrap_or(""), &mut v);
            let exe = vars::expand(&exe, &v);
            if activate_identity && input::activate_app_by_identity(&exe) { return; }
            input::launch_app(
                &exe,
                Some(vars::expand(args.as_deref().unwrap_or(""), &v)).filter(|s| !s.is_empty()).as_deref(),
                elevate,
                win_class.as_deref(),
                win_title.as_deref(),
                regex,
                if_running,
            );
        }
        Action::Menu { items, .. } => {
            // 菜单关闭前不返回，须在专用线程（不能阻塞钩子，也不占引擎线程）
            std::thread::spawn(move || {
                if let Some(action) = crate::popup::show(items, pos) {
                    execute(action, target, vars, pos);
                }
            });
        }
        Action::SystemKey { key, step } => send(&|| input::inject_system_key(&key, step)),
        Action::Lua { code } => {
            let ctx = crate::lua::LuaCtx::from_vars(
                pos,
                target.as_ref().map_or(0, |t| t.hwnd.0 as usize),
                target.as_ref().map_or(0, |t| t.pid),
                &vars,
            );
            std::thread::spawn(move || crate::lua::run_lua(&code, &ctx));
        }
        // prepare_action 已处理；保守跳过，避免将未来动作送入旧执行器。
        Action::Preset { .. } | Action::Unknown(_) => {}
    }
}

/// 惰性变量：模板引用了但上下文没有 → 现场采集。
/// 返回 false 表示模板需要选中文字但没有读到（此时填入空串）。
fn fill_lazy_vars(template: &str, vars: &mut Vars) -> bool {
    let mut selected = true;
    if template.contains("%MS_SELECTED_TEXT%") {
        if !vars.contains_key("MS_SELECTED_TEXT") {
            vars.insert("MS_SELECTED_TEXT".into(), input::capture_selected_text_held().unwrap_or_default());
        }
        // 空 = 没读到：采集只返回非空文字，“按住左键”提前读的结果也一样记
        selected = vars.get("MS_SELECTED_TEXT").is_some_and(|text| !text.is_empty());
    }
    if template.contains("%MS_CLIPBOARD_TEXT%") && !vars.contains_key("MS_CLIPBOARD_TEXT") {
        let text = input::get_clipboard_text().unwrap_or_default();
        vars.insert("MS_CLIPBOARD_TEXT".into(), text);
    }
    selected
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_host_preserves_ignored_targets() {
        let mut target = Target { wid: 0, pid: 0, exe: None, is_desktop: false, class: String::new(), keep_focus: false };
        for class in [
            "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "NotifyIconOverflowWindow", "TopLevelWindowForOverflowXamlIsland",
            "Xaml_WindowedPopupClass", "XamlExplorerHostIslandWindow", "Windows.UI.Core.CoreWindow", "#32768",
        ] {
            target.class = class.into();
            assert!(SystemHost.ignore_target(&target), "{class}");
        }
        target.class = "Chrome_WidgetWin_1".into();
        assert!(!SystemHost.ignore_target(&target));
        // 设置窗口不再整体放行，只识别出来交给引擎按录制画布放行
        for exe in [r"D:\x\MOUSETROKE-SETTINGS.EXE".to_string(), targeting::own_exe_name()] {
            target.exe = Some(exe);
            assert!(!SystemHost.ignore_target(&target));
            assert!(SystemHost.is_settings_target(&target));
        }
        // 引擎自身的窗口（弹出菜单等）始终放行，也不算设置窗口
        target.pid = std::process::id();
        assert!(SystemHost.ignore_target(&target));
        assert!(!SystemHost.is_settings_target(&target));
        target.pid = 0;
        target.exe = Some(r"C:\app\chrome.exe".into());
        assert!(!SystemHost.ignore_target(&target));
        assert!(!SystemHost.is_settings_target(&target));
    }

    #[test]
    fn selection_read_before_release_keeps_the_not_found_outcome() {
        // “按住左键”在补发抬起前读好选中文字（#181）；没读到记为空，打开网址仍要提示并停止
        let template = "https://example.org/?q=%MS_SELECTED_TEXT%";
        let mut vars = Vars::from([("MS_SELECTED_TEXT".to_string(), String::new())]);
        assert!(!fill_lazy_vars(template, &mut vars));
        vars.insert("MS_SELECTED_TEXT".into(), "mousetroke".into());
        assert!(fill_lazy_vars(template, &mut vars));
        assert!(fill_lazy_vars("https://example.org/", &mut Vars::new()), "不用选中文字的模板不读");
    }

    #[test]
    fn target_conversion_preserves_handle_and_context() {
        for wid in [0, 1, usize::MAX] {
            let target = targeting::Target {
                hwnd: windows::Win32::Foundation::HWND(wid as *mut _),
                pid: 42,
                exe: Some(r"C:\app\chrome.exe".into()),
                is_desktop: true,
                class: "WorkerW".into(),
                keep_focus: true,
            };
            let shared: Target = target.clone().into();
            assert_eq!(shared.wid, wid);
            let restored: targeting::Target = shared.into();
            assert_eq!(restored.hwnd, target.hwnd);
            assert_eq!(restored.pid, target.pid);
            assert_eq!(restored.exe, target.exe);
            assert_eq!(restored.is_desktop, target.is_desktop);
            assert_eq!(restored.class, target.class);
            assert_eq!(restored.keep_focus, target.keep_focus);
        }
    }
}
