//! 宿主快照由主线程计时器刷新，tap 回调内不跨进程查询前台应用。
use std::cell::RefCell;
use std::collections::VecDeque;

use mousetroke_core::{
    schema::{Action, MouseButton},
    vars::Vars,
};
use mousetroke_engine::{Canvas, Host, Target};
use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGEvent, CGEventField, CGEventTapLocation, CGEventType, CGMouseButton};
use objc2_foundation::NSLocale;

use crate::overlay::{geometry::Rect, rect, Overlay};

#[derive(Clone, Copy)]
struct Replay {
    button: MouseButton,
    click: bool,
    /// 只补发抬起（“按住左键 + 键”没有可执行的动作时，#163）。
    release_only: bool,
}
thread_local! {
    static REPLAYS: RefCell<VecDeque<Replay>> = RefCell::new(VecDeque::with_capacity(64));
    static SCREEN: RefCell<Screen> = const { RefCell::new(Screen {
        center: (960, 540), displays: Vec::new(),
    }) };
}
#[derive(PartialEq)]
struct Screen {
    center: (i32, i32),
    displays: Vec<Display>,
}
#[derive(PartialEq)]
struct Display {
    frame: Rect,
    visible: Rect,
    scale: f64,
}

pub fn system_langs() -> Vec<String> {
    objc2::rc::autoreleasepool(|_| {
        NSLocale::preferredLanguages()
            .iter()
            .map(|lang| lang.to_string())
            .collect()
    })
}

pub fn refresh_target() {
    SCREEN.with(|slot| {
        crate::targeting::refresh(
            &slot
                .borrow()
                .displays
                .iter()
                .map(|d| d.frame)
                .collect::<Vec<_>>(),
        )
    });
}

pub fn refresh_screen(mtm: MainThreadMarker) -> bool {
    let screens = NSScreen::screens(mtm);
    let Some(primary) = screens.iter().next() else {
        return false;
    };
    // AppKit 原点在主屏左下，Quartz 原点在主屏左上；两者均使用逻辑坐标点。
    let primary_height = primary.frame().size.height;
    let main = NSScreen::mainScreen(mtm).unwrap_or(primary);
    let frame = main.frame();
    let new = Screen {
        displays: screens
            .iter()
            .map(|screen| Display {
                frame: rect(screen.frame()).quartz(primary_height),
                visible: rect(screen.visibleFrame()).quartz(primary_height),
                scale: screen.backingScaleFactor(),
            })
            .collect(),
        center: (
            (frame.origin.x + frame.size.width / 2.0) as i32,
            (primary_height - frame.origin.y - frame.size.height / 2.0) as i32,
        ),
    };
    SCREEN.with(|slot| {
        let changed = *slot.borrow() != new;
        *slot.borrow_mut() = new;
        changed
    })
}

pub fn screen_center() -> (i32, i32) {
    SCREEN.with(|slot| slot.borrow().center)
}
pub fn virtual_top_left() -> Option<(i32, i32)> {
    SCREEN.with(|slot| slot.borrow().displays.iter().map(|d| d.frame).reduce(Rect::union).map(|r| (r.x as i32, r.y as i32)))
}
/// 屏幕完整 frame，不扣除菜单栏或 Dock；边角和 Lua 使用同一套 Quartz 全局点。
pub fn screen_rect(x: i32, y: i32) -> Option<(i32, i32, i32, i32)> {
    SCREEN.with(|slot| {
        let screen = slot.borrow();
        screen.displays.iter().find(|d| d.frame.contains(x as f64, y as f64))
            .or_else(|| screen.displays.first()).map(|d| {
                let r = d.frame;
                (r.x as i32, r.y as i32, (r.x + r.w) as i32, (r.y + r.h) as i32)
            })
    })
}
/// 全部屏幕的完整 frame (x, y, w, h)，Quartz 全局点；边角判定使用。
pub fn screen_rects() -> Vec<(i32, i32, i32, i32)> {
    SCREEN.with(|slot| {
        slot.borrow().displays.iter().map(|d| {
            let (l, t) = (d.frame.x as i32, d.frame.y as i32);
            (l, t, (d.frame.x + d.frame.w) as i32 - l, (d.frame.y + d.frame.h) as i32 - t)
        }).collect()
    })
}
/// Lua 的缩放状态以屏幕工作区为准；缓存只能从主线程读取。
pub(crate) fn work_areas() -> Vec<Rect> {
    SCREEN.with(|slot| slot.borrow().displays.iter().map(|d| d.visible).collect())
}
pub fn cursor_pos() -> Option<CGPoint> {
    CGEvent::new(None).map(|event| CGEvent::location(Some(&event)))
}

