//! 菜单对象和 action target 一直保留到应用退出；所有调用都来自主线程。
use std::cell::Cell;
use std::panic::{catch_unwind, AssertUnwindSafe};

use block2::RcBlock;
use mousetroke_core::i18n::{keys, t};
use mousetroke_core::menu::Node;
use mousetroke_core::menu_icon::{self, MenuIcon};
use mousetroke_core::schema::{Action, MenuItem};
use mousetroke_labs::menu::Icons;
use objc2::rc::Retained;
use objc2::runtime::{Bool, Sel};
use objc2::{AllocAnyThread, define_class, msg_send, sel, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBezierPath, NSColor, NSEventModifierFlags, NSFont, NSFontAttributeName, NSForegroundColorAttributeName, NSImage, NSLineCapStyle, NSMenu, NSMenuItem,
    NSStatusBar, NSStatusItem, NSStringDrawing, NSWorkspace,
};
use objc2_foundation::{
    ns_string, NSDictionary, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, NSURL,
};

use crate::permissions::Permissions;
use mousetroke_labs::controls;
thread_local! { static DIRTY: Cell<bool> = const { Cell::new(true) }; }
thread_local! { static SELECTED: Cell<Option<usize>> = const { Cell::new(None) }; }
thread_local! { static VISIBLE: Cell<bool> = const { Cell::new(true) }; }
pub fn set_visible(visible: bool) {
    VISIBLE.with(|flag| flag.set(visible));
    request_refresh();
}
pub fn request_refresh() {
    DIRTY.with(|flag| flag.set(true));
}
pub fn take_refresh() -> bool {
    DIRTY.with(|flag| flag.replace(false))
}

fn guard(action: impl FnOnce()) {
    if catch_unwind(AssertUnwindSafe(action)).is_err() {
        crate::log!("菜单回调发生 panic");
    }
}

define_class!(
    // 安全：NSObject 无额外子类约束；对象限定主线程，selector 签名与 AppKit action 一致。
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    struct MenuTarget;
    unsafe impl NSObjectProtocol for MenuTarget {}
    impl MenuTarget {
        #[unsafe(method(selectAction:))]
        fn select_action(&self, sender: &NSMenuItem) {
            guard(|| SELECTED.with(|s| s.set(usize::try_from(sender.tag()).ok())));
        }
        #[unsafe(method(toggleLabs:))]
        fn toggle_labs(&self, _sender: Option<&NSObject>) {
            guard(|| { crate::labs::toggle(); request_refresh(); crate::app::wake(); });
        }
        #[unsafe(method(petAction:))]
        fn pet_action(&self, sender: &NSMenuItem) {
            guard(|| {
                if let Some(choice) = controls::menu().get(sender.tag() as usize) {
                    crate::labs::pet_action(choice.command);
                    request_refresh();
                    crate::app::wake();
                }
            });
        }
        #[unsafe(method(togglePetVisibility:))]
        fn toggle_pet_visibility(&self, _sender: Option<&NSObject>) {
            guard(|| { controls::toggle_hidden(); crate::labs::wake(); request_refresh(); crate::app::wake(); });
        }
        #[unsafe(method(movePet:))]
        fn move_pet(&self, _sender: Option<&NSObject>) {
            guard(crate::labs::request_move);
        }
        #[unsafe(method(togglePause:))]
        fn toggle_pause(&self, _sender: Option<&NSObject>) {
            guard(|| { crate::app::request_toggle_pause(); crate::app::wake(); });
        }
        #[unsafe(method(grantAccessibility:))]
        fn grant_accessibility(&self, _sender: Option<&NSObject>) {
            guard(|| grant_permission(true));
        }
        #[unsafe(method(grantInputMonitoring:))]
        fn grant_input_monitoring(&self, _sender: Option<&NSObject>) {
            guard(|| grant_permission(false));
        }
        #[unsafe(method(openLog:))]
        fn open_log(&self, _sender: Option<&NSObject>) {
            guard(|| {
                let url = NSURL::fileURLWithPath(&NSString::from_str(&crate::log::path().to_string_lossy()));
                if !NSWorkspace::sharedWorkspace().openURL(&url) { crate::log!("打开日志失败"); }
            });
        }
        #[unsafe(method(restart:))]
        fn restart(&self, _sender: Option<&NSObject>) {
            guard(|| {
                crate::log!("从菜单栏重启");
                crate::app::request_restart();
            });
        }
        #[unsafe(method(quit:))]
        fn quit(&self, _sender: Option<&NSObject>) { guard(|| crate::app::request_quit(0)); }
        #[unsafe(method(openSettings:))]
        fn open_settings(&self, _sender: Option<&NSObject>) { guard(|| crate::settings::open(false)); }
        #[unsafe(method(openAbout:))]
        fn open_about(&self, _sender: Option<&NSObject>) { guard(|| crate::settings::open(true)); }
    }
);

