//! 识别文字用的窗口：不激活本应用，但能收键盘，关闭后焦点自然回到原来的窗口。
use mousetroke_core::action_geometry::Monitor;
use mousetroke_core::snip::Rect;
use objc2::rc::Retained;
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSBackingStoreType, NSButton, NSColor, NSControl, NSEvent, NSMenuItem, NSPanel, NSScreen, NSView, NSWindowAnimationBehavior, NSWindowCollectionBehavior, NSWindowStyleMask};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSString;
use std::cell::Cell;

pub enum Input<'a> {
    /// 鼠标和键盘事件；返回是否已处理，没处理的照常交给控件。
    Event(&'a NSEvent),
    /// 按钮，值是它的 tag。
    Command(isize),
    LostKey,
}

pub struct Ivars {
    takes_keys: Cell<bool>,
    handler: Box<dyn Fn(Input) -> bool>,
}

define_class!(
    // 安全：子类只改写事件入口并转给父类；对象限定主线程，方法签名与 AppKit 一致。
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    pub struct KeyPanel;

    impl KeyPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            self.ivars().takes_keys.get()
        }
        #[unsafe(method(sendEvent:))]
        fn send_event(&self, event: &NSEvent) {
            if !(self.ivars().handler)(Input::Event(event)) {
                let _: () = unsafe { msg_send![super(self), sendEvent: event] };
            }
        }
        // 带 ⌘ 的按键先走这里
        #[unsafe(method(performKeyEquivalent:))]
        fn key_equivalent(&self, event: &NSEvent) -> bool {
            (self.ivars().handler)(Input::Event(event)) || unsafe { msg_send![super(self), performKeyEquivalent: event] }
        }
        #[unsafe(method(resignKeyWindow))]
        fn resign_key(&self) {
            let _: () = unsafe { msg_send![super(self), resignKeyWindow] };
            // 跨屏交接键盘时，旧窗口失焦不代表用户离开了框选。
            if self.ivars().takes_keys.get() {
                (self.ivars().handler)(Input::LostKey);
            }
        }
        #[unsafe(method(menuItem:))]
        fn menu_item(&self, sender: &NSMenuItem) {
            (self.ivars().handler)(Input::Command(sender.tag()));
        }
        #[unsafe(method(command:))]
        fn command(&self, sender: &NSControl) {
            (self.ivars().handler)(Input::Command(sender.tag()));
        }
    }
);

impl KeyPanel {
    /// 无边框、透明底的窗口，在当前桌面和全屏应用上都能显示。
    pub fn new(mtm: MainThreadMarker, frame: CGRect, takes_keys: bool, handler: impl Fn(Input) -> bool + 'static) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars { takes_keys: Cell::new(takes_keys), handler: Box::new(handler) });
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        // 安全：NSPanel 的指定初始化器，参数为有效的屏幕点矩形。
        let window: Retained<Self> = unsafe { msg_send![super(this), initWithContentRect: frame, styleMask: style, backing: NSBackingStoreType::Buffered, defer: false] };
        // 安全：窗口由 Retained 管理，close 时不能再由 AppKit 额外 release。
        unsafe { window.setReleasedWhenClosed(false) };
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setHidesOnDeactivate(false);
        window.setAnimationBehavior(NSWindowAnimationBehavior::None);
        window.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::IgnoresCycle);
        window
    }

    pub(super) fn transfer_key_to(&self, next: &Self) {
        self.ivars().takes_keys.set(false);
        next.ivars().takes_keys.set(true);
        next.makeKeyWindow();
    }

    pub fn button(&self, title: &str, tag: isize) -> Retained<NSButton> {
        // 安全：`command:` 是本类的方法，参数是发送者；窗口比自己里面的按钮活得久。
        let button = unsafe { NSButton::buttonWithTitle_target_action(&NSString::from_str(title), Some(self), Some(sel!(command:)), self.mtm()) };
        button.setTag(tag);
        button.sizeToFit();
        button
    }

    /// 右上角的关闭按钮。
    pub fn close_button(&self, label: &str, tag: isize) -> Retained<NSButton> {
        let button = self.button("✕", tag);
        button.setBordered(false);
        button.setToolTip(Some(&NSString::from_str(label)));
        // 安全：无障碍名称是普通字符串。
        let _: () = unsafe { msg_send![&button, setAccessibilityLabel: &*NSString::from_str(label)] };
        button.sizeToFit();
        button
    }

    /// 从屏幕上去掉。可能正在处理它自己的事件，留到这一轮结束再释放。
    pub fn dismiss(this: Retained<Self>) {
        this.orderOut(None);
        let _ = Retained::autorelease_ptr(this);
    }
}

