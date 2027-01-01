//! 弹出菜单和手势列表面板的绘制：单独的线程里取系统配色、字体和程序图标，画成图片交给覆盖层。
use std::sync::mpsc::{channel, Sender};

use mousetroke_core::menu::{self, Node};
use mousetroke_core::menu_icon::{self, MenuIcon};
use mousetroke_core::menu_style::{Colors, Metrics, Style};
use mousetroke_core::panel::{Panel, MARGIN};
use mousetroke_labs::panel::{self as art, AppInfo, Icon, Image, ICON};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;
use zbus::blocking::Connection;
use zbus::zvariant::OwnedValue;

use crate::desktop;
use crate::text::Fonts;

/// 菜单的样式与尺寸。
#[derive(Clone, Copy)]
pub struct Look {
    pub style: &'static Style,
    pub metrics: Metrics,
}

/// 一张画好的卡片，含四周的阴影。
pub struct Card {
    /// 卡片（不含阴影）的位置与大小，全局逻辑坐标。
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub image: Image,
}

pub enum View {
    Panel(Box<Panel>),
    Menu(Vec<menu::Card>, Look),
}

pub enum Request {
    /// 打开菜单前先量好文字宽度；同时重新读取系统配色。
    Measure(Node, Metrics),
    /// `fresh` 表示刚打开，重新读取系统配色。
    Draw { view: View, scale: f64, fresh: bool },
}

pub enum Reply {
    Measured(Node),
    Drawn(Vec<Card>),
}

/// 启动绘制线程；`done` 在该线程里调用，编号原样返回。
pub fn spawn(done: impl Fn(u32, Reply) + Send + 'static) -> std::io::Result<Sender<(u32, Request)>> {
    let (tx, rx) = channel::<(u32, Request)>();
    std::thread::Builder::new().name("popup".into()).spawn(move || {
        let mut painter = Painter::default();
        while let Ok(mut next) = rx.recv() {
            // 只画最新的一帧
            while let Request::Draw { fresh, .. } = next.1 {
                let Ok(mut newer) = rx.try_recv() else { break };
                if let Request::Draw { fresh: newer, .. } = &mut newer.1 {
                    *newer |= fresh;
                }
                next = newer;
            }
            let (session, request) = next;
            done(session, painter.handle(request));
        }
    })?;
    Ok(tx)
}

/// 颜色为 0xRRGGBB。
struct Theme {
    dark: bool,
    background: u32,
    text: u32,
    accent: u32,
}

impl Default for Theme {
    fn default() -> Self {
        Self { dark: false, background: 0xeff0f1, text: 0x232629, accent: 0x3daee9 }
    }
}

impl Theme {
    fn menu_colors(&self) -> Colors {
        let Self { dark, background, text, accent } = *self;
        let mix = |over: u32, share: f32| {
            let part = |shift: u32| {
                let (a, b) = ((background >> shift & 255) as f32, (over >> shift & 255) as f32);
                ((a + (b - a) * share).round() as u32) << shift
            };
            part(16) | part(8) | part(0)
        };
        let dim = mix(text, 0.7);
        Colors { background, border: mix(text, 0.19), text, dim, disabled: mix(text, 0.5), divider: mix(text, 0.12), icon: mix(text, 0.85), hover: mix(accent, if dark { 0.35 } else { 0.3 }), hover_text: text, hover_dim: text }
    }
}

#[derive(Default)]
struct Painter {
    bus: Option<Connection>,
    theme: Theme,
    regular: Fonts,
    bold: Fonts,
    /// 最近一次的程序：标识、图标像素边长、信息。
    app: Option<(String, u32, AppInfo)>,
    /// 这次打开的菜单里的图标，按第一次绘制时的缩放取；换到别的缩放时重取。
    icons: (u32, mousetroke_labs::menu::Icons),
    wanted: Vec<MenuIcon>,
}

impl Painter {
    fn handle(&mut self, request: Request) -> Reply {
        match request {
            Request::Measure(mut node, metrics) => {
                self.refresh();
                node.measure(&metrics, &mut |label| self.regular.width(label, metrics.font) as f64);
                self.wanted = node.icons().into_iter().cloned().collect();
                self.icons.0 = 0;
                Reply::Measured(node)
            }
            Request::Draw { view, scale, fresh } => {
                if fresh {
                    self.refresh();
                }
                Reply::Drawn(match view {
                    View::Panel(panel) => vec![self.panel(&panel)],
                    View::Menu(cards, look) => cards.iter().map(|c| self.menu(c, look, scale as f32)).collect(),
                })
            }
        }
    }

