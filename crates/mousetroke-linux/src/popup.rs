//! 弹出菜单的绘制：单独的线程里取系统配色和字体，画成图片交给覆盖层。
use std::sync::mpsc::{channel, Sender};

use mousetroke_core::panel::MARGIN;
use mousetroke_labs::panel::{self as art, Align, Image, Text};
use resvg::tiny_skia::{Pixmap, Stroke, Transform};
use zbus::blocking::Connection;
use zbus::zvariant::OwnedValue;

use crate::menu::{self, Node, ARROW_W, PAD, ROW_H, TEXT_X};
use crate::text::Fonts;

/// 菜单文字大小，与 Plasma 默认的 10 磅相当。
const FONT_SIZE: f32 = 13.33;
const RADIUS: f32 = 6.0;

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
    Menu(Vec<menu::Card>),
}

pub enum Request {
    /// 打开菜单前先量好文字宽度；同时重新读取系统配色。
    Measure(Node),
    Draw { view: View, scale: f64 },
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
            while let Request::Draw { .. } = next.1 {
                let Ok(newer) = rx.try_recv() else { break };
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

#[derive(Default)]
struct Painter {
    bus: Option<Connection>,
    theme: Theme,
    regular: Fonts,
}

impl Painter {
    fn handle(&mut self, request: Request) -> Reply {
        match request {
            Request::Measure(mut node) => {
                self.refresh();
                node.measure(&mut |label| self.regular.width(label, FONT_SIZE) as f64);
                Reply::Measured(node)
            }
            Request::Draw { view: View::Menu(cards), scale } => Reply::Drawn(cards.iter().map(|c| self.menu(c, scale as f32)).collect()),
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
    }

    fn texts(&mut self, image: &mut Image) {
        for text in std::mem::take(&mut image.texts) {
            self.regular.draw_line(&mut image.px, (image.w as usize, image.h as usize), &text);
        }
    }

    fn menu(&mut self, card: &menu::Card, s: f32) -> Card {
        let Theme { background, text, accent, dark } = self.theme;
        let (w, h) = (card.width as f32, card.height as f32);
        let pixels = |v: f32| ((v + MARGIN * 2.0) * s).ceil() as u32;
        let mut pm = Pixmap::new(pixels(w), pixels(h)).expect("card size is never zero");
        // 左上角对准整像素，边框才清晰
        let (left, tr) = ((MARGIN * s).round() / s, Transform::from_scale(s, s));
        let hair = s.round().max(1.0) / s;
        art::shadow(&mut pm, (left, left, w, h), RADIUS, tr);
        art::fill(&mut pm, art::rounded(left, left, w, h, RADIUS), background, 255, tr);
        let outline = |pm: &mut Pixmap, (x, y, w, h): (f32, f32, f32, f32), r: f32, color: u32, alpha: u8| {
            if let Some(path) = art::rounded(x + hair / 2.0, y + hair / 2.0, w - hair, h - hair, r - hair / 2.0) {
                pm.stroke_path(&path, &art::paint(color, alpha), &Stroke { width: hair, ..Default::default() }, tr, None);
            }
        };
        outline(&mut pm, (left, left, w, h), RADIUS, text, 48);
        let mut texts = Vec::new();
        for (i, row) in card.rows.iter().enumerate() {
            // 行的上下边落在整像素上，每行的高亮一样高
            let edge = |i: usize| ((left + PAD as f32 + i as f32 * ROW_H as f32) * s).round() / s;
            let (top, bottom) = (edge(i), edge(i + 1));
            let mid = (top + bottom) / 2.0;
            if row.selected {
                let area = (left + PAD as f32, top, w - PAD as f32 * 2.0, bottom - top);
                art::fill(&mut pm, art::rounded(area.0, area.1, area.2, area.3, 4.0), accent, if dark { 90 } else { 76 }, tr);
                outline(&mut pm, area, 4.0, accent, 255);
            }
            let mut width = w - TEXT_X as f32 * 2.0;
            if row.sub {
                width -= ARROW_W as f32;
                let x = left + w - TEXT_X as f32 - 4.0;
                art::line(&mut pm, &[(x, mid - 4.0), (x + 4.0, mid), (x, mid + 4.0)], text, 200, 1.4, tr);
            }
            texts.push(Text { text: row.label.clone(), x: (left + TEXT_X as f32) * s, y: mid * s, w: width * s, size: FONT_SIZE * s, color: text, align: Align::Left, bold: false });
        }
        let (scroll, total) = card.scroll;
        if total > card.rows.len() {
            let (body, shown) = (card.rows.len() as f32 * ROW_H as f32, card.rows.len());
            let thumb = (body * shown as f32 / total as f32).max(16.0);
            let y = left + PAD as f32 + (body - thumb) * scroll as f32 / (total - shown) as f32;
            art::fill(&mut pm, art::rounded(left + w - 4.0, y, 3.0, thumb, 1.5), text, 90, tr);
        }
        let mut image = art::image(&pm, texts);
        self.texts(&mut image);
        Card { x: card.x, y: card.y, width: card.width, height: card.height, image }
    }
}
