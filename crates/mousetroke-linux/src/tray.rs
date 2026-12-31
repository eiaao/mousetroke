//! 托盘图标（StatusNotifierItem）。在自己的线程里和面板打交道，面板没响应时不影响主循环。
use std::sync::mpsc::{channel, Sender};

use ksni::blocking::TrayMethods;
use ksni::menu::{MenuItem, StandardItem};
use mousetroke_core::i18n::{keys, t, tf};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    Running,
    /// 用户暂停，或紧急释放之后。
    Paused,
    NeedsPermission,
}

struct Icon {
    state: State,
    /// 有新版本时为它的版本号。
    update: Option<String>,
    command: Box<dyn Fn(&'static str) + Send>,
}

impl ksni::Tray for Icon {
    fn id(&self) -> String {
        "mousetroke".into()
    }
    fn title(&self) -> String {
        t(if self.state == State::Running { keys::TRAY_TIP } else { keys::TRAY_TIP_PAUSED }).into()
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip { title: self.title(), ..Default::default() }
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        [22, 32, 48, 64].map(|size| draw(size, self.state != State::Running)).into()
    }
    /// 左键打开设置，与 Windows 一致。
    fn activate(&mut self, _x: i32, _y: i32) {
        (self.command)(if self.state == State::NeedsPermission { "Permission" } else { "Settings" });
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        let entry = |label: String, command: &'static str| -> MenuItem<Self> {
            StandardItem { label, activate: Box::new(move |tray: &mut Self| (tray.command)(command)), ..Default::default() }.into()
        };
        let item = |key: &'static str, command| entry(t(key).into(), command);
        let first = match self.state {
            State::Running => item(keys::TRAY_MENU_PAUSE, "Pause"),
            State::Paused => item(keys::TRAY_MENU_RESUME, "Resume"),
            State::NeedsPermission => item(keys::LINUX_PERMISSION_MENU, "Permission"),
        };
        let update = self.update.as_ref().map(|version| entry(tf(keys::UPDATE_AVAILABLE, &[("version", version)]), "Update"));
        let rest = [first, item(keys::TRAY_MENU_SETTINGS, "Settings"), MenuItem::Separator, item(keys::TRAY_MENU_QUIT, "Quit")];
        update.into_iter().flat_map(|u| [u, MenuItem::Separator]).chain(rest).collect()
    }
}

/// 显示托盘图标；菜单命令交给 `command`。之后把状态和新版本号发给返回的通道（语言变了也要再发一次）。
pub fn spawn(state: State, command: impl Fn(&'static str) + Send + 'static) -> std::io::Result<Sender<(State, Option<String>)>> {
    let (sender, states) = channel();
    std::thread::Builder::new().name("tray".into()).spawn(move || {
        // 开机自启时可能比面板先启动：等它出现
        let icon = match (Icon { state, update: None, command: Box::new(command) }).assume_sni_available(true).spawn() {
            Ok(icon) => icon,
            Err(e) => return crate::log!("无法显示托盘图标: {e}"),
        };
        for (state, update) in states {
            icon.update(|tray| (tray.state, tray.update) = (state, update));
        }
    })?;
    Ok(sender)
}

/// 与应用图标同一字形：圆角方块加白色折线，自带底色，深浅面板上都看得清；停用时底色变灰。
fn draw(size: i32, gray: bool) -> ksni::Icon {
    let base = if gray { [0.55, 0.57, 0.60] } else { [0.0, 0.62, 0.95] };
    let scale = size as f32 / 32.0;
    let path = [(7.0f32, 11.0f32), (13.5, 21.0), (19.0, 13.0), (25.0, 21.0)].map(|(x, y)| (x * scale, y * scale));
    let distance = |(x, y): (f32, f32), (ax, ay): (f32, f32), (bx, by): (f32, f32)| {
        let (dx, dy) = (bx - ax, by - ay);
        let along = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        (x - ax - dx * along).hypot(y - ay - dy * along)
    };
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for i in 0..size * size {
        let (x, y) = ((i % size) as f32 + 0.5, (i / size) as f32 + 0.5);
        let radius = 7.0 * scale;
        let corner = (x - x.clamp(radius, size as f32 - radius)).hypot(y - y.clamp(radius, size as f32 - radius));
        let alpha = (radius + 0.5 - corner).clamp(0.0, 1.0);
        let line = path.windows(2).map(|w| distance((x, y), w[0], w[1])).fold(f32::MAX, f32::min);
        let white = (1.8 * scale + 0.5 - line).clamp(0.0, 1.0);
        data.push((alpha * 255.0) as u8);
        data.extend(base.map(|c| ((c + (1.0 - c) * white) * 255.0) as u8));
    }
    ksni::Icon { width: size, height: size, data }
}
