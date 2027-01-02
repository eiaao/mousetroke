//! 复用手势外框和选区几何。在单独的工作线程抓屏；本机识别不访问钱包或网络。
mod panel;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Duration;

use gdk_pixbuf::{prelude::PixbufLoaderExt, InterpType, Pixbuf, PixbufLoader};
use mousetroke_core::i18n::{keys, lang, t, tf, Lang};
use mousetroke_core::ocr::{self, OcrEngine};
use mousetroke_core::presets::native::{NativeAction, ReadPanel, SnipSelection};
use mousetroke_core::snip::Rect;
use mousetroke_core::vars::Vars;
use mousetroke_engine::push_toast;

use crate::{clipboard, kwin::Screen, llm};

struct Session {
    screen: Screen,
    style: &'static panel::Style,
    live: Arc<AtomicBool>,
}

struct ResultText {
    title: String,
    text: String,
    links: Option<ReadPanel>,
    translate_with_model: bool,
}

fn language(lang: Lang) -> &'static str {
    match lang {
        Lang::ZhCn => "chi_sim",
        Lang::ZhTw => "chi_tra",
        Lang::JaJp => "jpn",
        Lang::KoKr => "kor",
        Lang::EsEs => "spa",
        Lang::DeDe => "deu",
        Lang::FrFr => "fra",
        Lang::ItIt => "ita",
        Lang::PtBr => "por",
        Lang::RuRu => "rus",
        Lang::EnUs | Lang::QpsPloc => "eng",
    }
}

fn missing() -> Option<String> {
    let code = language(lang());
    let output = Command::new("tesseract").arg("--list-langs").output().ok();
    let list = output.as_ref().map(|o| String::from_utf8_lossy(&o.stdout)).unwrap_or_default();
    if [code, "eng"].iter().all(|s| list.lines().any(|l| l == *s)) {
        return None;
    }
    let mut cmd = "sudo apt install tesseract-ocr tesseract-ocr-eng".to_string();
    if code != "eng" {
        cmd += &format!(" tesseract-ocr-{}", code.replace('_', "-"));
    }
    Some(cmd)
}

