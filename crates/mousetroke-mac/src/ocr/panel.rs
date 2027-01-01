//! 显示识别出的文字的小面板：文字可以选中、改正，下面是复制、翻译、搜索。
//! 按 Esc、点外面、切换桌面都会关闭。只在主线程使用；文字不写日志、不落盘。
use super::window::{board, clear_of, primary_height, rect, screen_of, Input, KeyPanel, LABEL_INSET};
use super::Task;
use mousetroke_core::i18n::{keys, t};
use mousetroke_core::llm::Settings;
use mousetroke_core::presets::native::ReadPanel;
use mousetroke_core::snip::Rect;
use objc2::rc::Retained;
use objc2::{sel, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBox, NSButton, NSColor, NSEventModifierFlags, NSEventType, NSFont, NSScrollView, NSScrollerStyle, NSStatusWindowLevel, NSTextField, NSTextInputClient, NSTextView, NSWorkspace,
};
use objc2_core_foundation::CGSize;
use objc2_foundation::{ns_string, NSString, NSURL};
use std::cell::RefCell;

const COPY: isize = 1;
const TRANSLATE: isize = 2;
const SEARCH: isize = 3;
const CANCEL: isize = 4;
const CLOSE: isize = 5;

const PAD: f64 = 12.0;
const GAP: f64 = 8.0;
const MIN_INNER: f64 = 300.0;
const MAX_INNER: f64 = 480.0;
const MAX_LINES: f64 = 10.0;
const FONT: f64 = 13.0;

struct State {
    window: Retained<KeyPanel>,
    board: Retained<NSBox>,
    note: Retained<NSTextField>,
    scroll: Retained<NSScrollView>,
    text: Retained<NSTextView>,
    copy: Retained<NSButton>,
    translate: Retained<NSButton>,
    search: Retained<NSButton>,
    cancel: Retained<NSButton>,
    close: Retained<NSButton>,
    /// 提问面板没有翻译、搜索按钮，复制时取排版前的原文。
    links: Option<ReadPanel>,
    raw: Option<String>,
    translator: Option<Settings>,
    original: Option<String>,
    /// 正在识别；关掉面板就不用再识别了。
    busy: Option<Task>,
    place: Place,
    /// 上次放的左上角；窗口不在这里了，就是用户拖动过。
    placed: Option<(i32, i32)>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// 只在闭包里借用：改窗口时系统会回调面板，那时不能还借着。
fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|s| s.borrow_mut().as_mut().map(f))
}

/// 面板放在哪里：打开时定好上下，之后高度变了也不换边。
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    area: Rect,
    /// 屏幕上除去菜单栏和程序坞的部分。
    screen: Rect,
    below: bool,
    /// 用户拖到的，或者为避开系统提示挪到的左上角，之后以它为准。
    dragged: Option<(i32, i32)>,
}

impl Place {
    /// `tallest`：面板最高会有多高。
    fn new(area: Rect, screen: Rect, tallest: i32) -> Self {
        let gap = GAP as i32;
        let (above, below) = (area.y - gap - screen.y, screen.bottom() - area.bottom() - gap);
        Self { area, screen, below: below >= tallest || below >= above, dragged: None }
    }

    fn rect(&self, (w, h): (i32, i32)) -> Rect {
        if let Some((x, y)) = self.dragged {
            return Rect::new(x, y, w, h).clamp_into(&self.screen);
        }
        let gap = GAP as i32;
        let y = if self.below { self.area.bottom() + gap } else { self.area.y - gap - h };
        Rect::new(self.area.x, y, w, h).clamp_into(&self.screen)
    }
}

fn inner_width(area: Rect, buttons: f64) -> f64 {
    (area.w as f64 - 2.0 * PAD).clamp(MIN_INNER, MAX_INNER).max(buttons)
}

/// 打开面板，等识别结果。
pub fn wait(mtm: MainThreadMarker, area: Rect, links: Option<ReadPanel>, task: Task) -> Result<(), String> {
    let note = if links.is_some() { keys::READ_RECOGNIZING } else { keys::ASK_GENERATING };
    open(mtm, area, links, Some(task), t(note), "")
}

/// 打开面板，直接显示文字。
pub fn show(mtm: MainThreadMarker, area: Rect, links: ReadPanel, note: &str, text: &str) -> Result<(), String> {
    open(mtm, area, Some(links), None, note, text)
}

/// 识别还没结束，换一句说明。
pub fn set_note(text: &str) {
    with(|s| s.note.setStringValue(&NSString::from_str(text)));
    layout();
}