/// 菜单项图标的边长（点）；图片按 Retina 的两倍像素画。
const ICON: f64 = 16.0;

/// 弹出菜单项的图标；内置图标交给系统按菜单文字的颜色着色。
fn item_icon(icon: &MenuIcon, icons: &Icons, dark: bool) -> Option<Retained<NSImage>> {
    if *icon == MenuIcon::None {
        return None;
    }
    let art = mousetroke_labs::menu::icon_image(icon, icons, ICON as u32 * 2, dark)?;
    let bitmap = crate::labs::image(&art.px, art.w as usize, art.h as usize)?;
    let size = NSSize::new(ICON, ICON);
    let image = NSImage::initWithCGImage_size(NSImage::alloc(), &bitmap, size);
    let Some(text) = art.texts.into_iter().next() else {
        image.setTemplate(mousetroke_labs::menu::is_line(icon, icons));
        return Some(image);
    };
    // 首字色块：底色上再画字
    let font = NSFont::boldSystemFontOfSize(text.size as f64 / 2.0);
    let white = NSColor::whiteColor();
    // 安全：两个属性名是 AppKit 的常量，值的类型与之对应。
    let attributes = unsafe { NSDictionary::from_slices::<NSString>(&[NSFontAttributeName, NSForegroundColorAttributeName], &[font.as_ref(), white.as_ref()]) };
    let letter = NSString::from_str(&text.text);
    let drawing = RcBlock::new(move |rect: NSRect| -> Bool {
        image.drawInRect(rect);
        // 安全：属性字典如上。
        unsafe {
            let extent = letter.sizeWithAttributes(Some(&attributes));
            letter.drawAtPoint_withAttributes(NSPoint::new((ICON - extent.width) / 2.0, (ICON - extent.height) / 2.0), Some(&attributes));
        }
        Bool::YES
    });
    Some(NSImage::imageWithSize_flipped_drawingHandler(size, false, &drawing))
}

/// 建好的弹出菜单；`target` 是弱引用，要留到菜单关闭。
struct Popup {
    menu: Retained<NSMenu>,
    actions: Vec<Action>,
    _target: Retained<MenuTarget>,
}

impl Popup {
    fn new(items: &[MenuItem], dark: bool, mtm: MainThreadMarker) -> Self {
        // 安全：NSObject 初始化，在主线程持有 MenuTarget 到菜单关闭。
        let target: Retained<MenuTarget> = unsafe { msg_send![MenuTarget::alloc(mtm), init] };
        let size = ICON as u32 * 2;
        let icons = mousetroke_labs::menu::load_icons(Node::new(items.to_vec()).icons(), size, &menu_icon::site_dir(&crate::log::path()), |id| crate::panel::app_icon(id, size));
        let mut actions = Vec::new();
        let menu = Self::build(items, &target, &icons, dark, &mut actions, 0, mtm);
        Self { menu, actions, _target: target }
    }

    fn build(items: &[MenuItem], target: &MenuTarget, icons: &Icons, dark: bool, actions: &mut Vec<Action>, depth: usize, mtm: MainThreadMarker) -> Retained<NSMenu> {
        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        if depth > 16 {
            return menu;
        }
        for (i, item) in items.iter().take(256).enumerate() {
            if actions.len() >= 256 {
                break;
            }
            if item.divider && i > 0 {
                menu.addItem(&NSMenuItem::separatorItem(mtm));
            }
            // 安全：action selector 在 MenuTarget 定义；target 保留至整个模态菜单返回。
            let entry = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm),
                    &NSString::from_str(&item.label),
                    Some(sel!(selectAction:)),
                    ns_string!(""),
                )
            };
            if let Some(image) = item_icon(&menu_icon::resolve(item), icons, dark) {
                entry.setImage(Some(&image));
                // macOS 27 起系统默认隐藏菜单项图标，要设为始终显示（NSMenuItemImageVisibilityVisible = 1）
                if entry.respondsToSelector(sel!(setPreferredImageVisibility:)) {
                    // 安全：上面已确认有这个方法，参数是 NSInteger 枚举。
                    let _: () = unsafe { msg_send![&entry, setPreferredImageVisibility: 1isize] };
                }
            }
            if !menu_icon::usable(&item.action) {
                entry.setEnabled(false);
            } else if let Action::Menu { items, .. } = &item.action {
                entry.setSubmenu(Some(&Self::build(items, target, icons, dark, actions, depth + 1, mtm)));
            } else {
                entry.setTag(actions.len() as isize);
                unsafe { entry.setTarget(Some(target)) };
                actions.push(item.action.clone());
            }
            menu.addItem(&entry);
        }
        menu
    }
}