fn local(image: &[u8]) -> Result<String, String> {
    let code = language(lang());
    let languages = if code == "eng" { code.into() } else { format!("{code}+eng") };
    let failed = || tf(keys::OCR_FAILED, &[("error", "Tesseract")]);
    let mut child = Command::new("tesseract")
        .args(["stdin", "stdout", "-l", &languages, "--psm", "6"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| failed())?;
    let sent = child.stdin.take().unwrap().write_all(image);
    let out = child.wait_with_output().map_err(|_| failed())?;
    if sent.is_err() || !out.status.success() {
        return Err(failed());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().lines().map(|l| ocr::join_words(l.split_whitespace())).collect::<Vec<_>>().join("\n"))
}

// Spectacle 需要文件名。仅使用会话的私有 tmpfs，载入后立刻删除，包括解码失败时。
fn capture() -> Option<Pixbuf> {
    let dir = gdk_pixbuf::glib::mkdtemp(std::path::PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("mousetroke-XXXXXX"))?;
    let path = dir.join("frame.png");
    let status = Command::new("spectacle").args(["-b", "-n", "-f", "-o"]).arg(&path).output();
    let image = status.ok().filter(|out| out.status.success()).and_then(|_| Pixbuf::from_file(&path).ok());
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_dir(dir);
    image
}

fn crop(frame: &Pixbuf, desktop: Rect, area: Rect) -> Pixbuf {
    let x = |x| (((x - desktop.x) as f64 * frame.width() as f64 / desktop.w as f64).round() as i32).clamp(0, frame.width());
    let y = |y| (((y - desktop.y) as f64 * frame.height() as f64 / desktop.h as f64).round() as i32).clamp(0, frame.height());
    frame.new_subpixbuf(x(area.x), y(area.y), x(area.right()) - x(area.x), y(area.bottom()) - y(area.y))
}

/// 把标注合成的 PNG（`board.png()`）解码回图像。失败直接报错，不退回原图：盖住的内容不能再被识别。
fn decode(png: &[u8]) -> Result<Pixbuf, String> {
    let failed = || tf(keys::SNIP_FAILED, &[("error", "PNG")]);
    let loader = PixbufLoader::new();
    loader.write(png).map_err(|_| failed())?;
    loader.close().map_err(|_| failed())?;
    loader.pixbuf().ok_or_else(failed)
}

fn gesture(vars: &Vars) -> Option<Rect> {
    let num = |k: &str| vars.get(k)?.parse().ok();
    Some(Rect::from_points((num("MS_GESTURE_LEFT")?, num("MS_GESTURE_TOP")?), (num("MS_GESTURE_RIGHT")?, num("MS_GESTURE_BOTTOM")?)))
}

pub fn run(action: NativeAction, vars: Vars, screen: Screen, (x, y, w, h): (i32, i32, i32, i32), live: Arc<AtomicBool>) {
    let session = Session { screen, live, style: panel::style() };
    if let Err(e) = session.start(action, vars, Rect::new(x, y, w, h)) {
        if session.active() {
            push_toast(e, 3500);
        }
    }
}

impl Session {
    fn active(&self) -> bool {
        self.live.load(Ordering::Acquire)
    }

    fn start(&self, mut action: NativeAction, vars: Vars, desktop: Rect) -> Result<(), String> {
        let (selection, model, panel) = match &action {
            NativeAction::Ocr { selection, engine, panel } => (*selection, *engine == OcrEngine::Llm, panel.is_some()),
            NativeAction::Snip { selection, .. } => (*selection, false, false),
            NativeAction::Ask { selection, panel, .. } => (*selection, true, *panel),
            _ => return Ok(()),
        };
        if !model && !matches!(action, NativeAction::Snip { .. }) {
            if let Some(text) = missing() {
                return self.show(ResultText { title: t(keys::LINUX_OCR_INSTALL).into(), text, links: None, translate_with_model: false }, true);
            }
        }
        // 主线程已经清空轨迹并 flush，等合成器呈现干净的一帧。
        std::thread::sleep(Duration::from_millis(90));
        if !self.active() {
            return Ok(());
        }
        let failed = || tf(keys::SNIP_FAILED, &[("error", "Spectacle (kde-spectacle)")]);
        let frame = capture().ok_or_else(failed)?;
        if !self.active() {
            return Ok(());
        }
        let s = &self.screen;
        let bounds = Rect::new(s.x as i32, s.y as i32, s.width as i32, s.height as i32);
        let stroke = gesture(&vars).and_then(|r| r.intersect(&bounds)).filter(|r| r.w >= 10 && r.h >= 10);
        let (area, marked) = match stroke.filter(|_| selection == SnipSelection::GestureCopy) {
            Some(r) if matches!(action, NativeAction::Snip { .. }) => {
                let png = crop(&frame, desktop, r).save_to_bufferv("png", &[]).map_err(|_| failed())?;
                return panel::copy_png(png);
            }
            Some(r) => (r, None),
            None => {
                let initial = stroke.filter(|_| selection == SnipSelection::Gesture);
                let Some((r, marked)) = self.select(crop(&frame, desktop, bounds), bounds, initial, &action)? else { return Ok(()) };
                // 标注工具条的识字按钮：本机识别标注后的画面并复制。
                if matches!(action, NativeAction::Snip { .. }) {
                    if let Some(text) = missing() {
                        return self
                            .show(ResultText { title: t(keys::LINUX_OCR_INSTALL).into(), text, links: None, translate_with_model: false }, true);
                    }
                    action = NativeAction::Ocr { selection, engine: OcrEngine::System, panel: None };
                }
                (r, marked)
            }
        };
        if !self.active() {
            return Ok(());
        }
        // 有标注时识别标注后的画面；合成或解码失败直接报错，不退回原图。
        let image = match marked {
            Some(png) => decode(&png)?,
            None => crop(&frame, desktop, area),
        };
        let (w, h) = (image.width(), image.height());
        let scale = if model {
            (64. / w.min(h) as f64).max(1.).min(2560. / w.max(h) as f64)
        } else if w.max(h) < 2000 {
            2.
        } else {
            1.
        };
        let scaled = if scale == 1. {
            image
        } else {
            image.scale_simple(((w as f64 * scale) as i32).max(1), ((h as f64 * scale) as i32).max(1), InterpType::Bilinear).ok_or_else(failed)?
        };
        let bytes = scaled.save_to_bufferv("png", &[]).map_err(|_| tf(keys::SNIP_FAILED, &[("error", "PNG")]))?;
        drop(scaled);
        drop(frame);
        let settings = if model { Some(llm::load()?.settings().map_err(|e| e.message())?) } else { None };
        if !self.active() {
            return Ok(());
        }
        let ask = matches!(action, NativeAction::Ask { .. });
        let result = self.wait(t(if ask { keys::ASK_GENERATING } else { keys::READ_RECOGNIZING }), move |live| {
            let (text, title, links, translate) = match (action, settings) {
                (NativeAction::Ask { ask, .. }, Some(settings)) => {
                    let answer = llm::ask(&settings, &bytes, &ask, live).map_err(|e| e.message())?;
                    let mut title = tf(keys::ASK_TITLE, &[("name", &ask.name)]);
                    if answer.cut {
                        title += &format!(" · {}", t(keys::ASK_CUT));
                    }
                    (answer.raw.unwrap_or(answer.text), title, None, false)
                }
                (NativeAction::Ocr { panel, .. }, Some(settings)) => {
                    (llm::recognize(&settings, &bytes, live).map_err(|e| e.message())?, t(keys::READ_SOURCE_LLM).into(), panel, !settings.ocr_only)
                }
                (NativeAction::Ocr { panel, .. }, None) => (local(&bytes)?, "Tesseract".into(), panel, false),
                _ => unreachable!(),
            };
            Ok(ResultText { text, title, links, translate_with_model: translate })
        })?;
        let Some(result) = result.filter(|_| self.active()) else { return Ok(()) };
        if result.text.is_empty() {
            return Err(t(if ask { keys::ASK_EMPTY } else { keys::OCR_EMPTY }).into());
        }
        if panel {
            return self.show(result, false);
        }
        clipboard::set_text(&result.text).map_err(|e| e.to_string())?;
        push_toast(tf(if ask { keys::ASK_COPIED } else { keys::OCR_COPIED }, &[("text", &ocr::preview(&result.text, 36))]), 1800);
        Ok(())
    }
}