pub struct SystemHost;
impl Host for SystemHost {
    fn play_effect(&self, effect: mousetroke_core::presets::native::FunEffect, x: i32, y: i32) {
        crate::fx::play(effect, Some((x, y)));
    }
    fn screens(&self) -> Vec<mousetroke_core::edge::ScreenRect> {
        screen_rects()
    }
    fn target_at(&self, x: i32, y: i32) -> Target {
        crate::targeting::at(x, y)
    }
    fn ignore_target(&self, target: &Target) -> bool {
        crate::targeting::ignored(target) && !crate::targeting::is_settings(target)
    }
    fn retarget_desktop_on_edge_press(&self) -> bool {
        true
    }
    fn is_settings_target(&self, target: &Target) -> bool {
        crate::targeting::is_settings(target)
    }
    fn window_title(&self, wid: usize) -> String {
        crate::targeting::title(wid)
    }
    fn fullscreen_target(&self) -> Option<Target> {
        crate::targeting::fullscreen_target()
    }
    fn replay(&self, button: MouseButton, click: bool) {
        REPLAYS.with(|slot| {
            if let Ok(mut queue) = slot.try_borrow_mut() {
                if queue.len() < 64 {
                    queue.push_back(Replay { button, click, release_only: false });
                } else {
                    crate::log!("补发队列已满，丢弃本次补发");
                }
            }
        });
    }
    fn execute(&self, action: Action, target: Option<Target>, vars: Vars, pos: (i32, i32)) {
        crate::labs::gesture(&action);
        crate::actions::enqueue(action, target, vars, pos);
    }
    fn release_then_execute(&self, action: Option<Action>, target: Option<Target>, vars: Vars, pos: (i32, i32), button: MouseButton) {
        if let Some(a) = &action { crate::labs::gesture(a); }
        match action {
            // 动作队列轮到它时先补发抬起（要读选中文字的读完再补发），见 actions::enqueue_after_release
            Some(action) => crate::actions::enqueue_after_release(action, target, vars, pos, button),
            None => queue_release(button),
        }
    }
    fn label_anchor(&self, x: i32, y: i32) -> (i32, i32) {
        SCREEN.with(|slot| {
            let screen = slot.borrow();
            screen
                .displays
                .iter()
                .find(|s| s.frame.contains(x as f64, y as f64))
                .or_else(|| screen.displays.first())
                .map(|s| s.visible.anchor())
                .unwrap_or(screen.center)
        })
    }
    fn panel_area(&self, x: i32, y: i32) -> mousetroke_core::panel::Area {
        SCREEN.with(|slot| {
            let screen = slot.borrow();
            let display = screen.displays.iter().find(|d| d.frame.contains(x as f64, y as f64)).or_else(|| screen.displays.first());
            match display {
                Some(d) => mousetroke_core::panel::Area {
                    work: (d.visible.x as i32, d.visible.y as i32, d.visible.w as i32, d.visible.h as i32),
                    unit: 1.,
                    scale: d.scale as f32,
                },
                // 还没读到屏幕：按主屏中心推算
                None => mousetroke_core::panel::Area { work: (0, 0, screen.center.0 * 2, screen.center.1 * 2), unit: 1., scale: 1. },
            }
        })
    }
    fn show_panel(&self, panel: &mousetroke_core::panel::Panel) {
        crate::panel::show(panel);
    }
    fn hide_panel(&self) {
        crate::panel::hide();
    }
    fn new_canvas(&self, color: &str, width: f64) -> Option<Box<dyn Canvas>> {
        let overlay = Overlay::new(MainThreadMarker::new()?, color, width)?;
        Some(Box::new(crate::canvas::DeferredCanvas::new(Box::new(overlay))))
    }
    fn shape_sample(&self, encoded: Vec<i32>) {
        mousetroke_engine::log::shape_sample(encoded);
    }
    fn local_now(&self) -> Option<mousetroke_core::action_datetime::LocalDateTime> {
        crate::preset_actions::local_now().ok()
    }
    fn cursor_pos(&self) -> (i32, i32) {
        cursor_pos()
            .map(|p| (p.x as i32, p.y as i32))
            .unwrap_or((0, 0))
    }
    fn held_modifiers(&self) -> Vec<u16> {
        use objc2_core_graphics::{CGEventFlags as Flags, CGEventSource, CGEventSourceStateID};
        let flags = CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState);
        [(Flags::MaskControl, 0x11u16), (Flags::MaskShift, 0x10), (Flags::MaskAlternate, 0x12), (Flags::MaskCommand, 0x5B)]
            .into_iter()
            .filter(|(mask, _)| flags.contains(*mask))
            .map(|(_, vk)| vk)
            .collect()
    }
    fn system_langs(&self) -> Vec<String> {
        system_langs()
    }
    fn refresh_texts(&self) {
        crate::menu::request_refresh();
    }
}