/// 必须在 tap 返回后的主线程调用；模态跟踪仍泵送 common-mode tap 和计时器。
pub fn popup(items: &[MenuItem], pos: (i32, i32), mtm: MainThreadMarker) -> Option<Action> {
    let popup = Popup::new(items, crate::panel::dark(mtm), mtm);
    SELECTED.with(|s| s.set(None));
    let height = objc2_app_kit::NSScreen::screens(mtm)
        .iter()
        .next()?
        .frame()
        .size
        .height;
    let (x, y) = crate::helpers::menu_point(pos.0 as f64, pos.1 as f64, height);
    if !popup.menu.popUpMenuPositioningItem_atLocation_inView(None, NSPoint::new(x, y), None) {
        return None;
    }
    SELECTED
        .with(|s| s.take())
        .and_then(|i| popup.actions.get(i).cloned())
}

fn grant_permission(accessibility: bool) {
    if let Err(error) = crate::permissions::request(accessibility) {
        crate::log!("打开系统权限设置失败: {error}");
    }
}

/// NSMenuItem targets are weak. Keep the target alive as long as the pet view.
pub(crate) struct PetMenu {
    pub menu: Retained<NSMenu>,
    _target: Retained<MenuTarget>,
}
impl PetMenu {
    pub fn new(mtm: MainThreadMarker, cfg: &mousetroke_core::schema::PetSettings) -> Self {
        let target: Retained<MenuTarget> = unsafe { msg_send![MenuTarget::alloc(mtm), init] };
        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        let mut group = None;
        let mut level = menu.clone();
        for (i, choice) in controls::menu().iter().enumerate() {
            if choice.group != group {
                if let Some(title) = choice.group {
                    let text = NSString::from_str(title);
                    let parent = unsafe {
                        NSMenuItem::initWithTitle_action_keyEquivalent(
                            NSMenuItem::alloc(mtm), &text, None, ns_string!(""),
                        )
                    };
                    level = NSMenu::new(mtm);
                    level.setAutoenablesItems(false);
                    parent.setSubmenu(Some(&level));
                    menu.addItem(&parent);
                } else {
                    level = menu.clone();
                    level.addItem(&NSMenuItem::separatorItem(mtm));
                }
                group = choice.group;
            }
            if choice.command == controls::Command::Hide {
                level.addItem(&NSMenuItem::separatorItem(mtm));
            }
            // Safety: petAction: is defined on MenuTarget, retained above.
            let entry = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm), &NSString::from_str(choice.label), Some(sel!(petAction:)), ns_string!(""),
                )
            };
            entry.setTag(i as isize);
            entry.setState(if choice.command.checked(cfg) { 1 } else { 0 });
            unsafe { entry.setTarget(Some(&target)) };
            level.addItem(&entry);
        }
        Self { menu, _target: target }
    }
}

pub struct Menu {
    item: Retained<NSStatusItem>,
    _menu: Retained<NSMenu>,
    _target: Retained<MenuTarget>,
    status: Retained<NSMenuItem>,
    pause: Retained<NSMenuItem>,
    labs: Retained<NSMenuItem>,
    move_pet: Retained<NSMenuItem>,
    pet_visibility: Retained<NSMenuItem>,
    accessibility: Retained<NSMenuItem>,
    input_monitoring: Retained<NSMenuItem>,
    open_log: Retained<NSMenuItem>,
    settings: Retained<NSMenuItem>,
    about: Retained<NSMenuItem>,
    update: Retained<NSMenuItem>,
    restart: Retained<NSMenuItem>,
    quit: Retained<NSMenuItem>,
}

