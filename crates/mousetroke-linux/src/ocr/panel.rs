//! 用与菜单相同的 Wayland 浮层。Markdown 只渲染 core 解析出的格式，不加载网页或远程图片。
use super::{ResultText, Session};
use crate::{
    clipboard, launch, llm,
    overlay::{Display, Input},
    popup::Card,
};
use cairo::{Context, Format, ImageSurface};
use gdk_pixbuf::{
    glib::{
        markup_escape_text,
        translate::{from_glib_full, ToGlibPtr},
    },
    Pixbuf,
};
use mousetroke_core::{
    i18n::{keys, t},
    llm::markdown::{self, Block, Span},
    panel::MARGIN,
    schema::MouseButton,
    snip::{self, Rect},
    vars,
};
use mousetroke_labs::panel::Image;
use pango::Layout;
use std::sync::mpsc;

#[link(name = "pangocairo-1.0")]
unsafe extern "C" {
    fn pango_cairo_create_layout(cr: *mut cairo::ffi::cairo_t) -> *mut pango::ffi::PangoLayout;
    fn pango_cairo_show_layout(cr: *mut cairo::ffi::cairo_t, layout: *mut pango::ffi::PangoLayout);
}

// #328 系统风格。浮层在打开时跟随 Plasma 的深浅色。
pub(super) struct Style {
    bg: u32,
    edge: u32,
    text: u32,
    muted: u32,
    hover: u32,
    divider: u32,
    accent: u32,
    on_accent: u32,
    shadow: f64,
    near: f64,
}

const LIGHT: Style = Style {
    bg: 0xfcfcfc,
    edge: 0xd4d4d4,
    text: 0x1b1b1b,
    muted: 0x5d5d5d,
    hover: 0xe9e9e9,
    divider: 0xe3e3e3,
    accent: 0x0067c0,
    on_accent: 0xffffff,
    shadow: 0.16,
    near: 0.08,
};
const DARK: Style = Style {
    bg: 0x2b2b2b,
    edge: 0x454545,
    text: 0xf3f3f3,
    muted: 0xb8b8b8,
    hover: 0x404040,
    divider: 0x434343,
    accent: 0x60cdff,
    on_accent: 0x1b1b1b,
    shadow: 0.5,
    near: 0.35,
};

pub(super) fn style() -> &'static Style {
    let scheme = || {
        let reply = zbus::blocking::Connection::session()
            .ok()?
            .call_method(
                Some("org.freedesktop.portal.Desktop"),
                "/org/freedesktop/portal/desktop",
                Some("org.freedesktop.portal.Settings"),
                "ReadOne",
                &("org.freedesktop.appearance", "color-scheme"),
            )
            .ok()?;
        u32::try_from(reply.body().deserialize::<zbus::zvariant::OwnedValue>().ok()?).ok()
    };
    if scheme() == Some(1) {
        &DARK
    } else {
        &LIGHT
    }
}

fn color(ctx: &Context, rgb: u32) {
    let c = |v: u32| (v & 255) as f64 / 255.;
    ctx.set_source_rgb(c(rgb >> 16), c(rgb >> 8), c(rgb));
}

fn rounded(ctx: &Context, area: Rect, radius: f64) {
    use std::f64::consts::FRAC_PI_2 as quarter;
    let (l, r, t, b) = (area.x as f64 + radius, area.right() as f64 - radius, area.y as f64 + radius, area.bottom() as f64 - radius);
    ctx.new_sub_path();
    for (x, y, a) in [(r, t, -1.), (r, b, 0.), (l, b, 1.), (l, t, 2.)] {
        ctx.arc(x, y, radius, a * quarter, (a + 1.) * quarter);
    }
    ctx.close_path();
}

impl Style {
    fn frame(&self, ctx: &Context, area: Rect) -> Result<(), String> {
        // 两层软阴影，限制在浮层已有的 16px 外沿内。
        for (dy, spread, alpha) in [(4, 12, self.shadow), (1, 3, self.near)] {
            ctx.set_source_rgba(0., 0., 0., alpha / (2. * spread as f64));
            for i in 1..=spread {
                rounded(ctx, Rect { y: area.y + dy, ..area }.inflate(i), 8. + i as f64);
                ctx.fill().map_err(err)?;
            }
        }
        color(ctx, self.edge);
        rounded(ctx, area, 8.);
        ctx.fill().map_err(err)?;
        color(ctx, self.bg);
        rounded(ctx, area.inflate(-1), 7.);
        ctx.fill().map_err(err)
    }