/// 识别结束。
pub fn finish(note: &str, text: &str) {
    with(|s| {
        s.busy = None;
        s.note.setStringValue(&NSString::from_str(note));
        s.text.setString(&NSString::from_str(text));
    });
    layout();
}

pub fn finish_model(note: &str, text: String, translator: Option<Settings>) {
    with(|s| {
        s.busy = None;
        s.translator = translator;
        s.note.setStringValue(&NSString::from_str(note));
        if s.links.is_none() {
            s.raw = Some(text.clone());
            // 安全：文字存储由主线程上的文字框持有。
            if let (Some(rendered), Some(storage)) = (super::markdown::render(&text, FONT), unsafe { s.text.textStorage() }) {
                storage.setAttributedString(&rendered);
                return;
            }
        }
        s.text.setString(&NSString::from_str(&text));
    });
    layout();
}

pub fn close() {
    if let Some(state) = STATE.with(|s| s.borrow_mut().take()) {
        if let Some(task) = &state.busy {
            task.cancel();
        }
        KeyPanel::dismiss(state.window);
    }
}

fn open(mtm: MainThreadMarker, area: Rect, links: Option<ReadPanel>, busy: Option<Task>, note: &str, text: &str) -> Result<(), String> {
    close();
    let screen = screen_of(area, &crate::preset_actions::monitors(mtm)?).ok_or("No screens available")?;
    let window = KeyPanel::new(mtm, rect(0.0, 0.0, 1.0, 1.0), true, on_input);
    window.setLevel(NSStatusWindowLevel);
    window.setHasShadow(true);
    window.setMovableByWindowBackground(true);
    let board = board(mtm);
    window.setContentView(Some(&board));

    let label = NSTextField::wrappingLabelWithString(&NSString::from_str(note), mtm);
    label.setFont(Some(&NSFont::systemFontOfSize(11.0)));
    label.setTextColor(Some(&NSColor::secondaryLabelColor()));
    label.setSelectable(false);

    let view = NSTextView::initWithFrame(NSTextView::alloc(mtm), rect(0.0, 0.0, MIN_INNER, 10.0));
    view.setRichText(links.is_none());
    view.setEditable(links.is_some());
    view.setFont(Some(&NSFont::systemFontOfSize(FONT)));
    view.setTextColor(Some(&NSColor::labelColor()));
    view.setDrawsBackground(false);
    view.setAllowsUndo(true);
    view.setTextContainerInset(CGSize::new(0.0, 2.0));
    // 安全：文字框自己的排版对象，只在主线程使用。
    if let Some(container) = unsafe { view.textContainer() } {
        // 和说明、按钮左边对齐
        container.setLineFragmentPadding(0.0);
    }
    // 认出来是什么就显示什么，不改写
    view.setAutomaticQuoteSubstitutionEnabled(false);
    view.setAutomaticDashSubstitutionEnabled(false);
    view.setAutomaticTextReplacementEnabled(false);
    view.setAutomaticSpellingCorrectionEnabled(false);
    view.setHorizontallyResizable(false);
    view.setVerticallyResizable(true);
    view.setMaxSize(CGSize::new(f64::MAX, f64::MAX));
    view.setString(&NSString::from_str(text));
    let scroll = NSScrollView::new(mtm);
    scroll.setDrawsBackground(false);
    scroll.setHasVerticalScroller(true);
    scroll.setHasHorizontalScroller(false);
    scroll.setAutohidesScrollers(true);
    // 用鼠标时系统默认的滚动条要占地方，出现时会把文字挤窄
    scroll.setScrollerStyle(NSScrollerStyle::Overlay);
    scroll.setDocumentView(Some(&view));

    let copy = window.button(t(keys::READ_COPY), COPY);
    copy.setKeyEquivalent(ns_string!("\r"));
    let state = State {
        translate: window.button(t(keys::READ_TRANSLATE), TRANSLATE),
        search: window.button(t(keys::READ_SEARCH), SEARCH),
        cancel: window.button(t(keys::COMMON_CANCEL), CANCEL),
        close: window.close_button(t(keys::SNIP_CLOSE), CLOSE),
        copy,
        board,
        note: label,
        scroll,
        text: view,
        links,
        raw: None,
        translator: None,
        original: None,
        busy,
        // 高度排版后才知道，先按最高的留
        place: Place { area, screen, below: true, dragged: None },
        placed: None,
        window: window.clone(),
    };
    for view in [&*state.copy as &objc2_app_kit::NSView, &state.translate, &state.search, &state.cancel, &state.close, &state.note, &state.scroll] {
        state.board.addSubview(view);
    }
    let line = NSFont::systemFontOfSize(FONT);
    let line = line.ascender() - line.descender() + line.leading();
    // 说明最多按三行算
    let tallest = 2.0 * PAD + 3.0 * 14.0 + 2.0 * GAP + (MAX_LINES * line.ceil()) + 4.0 + state.copy.frame().size.height;
    let mut place = Place::new(area, screen, tallest as i32);
    // 按最大时的位置避开系统的提示窗，之后变高也不会再压上去
    let row: f64 = [&state.copy, &state.translate, &state.search].iter().map(|b| b.frame().size.width).sum::<f64>() + 2.0 * GAP;
    let full = place.rect(((inner_width(area, row) + 2.0 * PAD).ceil() as i32, tallest as i32));
    let clear = clear_of(full, screen, &super::access::prompt_areas());
    if clear != full {
        place.dragged = Some((clear.x, clear.y));
    }
    STATE.with(|s| *s.borrow_mut() = Some(State { place, ..state }));
    layout();
    window.makeKeyAndOrderFront(None);
    // 文字框里先不闪光标：回车就是复制
    window.makeFirstResponder(None);
    Ok(())
}