impl Menu {
    pub fn new(mtm: MainThreadMarker) -> Self {
        // 安全：MenuTarget 的唯一初始化路径；NSObject init 的返回类型与所有权正确。
        let target: Retained<MenuTarget> = unsafe { msg_send![MenuTarget::alloc(mtm), init] };
        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        let entry = |action: Option<Sel>| {
            // 安全：selector 均由上面类定义，target 被 Menu 保留，菜单在主线程使用。
            let item = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm),
                    ns_string!(""),
                    action,
                    ns_string!(""),
                )
            };
            unsafe { item.setTarget(Some(&target)) };
            menu.addItem(&item);
            item
        };
        let status = entry(None);
        status.setEnabled(false);
        let pause = entry(Some(sel!(togglePause:)));
        pause.setKeyEquivalent(ns_string!("p"));
        pause.setKeyEquivalentModifierMask(
            NSEventModifierFlags::Control
                | NSEventModifierFlags::Option
                | NSEventModifierFlags::Command,
        );
        let labs = entry(Some(sel!(toggleLabs:)));
        let move_pet = entry(Some(sel!(movePet:)));
        let pet_visibility = entry(Some(sel!(togglePetVisibility:)));
        let accessibility = entry(Some(sel!(grantAccessibility:)));
        let input_monitoring = entry(Some(sel!(grantInputMonitoring:)));
        input_monitoring.setHidden(true);
        let open_log = entry(Some(sel!(openLog:)));
        let settings = entry(Some(sel!(openSettings:)));
        settings.setKeyEquivalent(ns_string!(","));
        settings.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        let about = entry(Some(sel!(openAbout:)));
        let update = entry(Some(sel!(openAbout:)));
        update.setHidden(true);
        let restart = entry(Some(sel!(restart:)));
        let quit = entry(Some(sel!(quit:)));
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(24.0);
        let drawing = RcBlock::new(|rect: NSRect| -> Bool {
            if MainThreadMarker::new().is_none() {
                return Bool::NO;
            }
            // 系统调用绘图 block 时也在主线程；用 flipped 坐标保留原始 logo 折线方向。
            let result = catch_unwind(AssertUnwindSafe(|| {
                NSColor::blackColor().set();
                let path = NSBezierPath::bezierPath();
                let scale = rect.size.width / 32.0;
                path.setLineWidth(3.0 * scale);
                path.setLineCapStyle(NSLineCapStyle::Round);
                path.moveToPoint(NSPoint::new(7.0 * scale, 11.0 * scale));
                for (x, y) in [(13.5, 21.0), (19.0, 13.0), (25.0, 21.0)] {
                    path.lineToPoint(NSPoint::new(x * scale, y * scale));
                }
                path.stroke();
            }));
            Bool::new(result.is_ok())
        });
        let image =
            NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(22.0, 22.0), true, &drawing);
        image.setTemplate(true);
        if let Some(button) = item.button(mtm) {
            button.setImage(Some(&image));
        } else {
            crate::log!("创建菜单栏按钮失败");
        }
        item.setMenu(Some(&menu));
        Self {
            item,
            _menu: menu,
            _target: target,
            status,
            pause,
            labs,
            move_pet,
            pet_visibility,
            accessibility,
            input_monitoring,
            open_log,
            settings,
            about,
            update,
            restart,
            quit,
        }
    }

    pub fn set_update(&self, version: Option<&str>) {
        self.update.setHidden(version.is_none());
        if let Some(version) = version {
            self.update.setTitle(&NSString::from_str(&mousetroke_core::i18n::tf(keys::MAC_UPDATE_AVAILABLE, &[("version", version)])));
        }
    }

    pub fn refresh(
        &self,
        mtm: MainThreadMarker,
        permissions: Permissions,
        active: bool,
        paused: bool,
        input_monitoring_required: bool,
    ) {
        self.item.setVisible(VISIBLE.with(Cell::get));
        let key = if !active {
            keys::MAC_STATUS_PERMISSION
        } else if paused {
            keys::MAC_STATUS_PAUSED
        } else {
            keys::MAC_STATUS_RUNNING
        };
        self.status.setTitle(&NSString::from_str(t(key)));
        self.pause.setTitle(&NSString::from_str(t(keys::TRAY_MENU_PAUSE)));
        self.pause.setState(if paused { 1 } else { 0 });
        self.labs.setHidden(!crate::labs::enabled());
        self.move_pet.setHidden(!controls::enabled() || controls::hidden());
        self.pet_visibility.setHidden(!controls::enabled());
        self.pet_visibility.setTitle(&NSString::from_str(controls::visibility_label()));
        self.labs.setTitle(&NSString::from_str(t(if crate::labs::paused() { "labs.resume" } else { "labs.pause" })));
        self.move_pet.setTitle(&NSString::from_str(t("labs.move")));
        self.accessibility
            .setTitle(&NSString::from_str(t(keys::MAC_GRANT_ACCESSIBILITY)));
        self.accessibility.setHidden(permissions.accessibility);
        self.input_monitoring
            .setTitle(&NSString::from_str(t(keys::MAC_GRANT_INPUT_MONITORING)));
        self.input_monitoring
            .setHidden(!input_monitoring_required);
        self.open_log
            .setTitle(&NSString::from_str(t(keys::UI_ABOUT_OPEN_LOG)));
        self.settings.setTitle(&NSString::from_str(t(keys::TRAY_MENU_SETTINGS)));
        self.about.setTitle(&NSString::from_str(t(keys::MAC_MENU_ABOUT)));
        self.restart.setTitle(&NSString::from_str(t(keys::TRAY_MENU_RESTART)));
        self.quit.setTitle(&NSString::from_str(t(keys::TRAY_MENU_QUIT)));
        if let Some(button) = self.item.button(mtm) {
            button.setAppearsDisabled(paused || !active);
            button.setToolTip(Some(&NSString::from_str(t(key))));
        }
    }
}