/// 文字标签里的字比外框往里缩这么多；往左挪回来，才和正文、按钮对齐。
pub const LABEL_INSET: f64 = 2.0;

pub fn rect(x: f64, y: f64, w: f64, h: f64) -> CGRect {
    CGRect::new(CGPoint::new(x, y), CGSize::new(w, h))
}

/// 圆角底板，颜色随系统的深浅色变化。
pub fn board(mtm: MainThreadMarker) -> Retained<objc2_app_kit::NSBox> {
    use objc2_app_kit::{NSBox, NSBoxType, NSTitlePosition};
    let board = NSBox::new(mtm);
    board.setBoxType(NSBoxType::Custom);
    board.setTitlePosition(NSTitlePosition::NoTitle);
    board.setContentViewMargins(CGSize::new(0.0, 0.0));
    board.setCornerRadius(10.0);
    board.setBorderWidth(1.0);
    board.setBorderColor(&NSColor::separatorColor());
    board.setFillColor(&NSColor::windowBackgroundColor());
    board
}

pub fn add(parent: &NSView, child: &NSView, frame: CGRect) {
    child.setFrame(frame);
    parent.addSubview(child);
}

/// 圈的中心所在的屏幕；圈在屏幕之间的空隙里时用第一块。
pub fn screen_of(area: Rect, monitors: &[Monitor]) -> Option<Rect> {
    let to = |r: mousetroke_core::action_geometry::Rect| Rect::new(r.x as i32, r.y as i32, r.width as i32, r.height as i32);
    let center = (area.x + area.w / 2, area.y + area.h / 2);
    monitors.iter().find(|m| to(m.bounds).contains(center)).or(monitors.first()).map(|m| to(m.work_area))
}

/// 挪开 `window`，不压住 `others`（系统的提示窗），挪得越少越好；四边都放不下时留在原处。
pub fn clear_of(window: Rect, screen: Rect, others: &[Rect]) -> Rect {
    let free = |r: &Rect| others.iter().all(|o| r.intersect(o).is_none());
    if free(&window) {
        return window;
    }
    let gap = 8;
    let spots = others.iter().flat_map(|o| {
        [(o.x - gap - window.w, window.y), (o.right() + gap, window.y), (window.x, o.y - gap - window.h), (window.x, o.bottom() + gap)]
    });
    spots
        .map(|(x, y)| Rect::new(x, y, window.w, window.h).clamp_into(&screen))
        .filter(free)
        .min_by_key(|r| (r.x - window.x).abs() + (r.y - window.y).abs())
        .unwrap_or(window)
}

/// 主屏的高度：用来在左上原点和 AppKit 的左下原点之间换算。
pub fn primary_height(mtm: MainThreadMarker) -> f64 {
    NSScreen::screens(mtm).firstObject().map_or(0.0, |s| s.frame().size.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_window_moves_off_a_system_prompt_and_stays_on_screen() {
        let screen = Rect::new(0, 25, 1920, 1055);
        let prompt = Rect::new(729, 226, 461, 181);
        let panel = Rect::new(700, 300, 504, 290);
        let moved = clear_of(panel, screen, &[prompt]);
        assert_eq!(moved, Rect::new(700, 415, 504, 290), "挪到提示下面最近");
        assert_eq!(clear_of(Rect::new(0, 600, 504, 290), screen, &[prompt]), Rect::new(0, 600, 504, 290), "没压住就不动");
        // 小屏上右上角的说明会压住居中的提示
        let small = Rect::new(0, 25, 1024, 700);
        let guide = clear_of(Rect::new(668, 41, 340, 260), small, &[Rect::new(281, 180, 461, 181)]);
        assert!(guide.intersect(&Rect::new(281, 180, 461, 181)).is_none() && guide.intersect(&small) == Some(guide));
        assert_eq!(clear_of(panel, screen, &[screen]), panel, "没地方放时照样显示");
    }
}