/// 按内容排一遍：说明、文字、按钮从上到下。
fn layout() {
    let Some((window, size, placed)) = with(|s| {
        let has_text = s.text.string().length() > 0;
        let read = has_text && s.links.is_some() && s.busy.is_none();
        let shown = [(&s.copy, has_text && s.busy.is_none()), (&s.translate, read), (&s.search, read), (&s.cancel, s.busy.is_some())];
        for (button, show) in shown {
            button.setHidden(!show);
        }
        s.scroll.setHidden(!has_text);
        // 宽度按三个按钮都在时算，出结果时不会变宽
        let row: f64 = [&s.copy, &s.translate, &s.search].iter().map(|b| b.frame().size.width).sum::<f64>() + 2.0 * GAP;
        let inner = inner_width(s.place.area, row);
        let close = s.close.frame().size;
        let note_width = inner - close.width - GAP + LABEL_INSET;
        s.note.setPreferredMaxLayoutWidth(note_width);
        let note_height = s.note.sizeThatFits(CGSize::new(note_width, f64::MAX)).height.max(close.height).ceil();
        let text_height = if has_text { text_height(&s.text, inner) } else { 0.0 };
        let button_height = s.copy.frame().size.height;
        let has_buttons = has_text || s.busy.is_some();
        let mut height = 2.0 * PAD + note_height;
        if has_text {
            height += GAP + text_height;
        }
        if has_buttons {
            height += GAP + button_height;
        }
        let width = inner + 2.0 * PAD;
        // AppKit 从下往上排
        let mut y = PAD;
        if has_buttons {
            let mut x = PAD;
            for (button, _) in shown.iter().filter(|(_, show)| *show) {
                let size = button.frame().size;
                button.setFrame(rect(x, y, size.width, button_height));
                x += size.width + GAP;
            }
            y += button_height + GAP;
        }
        if has_text {
            s.scroll.setFrame(rect(PAD, y, inner, text_height));
            s.text.setFrameSize(CGSize::new(inner, s.text.frame().size.height));
        }
        s.note.setFrame(rect(PAD - LABEL_INSET, height - PAD - note_height, note_width, note_height));
        s.close.setFrame(rect(width - PAD - close.width, height - PAD - close.height, close.width, close.height));
        (s.window.clone(), (width.ceil() as i32, height.ceil() as i32), s.placed)
    }) else {
        return;
    };
    let mtm = window.mtm();
    let primary = primary_height(mtm);
    let now = window.frame();
    let now = Rect::new(now.origin.x as i32, (primary - now.origin.y - now.size.height) as i32, now.size.width as i32, now.size.height as i32);
    let dragged = placed.is_some_and(|p| p != (now.x, now.y));
    // 可能拖到了另一块屏上
    let screen = crate::preset_actions::monitors(mtm).ok().and_then(|m| screen_of(now, &m)).filter(|_| dragged);
    let Some(target) = with(|s| {
        if let Some(screen) = screen {
            s.place = Place { screen, dragged: Some((now.x, now.y)), ..s.place };
        }
        let target = s.place.rect(size);
        s.placed = Some((target.x, target.y));
        target
    }) else {
        return;
    };
    window.setFrame_display(rect(target.x as f64, primary - target.bottom() as f64, target.w as f64, target.h as f64), true);
    window.invalidateShadow();
}