impl Drop for Menu {
    fn drop(&mut self) {
        NSStatusBar::systemStatusBar().removeStatusItem(&self.item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 只建菜单、不弹出。`MOUSETROKE_SHOTS=<目录>` 时把各项图标存成图片，供人查看。
    #[test]
    fn popup_items_have_icons_dividers_and_disabled_state() {
        let items: Vec<MenuItem> = serde_json::from_str(r##"[
            {"label":"Copy","action":{"type":"key_sequence","keys":"#c"}},
            {"label":"Site","divider":true,"action":{"type":"open_url","url_template":"https://site.example.invalid/"}},
            {"label":"Finder","action":{"type":"launch_app","exe":"com.apple.finder"}},
            {"label":"Unset","action":{"type":"key_sequence","keys":""}},
            {"label":"Plain","icon":"none","action":{"type":"key_sequence","keys":"#v"}},
            {"label":"More","action":{"type":"menu","columns":1,"items":[{"label":"a","action":{"type":"preset","id":"system.lock"}}]}}
        ]"##).unwrap();
        // 安全：只建对象、不显示；测试里没有别的线程碰它们。
        let popup = Popup::new(&items, false, unsafe { MainThreadMarker::new_unchecked() });
        let entries: Vec<_> = popup.menu.itemArray().iter().collect();
        let titles: Vec<_> = entries.iter().map(|e| if e.isSeparatorItem() { "-".into() } else { e.title().to_string() }).collect();
        assert_eq!(titles, ["Copy", "-", "Site", "Finder", "Unset", "Plain", "More"]);
        assert_eq!(entries.iter().map(|e| e.isEnabled()).collect::<Vec<_>>()[2..], [true, true, false, true, true]);
        let template = |i: usize| entries[i].image().map(|image| image.isTemplate());
        assert_eq!([0, 2, 3, 4, 5, 6].map(template), [Some(true), Some(false), Some(false), Some(true), None, Some(true)]);
        if entries[0].respondsToSelector(sel!(preferredImageVisibility)) {
            let visibility = |i: usize| -> isize { unsafe { msg_send![&entries[i], preferredImageVisibility] } };
            assert_eq!([0, 2, 5, 6].map(visibility), [1, 1, 0, 1]);
        }
        assert!(entries[6].submenu().is_some() && popup.actions.len() == 5);
        if let Some(dir) = std::env::var_os("MOUSETROKE_SHOTS") {
            for (i, entry) in entries.iter().enumerate() {
                if let Some(tiff) = entry.image().and_then(|image| image.TIFFRepresentation()) {
                    std::fs::write(std::path::Path::new(&dir).join(format!("mac-{i}.tiff")), tiff.to_vec()).unwrap();
                }
            }
        }
    }
}