    /// 读取 Plasma 当前的配色与界面字体（桌面门户提供）；读不到时用 Breeze 的默认值。
    fn refresh(&mut self) {
        type Groups = std::collections::HashMap<String, std::collections::HashMap<String, OwnedValue>>;
        self.bus = self.bus.take().or_else(|| Connection::session().ok());
        let names = ["org.freedesktop.appearance", "org.kde.kdeglobals.Colors:Window", "org.kde.kdeglobals.Colors:Selection", "org.kde.kdeglobals.General"];
        let (service, path, interface) = ("org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Settings");
        let reply = self.bus.as_ref().and_then(|bus| bus.call_method(Some(service), path, Some(interface), "ReadAll", &(&names[..],)).ok());
        let groups: Groups = reply.and_then(|m| m.body().deserialize().ok()).unwrap_or_default();
        let value = |group: usize, key: &str| groups.get(names[group]).and_then(|g| g.get(key));
        let text = |group: usize, key: &str| value(group, key).and_then(|v| v.downcast_ref::<String>().ok());
        // "239,240,241"
        let color = |group: usize, key: &str| {
            let parts: Vec<u32> = text(group, key)?.split(',').take(3).filter_map(|v| v.trim().parse().ok()).collect();
            <[u32; 3]>::try_from(parts).ok().map(|[r, g, b]| r << 16 | g << 8 | b)
        };
        let dark = value(0, "color-scheme").and_then(|v| v.downcast_ref::<u32>().ok()) == Some(1);
        let base = if dark { Theme { dark, background: 0x202326, text: 0xfcfcfc, ..Theme::default() } } else { Theme::default() };
        self.theme = Theme {
            dark,
            background: color(1, "BackgroundNormal").unwrap_or(base.background),
            text: color(1, "ForegroundNormal").unwrap_or(base.text),
            accent: color(2, "BackgroundNormal").unwrap_or(base.accent),
        };
        // "Noto Sans,10,-1,5,…"；没改过时没有这一项，Plasma 默认用 Noto Sans
        let family = text(3, "font").and_then(|f| f.split(',').next().map(str::to_owned)).unwrap_or_else(|| "Noto Sans".into());
        let lang = mousetroke_core::i18n::lang().tag();
        self.regular.select(&family, "regular", lang);
        self.bold.select(&family, "bold", lang);
    }

    fn texts(&mut self, image: &mut Image) {
        for text in std::mem::take(&mut image.texts) {
            let fonts = if text.bold { &mut self.bold } else { &mut self.regular };
            fonts.draw_line(&mut image.px, (image.w as usize, image.h as usize), &text);
        }
    }

    fn panel(&mut self, panel: &Panel) -> Card {
        let size = (ICON * panel.area.scale).ceil() as u32;
        if let Some(id) = panel.app.as_ref().filter(|id| !self.app.as_ref().is_some_and(|(i, s, _)| i == *id && *s == size)) {
            let entry = desktop::find(id);
            let icon = entry.as_ref().and_then(|e| icon(&desktop::icon_path(&e.icon)?, size));
            self.app = Some((id.clone(), size, AppInfo { name: entry.map(|e| e.name).filter(|n| !n.is_empty()), icon }));
        }
        let none = AppInfo { name: None, icon: None };
        let app = self.app.as_ref().filter(|_| panel.app.is_some()).map_or(&none, |a| &a.2);
        let mut image = art::render(panel, self.theme.dark, app);
        self.texts(&mut image);
        let (w, h) = panel.size();
        let margin = MARGIN as f64;
        Card { x: panel.origin.0 as f64 + margin, y: panel.origin.1 as f64 + margin, width: w as f64 - margin * 2.0, height: h as f64 - margin * 2.0, image }
    }

    fn menu(&mut self, card: &menu::Card, look: Look, s: f32) -> Card {
        let size = (look.metrics.icon as f32 * s).round() as u32;
        if self.icons.0 != size {
            let app = |id: &str| icon(&desktop::icon_path(&desktop::find(id)?.icon)?, size);
            self.icons = (size, mousetroke_labs::menu::load_icons(&self.wanted, size, &menu_icon::site_dir(&crate::system::log_path()), app));
        }
        let colors = if look.style.follows_desktop { self.theme.menu_colors() } else { *look.style.colors(self.theme.dark) };
        let mut image = mousetroke_labs::menu::render(card, &look.metrics, &colors, &self.icons.1, s);
        self.texts(&mut image);
        Card { x: card.x, y: card.y, width: card.width, height: card.height, image }
    }
}

/// 图标文件画成 `size` 见方；认不出的格式返回 None。
fn icon(path: &std::path::Path, size: u32) -> Option<Icon> {
    let data = std::fs::read(path).ok()?;
    if path.extension().is_some_and(|e| e == "svg") {
        let tree = usvg::Tree::from_data(&data, &usvg::Options::default(), &Default::default()).ok()?;
        let (mut target, w, h) = (Pixmap::new(size, size)?, tree.size().width(), tree.size().height());
        let k = size as f32 / w.max(h);
        resvg::render(&tree, Transform::from_row(k, 0.0, 0.0, k, (size as f32 - w * k) / 2.0, (size as f32 - h * k) / 2.0), &mut target.as_mut());
        return Some(Icon { size, px: art::image(&target, Vec::new()).px });
    }
    mousetroke_labs::menu::resize(&Pixmap::decode_png(&data).ok()?, size)
}