    fn button(&self, ctx: &Context, area: Rect, title: &str, primary: bool, hover: bool) -> Result<(), String> {
        let background = if primary {
            self.accent
        } else if hover {
            self.hover
        } else {
            self.bg
        };
        color(ctx, background);
        rounded(ctx, area, 4.);
        ctx.fill().map_err(err)?;
        color(ctx, if primary { self.on_accent } else { self.text });
        label(ctx, title, area);
        Ok(())
    }
}

fn escaped(s: &str) -> String {
    markup_escape_text(s).into()
}

fn spans(parts: &[Span]) -> String {
    parts
        .iter()
        .map(|span| {
            let mut s = escaped(&span.text);
            if span.code {
                s = format!("<tt>{s}</tt>");
            }
            if span.bold {
                s = format!("<b>{s}</b>");
            }
            if span.italic {
                s = format!("<i>{s}</i>");
            }
            if span.link.is_some() {
                s = format!("<u>{s}</u>");
            }
            s
        })
        .collect()
}

fn formatted(source: &str) -> String {
    let Some(blocks) = markdown::parse(source) else { return escaped(source) };
    blocks
        .into_iter()
        .map(|block| match block {
            Block::Text(line) => {
                let mut s = spans(&line.spans);
                if line.heading > 0 {
                    s = format!("<big><b>{s}</b></big>");
                }
                if let Some(marker) = line.marker {
                    s = format!("{} {s}", escaped(&marker));
                }
                if line.quote {
                    s = format!("│ <i>{s}</i>");
                }
                format!("{}{s}", "  ".repeat(line.level))
            }
            Block::Code { text, .. } => format!("<tt>{}</tt>", escaped(&text)),
            Block::Table(rows) => rows
                .iter()
                .enumerate()
                .map(|(i, row)| {
                    let line = row.iter().map(|cell| spans(cell)).collect::<Vec<_>>().join("   │   ");
                    if i == 0 {
                        format!("<b>{line}</b>")
                    } else {
                        line
                    }
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Block::Rule => "────────────────────".into(),
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn layout(ctx: &Context, markup: &str, width: i32) -> Layout {
    // SAFETY: PangoCairo 返回新引用；ctx 在调用期间有效。
    let layout: Layout = unsafe { from_glib_full(pango_cairo_create_layout(ctx.to_raw_none())) };
    let lang = mousetroke_core::i18n::lang().tag();
    let mut font = pango::FontDescription::from_string("Noto Sans 14px");
    font.set_family(&format!("Noto Sans,{}", crate::text::fallback(lang)));
    layout.set_font_description(Some(&font));
    layout.set_width(width * pango::SCALE);
    layout.set_wrap(pango::WrapMode::WordChar);
    layout.set_spacing(3 * pango::SCALE);
    layout.set_markup(&format!("<span lang=\"{lang}\">{markup}</span>"));
    layout
}

fn draw(ctx: &Context, text: &Layout, x: i32, y: i32) {
    ctx.move_to(x as f64, y as f64);
    // SAFETY: 两个对象在调用期间均由调用者持有。
    unsafe { pango_cairo_show_layout(ctx.to_raw_none(), text.to_glib_none().0) };
}

fn label(ctx: &Context, text: &str, area: Rect) {
    let line = layout(ctx, &escaped(text), area.w);
    line.set_alignment(pango::Alignment::Center);
    let (_, height) = line.pixel_size();
    draw(ctx, &line, area.x, area.y + (area.h - height) / 2);
}

fn rect(ctx: &Context, area: Rect) {
    ctx.rectangle(area.x as f64, area.y as f64, area.w as f64, area.h as f64);
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Session {
    fn card(&self, area: Rect, paint: impl FnOnce(&Context) -> Result<(), String>) -> Result<Card, String> {
        let scale = self.screen.scale;
        let margin = (MARGIN as f64 * scale).round() as i32;
        let size = |v| (v as f64 * scale).round() as i32 + 2 * margin;
        let (w, h) = (size(area.w), size(area.h));
        let surface = ImageSurface::create(Format::ARgb32, w, h).map_err(err)?;
        let ctx = Context::new(&surface).map_err(err)?;
        ctx.translate(margin as f64, margin as f64);
        ctx.scale(scale, scale);
        ctx.translate(-f64::from(area.x), -f64::from(area.y));
        paint(&ctx)?;
        drop(ctx);
        let bytes = surface.take_data().map_err(err)?;
        let px = bytes.as_chunks::<4>().0.iter().copied().map(u32::from_ne_bytes).collect();
        Ok(Card {
            x: area.x.into(),
            y: area.y.into(),
            width: area.w.into(),
            height: area.h.into(),
            image: Image { w: w as u32, h: h as u32, px, texts: vec![] },
        })
    }

    fn center(&self, w: i32, h: i32) -> Rect {
        let [x, y, width, height] = self.screen.work;
        let (w, h) = (w.min(width as i32 - 24), h.min(height as i32 - 24));
        Rect::new(x as i32 + (width as i32 - w) / 2, y as i32 + (height as i32 - h) / 2, w, h)
    }

    fn inputs(&self, display: &mut Display, timeout: i32) -> Result<Option<Vec<Input>>, String> {
        display.step(false, &self.screen).map_err(err)?;
        let mut fd = libc::pollfd { fd: display.fd(), events: libc::POLLIN, revents: 0 };
        // SAFETY: fd 指向一个有效 pollfd，显示连接在等待期间保持打开。
        if unsafe { libc::poll(&mut fd, 1, timeout) } > 0 {
            display.step(true, &self.screen).map_err(err)?;
        }
        let events = display.take_inputs();
        if !self.active() || events.iter().any(|e| matches!(e, Input::Key(1, true) | Input::Leave | Input::Button(MouseButton::Right, true))) {
            return Ok(None);
        }
        Ok(Some(events))
    }

    pub(super) fn select(&self, image: Pixbuf, bounds: Rect, initial: Option<Rect>) -> Result<Option<Rect>, String> {
        let mut display = Display::connect(Default::default(), Default::default()).map_err(err)?;
        let mut pixels = Vec::with_capacity((image.width() * image.height() * 4) as usize);
        for row in image.read_pixel_bytes().chunks(image.rowstride() as usize) {
            for p in row.chunks_exact(image.n_channels() as usize).take(image.width() as usize) {
                pixels.extend_from_slice(&[p[2], p[1], p[0], 255]);
            }
        }
        let bg = ImageSurface::create_for_data(pixels, Format::Rgb24, image.width(), image.height(), image.width() * 4).map_err(err)?;
        let (mut at, mut selection, mut drag) = ((0, 0), initial.unwrap_or_default(), None);
        let hint = Rect::new(bounds.x + (bounds.w - 520) / 2, bounds.y + 25, 520, 50);
        let ok = Rect::new(hint.right() - 96, hint.y + 8, 88, 34);
        let mut dirty = true;
        loop {
            if dirty {
                let card = self.card(bounds, |ctx| {
                    ctx.save().map_err(err)?;
                    ctx.translate(bounds.x.into(), bounds.y.into());
                    ctx.scale(bounds.w as f64 / bg.width() as f64, bounds.h as f64 / bg.height() as f64);
                    ctx.set_source_surface(&bg, 0., 0.).map_err(err)?;
                    ctx.paint().map_err(err)?;
                    ctx.restore().map_err(err)?;
                    ctx.set_source_rgba(0., 0., 0., 0.42);
                    rect(ctx, bounds);
                    rect(ctx, selection);
                    ctx.set_fill_rule(cairo::FillRule::EvenOdd);
                    ctx.fill().map_err(err)?;
                    ctx.set_source_rgb(0.1, 0.68, 1.);
                    rect(ctx, selection);
                    ctx.stroke().map_err(err)?;
                    self.style.frame(ctx, hint)?;
                    color(ctx, self.style.text);
                    label(ctx, t(keys::LINUX_OCR_SELECT), Rect { x: hint.x + 8, w: hint.w - 112, ..hint });
                    self.style.button(ctx, ok, t(keys::COMMON_OK), true, false)
                })?;
                display.capture(&self.screen, vec![card]);
                dirty = false;
            }
            let Some(events) = self.inputs(&mut display, 150)? else { return Ok(None) };
            for input in events {
                let usable = selection.w >= 10 && selection.h >= 10;
                match input {
                    Input::Move(x, y) => {
                        at = bounds.clamp_point((x as i32, y as i32));
                        if let Some((start, old, handle)) = drag {
                            selection = match handle {
                                Some(h) => snip::drag(&old, h, start, at, &bounds),
                                None => Rect::from_points(start, at),
                            };
                            dirty = true;
                        }
                    }
                    Input::Button(MouseButton::Left, true) if usable && ok.contains(at) => return Ok(Some(selection)),
                    Input::Key(28, true) if usable => return Ok(Some(selection)),
                    Input::Button(MouseButton::Left, true) => drag = Some((at, selection, snip::hit_handle(&selection, at, 6))),
                    Input::Button(MouseButton::Left, false) => {
                        drag = None;
                    }
                    _ => {}
                }
            }
        }
    }

    pub(super) fn wait<T: Send + 'static>(&self, title: &str, job: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<Option<T>, String> {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(job());
        });
        let mut display = Display::connect(Default::default(), Default::default()).map_err(err)?;
        let area = self.center(300, 66);
        let card = self.card(area, |ctx| {
            self.style.frame(ctx, area)?;
            color(ctx, self.style.text);
            label(ctx, title, area);
            Ok(())
        })?;
        display.capture(&self.screen, vec![card]);
        loop {
            match rx.try_recv() {
                Ok(result) => return result.map(Some),
                Err(mpsc::TryRecvError::Disconnected) => return Err(t(keys::OCR_INTERRUPTED).into()),
                Err(mpsc::TryRecvError::Empty) => {}
            }
            if self.inputs(&mut display, 60)?.is_none() {
                return Ok(None);
            }
        }
    }

    pub(super) fn show(&self, result: ResultText, install: bool) -> Result<(), String> {
        let mut display = Display::connect(Default::default(), Default::default()).map_err(err)?;
        let bounds = self.center(if install { 620 } else { 560 }, 460);
        let style = self.style;
        let mut translation: Option<String> = None;
        let mut failure = None;
        let mut copied = false;
        let mut at = (0, 0);
        // 在相同缩放下先排版，按实际行高定卡片高度。滚动只改变绘制起点。
        let surface = ImageSurface::create(Format::ARgb32, 1, 1).map_err(err)?;
        let measure = Context::new(&surface).map_err(err)?;
        measure.scale(self.screen.scale, self.screen.scale);
        'page: loop {
            let title = if translation.is_some() { t(keys::READ_SOURCE_TRANSLATION) } else { &result.title };
            let title = layout(&measure, &format!("<b>{}</b>", escaped(failure.take().as_deref().unwrap_or(title))), bounds.w - 32);
            let content = translation.as_ref().unwrap_or(&result.text);
            let markup = if install { format!("<tt>{}</tt>", escaped(content)) } else { formatted(content) };
            let text = layout(&measure, &markup, bounds.w - 40);
            let top = 24 + title.pixel_size().1;
            // 按 Pango 排好的整行滚动，标题、正文和代码的行高不同。
            let mut lines = vec![0];
            let mut iter = text.iter();
            loop {
                lines.push((iter.line_yrange().1 + pango::SCALE - 1) / pango::SCALE);
                if !iter.next_line() {
                    break;
                }
            }
            let height = *lines.last().unwrap();
            let area = self.center(bounds.w, (top + height + 64).min(bounds.h));
            let body = Rect::new(area.x + 16, area.y + top, area.w - 40, area.h - top - 64);
            let limit = lines.partition_point(|&y| y < height - body.h);
            let mut first = 0usize;
            let width = ((area.w - 28) / 4).min(118);
            let buttons = |i| Rect::new(area.right() - 8 - width - i * (width + 4), area.bottom() - 42, width, 34);
            let hovered = |at| (0..4).find(|&i| buttons(i).contains(at));
            let mut dirty = true;
            loop {
                if dirty {
                    let card = self.card(area, |ctx| {
                        style.frame(ctx, area)?;
                        color(ctx, style.text);
                        draw(ctx, &title, area.x + 16, area.y + 12);
                        ctx.save().map_err(err)?;
                        let offset = lines[first];
                        let end = lines.partition_point(|&y| y <= offset + body.h) - 1;
                        rect(ctx, Rect { h: lines[end] - offset, ..body });
                        ctx.clip();
                        draw(ctx, &text, body.x, body.y - offset);
                        ctx.restore().map_err(err)?;
                        if limit > 0 {
                            color(ctx, style.muted);
                            let h = (body.h * body.h / height).max(16);
                            let y = body.y + ((body.h - h) as i64 * offset as i64 / lines[limit] as i64) as i32;
                            rounded(ctx, Rect::new(area.right() - 10, y, 3, h), 1.5);
                            ctx.fill().map_err(err)?;
                        }
                        color(ctx, style.divider);
                        rect(ctx, Rect::new(area.x + 12, area.bottom() - 51, area.w - 24, 1));
                        ctx.fill().map_err(err)?;
                        for (i, key) in [
                            if copied { keys::READ_COPIED } else { keys::READ_COPY },
                            keys::COMMON_CLOSE,
                            keys::READ_SEARCH,
                            if translation.is_some() { keys::READ_ORIGINAL } else { keys::READ_TRANSLATE },
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            if i >= 2 && result.links.is_none() {
                                break;
                            }
                            let button = buttons(i as i32);
                            style.button(ctx, button, t(key), i == 0, button.contains(at))?;
                        }
                        Ok(())
                    })?;
                    display.capture(&self.screen, vec![card]);
                    dirty = false;
                }
                let Some(events) = self.inputs(&mut display, 150)? else { return Ok(()) };
                for input in events {
                    match input {
                        Input::Move(x, y) => {
                            let next = (x as i32, y as i32);
                            dirty |= hovered(at) != hovered(next);
                            at = next;
                        }
                        Input::Out => {
                            at = (0, 0);
                            dirty = true;
                        }
                        Input::Wheel(n) => {
                            first = first.saturating_add_signed(2 * n as isize).min(limit);
                            dirty = true;
                        }
                        Input::Button(MouseButton::Left, true) if buttons(1).contains(at) => return Ok(()),
                        Input::Button(MouseButton::Left, true) if buttons(0).contains(at) => {
                            clipboard::set_text(content).map_err(err)?;
                            copied = true;
                            dirty = true;
                        }
                        Input::Button(MouseButton::Left, true) if buttons(3).contains(at) || buttons(2).contains(at) => {
                            let Some(links) = &result.links else { continue };
                            let search = buttons(2).contains(at);
                            if search || !result.translate_with_model {
                                let url = if search { &links.search_url } else { &links.translate_url };
                                let url = url.replace("%MS_SELECTED_TEXT%", &vars::url_encode(&result.text));
                                if launch::open_url(&url, None).is_ok() {
                                    return Ok(());
                                }
                                failure = Some(t(keys::READ_OPEN_FAILED).to_string());
                                continue 'page;
                            }
                            if translation.is_none() {
                                let settings = llm::load().and_then(|store| store.settings().map_err(|e| e.message()));
                                let (text, lang) = (result.text.clone(), links.language);
                                drop(display);
                                match self.wait(t(keys::READ_TRANSLATING), move || llm::translate(&settings?, &text, lang).map_err(|e| e.message())) {
                                    Ok(Some(text)) => translation = Some(text),
                                    Ok(None) => return Ok(()),
                                    Err(reason) => failure = Some(reason),
                                }
                                display = Display::connect(Default::default(), Default::default()).map_err(err)?;
                            } else {
                                translation = None;
                            }
                            copied = false;
                            continue 'page;
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}

#[test]
fn answer_formats_markdown_but_escapes_model_supplied_markup() {
    let shown = formatted("**Answer**\n\n`<span>1 & 2</span>`");
    assert!(shown.contains("<b>Answer</b>"));
    assert!(shown.contains("<tt>&lt;span&gt;1 &amp; 2&lt;/span&gt;</tt>"));
}