/// 文字排成 `width` 宽时的高度，最多 [`MAX_LINES`] 行。
fn text_height(view: &NSTextView, width: f64) -> f64 {
    // 安全：文字框自己的排版对象，只在主线程使用。
    let (Some(manager), Some(container)) = (unsafe { view.layoutManager() }, unsafe { view.textContainer() }) else { return 0.0 };
    view.setFrameSize(CGSize::new(width, view.frame().size.height));
    container.setSize(CGSize::new(width, f64::MAX));
    manager.ensureLayoutForTextContainer(&container);
    let line = manager.defaultLineHeightForFont(&NSFont::systemFontOfSize(FONT));
    (manager.usedRectForTextContainer(&container).size.height.min(MAX_LINES * line) + 4.0).ceil()
}

fn on_input(input: Input) -> bool {
    match input {
        Input::Command(tag) => on_command(tag),
        // 还没出结果就失焦，可能是系统提示或切换桌面抢走的，要说一声；只管这个面板自己的那次识别
        Input::LostKey => {
            if let Some(task) = with(|s| s.busy.take()).flatten() {
                super::abandon(&task);
            }
            close();
        }
        Input::Event(event) if event.r#type() == NSEventType::KeyDown => {
            let command = event.modifierFlags() & NSEventModifierFlags::DeviceIndependentFlagsMask & !NSEventModifierFlags::CapsLock;
            let key = event.charactersIgnoringModifiers().map(|k| k.to_string().to_lowercase()).unwrap_or_default();
            let Some((window, text)) = with(|s| (s.window.clone(), s.text.clone())) else { return false };
            let editing = window.firstResponder().is_some_and(|r| std::ptr::eq(Retained::as_ptr(&r).cast::<()>(), Retained::as_ptr(&text).cast()));
            // 输入法选字时 Esc 是取消选字
            if event.keyCode() == 53 && !text.hasMarkedText() {
                close();
                return true;
            }
            let shift = command.contains(NSEventModifierFlags::Shift);
            if !command.contains(NSEventModifierFlags::Command) || command.intersects(NSEventModifierFlags::Option | NSEventModifierFlags::Control) {
                return false;
            }
            // 本应用没有“编辑”菜单，这些快捷键要自己接上
            let action = match key.as_str() {
                "c" if !editing || text.selectedRange().length == 0 => {
                    on_command(COPY);
                    return true;
                }
                "c" | "x" if editing => {
                    let cut = key == "x" && text.isEditable();
                    copy_selection(text, cut);
                    return true;
                }
                "a" => {
                    window.makeFirstResponder(Some(&text));
                    sel!(selectAll:)
                }
                "v" => sel!(pasteAsPlainText:),
                "z" if shift => sel!(redo:),
                "z" => sel!(undo:),
                _ => return false,
            };
            if editing || key == "a" {
                match (key.as_str(), text.undoManager()) {
                    ("z", Some(undo)) if shift => undo.redo(),
                    ("z", Some(undo)) => undo.undo(),
                    // 安全：都是文字框支持的标准编辑命令，参数为空。
                    _ => unsafe {
                        text.tryToPerform_with(action, None);
                    },
                }
            }
            return true;
        }
        Input::Event(_) => return false,
    }
    true
}

/// 复制或剪切选中的文字。和按钮一样排队写剪贴板；剪切等写好了再删，免得两头都没有。
pub(super) fn copy_selection(view: Retained<NSTextView>, cut: bool) {
    let range = view.selectedRange();
    if range.length == 0 {
        return;
    }
    let picked = view.string().substringWithRange(range);
    crate::actions::with_clipboard(move || match crate::actions::set_clipboard(&picked.to_string()) {
        Ok(()) if cut => {
            let now = view.string();
            // 排队时又改过的不删
            if range.location + range.length <= now.length() && now.substringWithRange(range) == picked {
                // 安全：参数是字符串和有效范围；和键盘输入走同一个入口，可以撤销。
                unsafe { view.insertText_replacementRange(ns_string!(""), range) };
            }
        }
        Ok(()) => {}
        Err(error) => super::toast(mousetroke_core::i18n::tf(keys::OCR_FAILED, &[("error", &error)]), 3200),
    });
}

fn on_command(tag: isize) {
    let Some((text, links)) = with(|s| (s.raw.clone().unwrap_or_else(|| s.text.string().to_string().trim().to_string()), s.links.clone())) else { return };
    match tag {
        COPY | TRANSLATE | SEARCH if text.is_empty() => set_note(t(keys::OCR_EMPTY)),
        // 用户点了复制就一定要写进去，不随这次识别作废
        COPY => {
            close();
            super::copy(text, Task::default());
        }
        TRANSLATE => {
            if let Some(links) = links {
                translate(text, links);
            }
        }
        SEARCH => {
            if let Some(links) = links {
                browse(&links.search_url, &text.split_whitespace().collect::<Vec<_>>().join(" "), true);
            }
        }
        CANCEL => {
            if let Some(task) = with(|s| s.busy.take()).flatten() {
                task.cancel();
                with(|s| s.text.setEditable(s.links.is_some()));
                set_note(t(keys::LLM_ERROR_CANCELLED));
            }
        }
        _ => close(),
    }
}