/// 输入故障时丢弃旧捕获尚未补发的事件。
pub fn clear_replays() {
    REPLAYS.with(|slot| slot.borrow_mut().clear());
}

/// 尽快补发抬起：tap 回调里不能直接发事件，留给下一次 [`drain_replays`]。
pub(crate) fn queue_release(button: MouseButton) {
    REPLAYS.with(|slot| {
        if let Ok(mut queue) = slot.try_borrow_mut() {
            queue.push_back(Replay { button, click: false, release_only: true });
        }
    });
}

/// 补发一次抬起（不在 tap 回调里调用）。
pub(crate) fn post_release(button: MouseButton) {
    let Some(pos) = cursor_pos() else {
        crate::log!("读取补发位置失败");
        return;
    };
    let up = match button {
        MouseButton::Left => CGEventType::LeftMouseUp,
        MouseButton::Right => CGEventType::RightMouseUp,
        _ => CGEventType::OtherMouseUp,
    };
    let number = match button {
        MouseButton::Left => 0,
        MouseButton::Right => 1,
        MouseButton::Middle => 2,
        MouseButton::X1 => 3,
        MouseButton::X2 => 4,
    };
    match mouse_event(up, number, pos, crate::events::INJECT_TAG) {
        Some(event) => CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event)),
        None => crate::log!("创建补发事件失败"),
    }
    crate::log!("补发抬起: {button:?}");
}

/// 在 tap 回调返回后的下一次主 run loop 计时器执行，队列上限固定，不同步重入引擎。
pub fn drain_replays() {
    for _ in 0..64 {
        let replay = REPLAYS.with(|slot| slot.borrow_mut().pop_front());
        let Some(replay) = replay else {
            break;
        };
        if replay.release_only {
            post_release(replay.button);
            continue;
        }
        let Some(pos) = cursor_pos() else {
            crate::log!("读取补发位置失败");
            continue;
        };
        let (down, up, number) = match replay.button {
            MouseButton::Left => (CGEventType::LeftMouseDown, CGEventType::LeftMouseUp, 0),
            MouseButton::Right => (CGEventType::RightMouseDown, CGEventType::RightMouseUp, 1),
            MouseButton::Middle => (CGEventType::OtherMouseDown, CGEventType::OtherMouseUp, 2),
            MouseButton::X1 => (CGEventType::OtherMouseDown, CGEventType::OtherMouseUp, 3),
            MouseButton::X2 => (CGEventType::OtherMouseDown, CGEventType::OtherMouseUp, 4),
        };
        // 先创建两件事件，避免创建 up 失败后留下永久按下状态。
        let first = mouse_event(down, number, pos, crate::events::INJECT_TAG);
        let last = replay
            .click
            .then(|| mouse_event(up, number, pos, crate::events::INJECT_TAG));
        if first.is_none() || last.as_ref().is_some_and(Option::is_none) {
            crate::log!("创建补发事件失败");
            continue;
        }
        CGEvent::post(CGEventTapLocation::HIDEventTap, first.as_deref());
        if let Some(Some(last)) = last {
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&last));
        }
        crate::log!("点击补发: {:?}, click={}", replay.button, replay.click);
    }
}

pub fn mouse_event(
    kind: CGEventType,
    number: u32,
    pos: CGPoint,
    tag: i64,
) -> Option<objc2_core_foundation::CFRetained<CGEvent>> {
    let event = CGEvent::new_mouse_event(None, kind, pos, CGMouseButton(number))?;
    CGEvent::set_integer_value_field(
        Some(&event),
        CGEventField::MouseEventButtonNumber,
        number as i64,
    );
    CGEvent::set_integer_value_field(Some(&event), CGEventField::MouseEventClickState, 1);
    CGEvent::set_integer_value_field(Some(&event), CGEventField::EventSourceUserData, tag);
    Some(event)
}