/// 大模型识别且模型能翻译时，译文留在面板里；失败或取消也保留原文。
fn translate(text: String, links: ReadPanel) {
    if let Some(original) = with(|s| s.original.take()).flatten() {
        with(|s| {
            s.translate.setTitle(&NSString::from_str(t(keys::READ_TRANSLATE)));
            s.translate.sizeToFit();
        });
        return finish(t(keys::READ_SOURCE_LLM), &original);
    }
    let Some(settings) = with(|s| s.translator.clone()).flatten() else {
        return browse(&links.translate_url, &text, false);
    };
    let task = Task::default();
    with(|s| {
        s.busy = Some(task.clone());
        s.text.setEditable(false);
    });
    set_note(t(keys::READ_TRANSLATING));
    std::thread::spawn(move || {
        let result = crate::llm::translate(&settings, &text, links.language, &task);
        if let Err(error) = super::step(&task, move || {
            with(|s| {
                s.busy = None;
                s.text.setEditable(true);
            });
            match result {
                Ok(translated) if !translated.is_empty() => {
                    with(|s| {
                        s.original = Some(text);
                        s.translate.setTitle(&NSString::from_str(t(keys::READ_ORIGINAL)));
                        s.translate.sizeToFit();
                    });
                    finish(t(keys::READ_SOURCE_TRANSLATION), &translated);
                }
                Ok(_) => set_note(t(keys::ASK_EMPTY)),
                Err(error) => set_note(&error.message()),
            }
            Ok(())
        }) {
            super::failed(&task, &error);
        }
    });
}

/// 把文字代入网址，用默认浏览器打开。
fn browse(template: &str, text: &str, search: bool) {
    let vars = mousetroke_core::vars::Vars::from([("MS_SELECTED_TEXT".to_string(), text.to_string())]);
    let url = mousetroke_core::vars::expand_url(template, search, &vars);
    if NSURL::URLWithString(&NSString::from_str(&url)).is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url)) {
        close();
    } else {
        set_note(t(keys::READ_OPEN_FAILED));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect::new(0, 25, 1440, 800);

    #[test]
    fn stays_on_one_side_while_growing_and_never_leaves_the_screen() {
        let sizes = [(324, 60), (324, 130), (504, 290)];
        // 下面够高：顶边不动
        let place = Place::new(Rect::new(100, 100, 300, 50), SCREEN, 290);
        assert_eq!(sizes.map(|s| place.rect(s).y), [158; 3]);
        // 靠近底边：放上面，底边不动，也不压住圈
        let place = Place::new(Rect::new(100, 700, 300, 50), SCREEN, 290);
        assert_eq!(sizes.map(|s| place.rect(s).bottom()), [692; 3]);
        // 圈几乎占满屏幕、贴着右边或在别的屏幕上：都不出屏幕
        for area in [Rect::new(0, 30, 1440, 790), Rect::new(1400, 100, 30, 30), Rect::new(-500, -500, 20, 20)] {
            for size in sizes {
                let r = Place::new(area, SCREEN, 290).rect(size);
                assert_eq!(r.intersect(&SCREEN), Some(r), "{area:?} {size:?}");
            }
        }
    }

    #[test]
    fn a_dragged_panel_stays_where_it_was_put_and_on_screen() {
        let place = Place { dragged: Some((900, 720)), ..Place::new(Rect::new(100, 100, 300, 50), SCREEN, 290) };
        assert_eq!(place.rect((324, 60)), Rect::new(900, 720, 324, 60));
        assert_eq!(place.rect((324, 250)), Rect::new(900, 575, 324, 250), "变高后按钮也不能掉到屏幕外");
    }

    #[test]
    fn as_wide_as_the_circle_within_limits() {
        assert_eq!(inner_width(Rect::new(0, 0, 50, 50), 200.0), 300.0);
        assert_eq!(inner_width(Rect::new(0, 0, 424, 50), 200.0), 400.0);
        assert_eq!(inner_width(Rect::new(0, 0, 2000, 50), 200.0), 480.0);
        assert_eq!(inner_width(Rect::new(0, 0, 50, 50), 350.0), 350.0, "按钮放得下");
    }
}
