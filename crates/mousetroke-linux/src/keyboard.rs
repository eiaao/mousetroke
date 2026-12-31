//! 用虚拟键盘发送按键序列。字符键按当前键盘布局找位置：法语布局的 Ctrl+A 要按在美式 Q 的位置上。
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use mousetroke_core::keymap::vk_to_evdev;
use mousetroke_core::keyseq::{Action, Key, ModKey};
use xkbcommon::xkb;

use crate::guard::{RawEvent, Virtual};

const SHIFT: u16 = 42;
/// xkb 键码 = evdev 键码 + 8。
const XKB_OFFSET: u32 = 8;
/// 每次击键之后停一下：一长串按键一口气写完会溢出内核给 KWin 的事件缓冲。
const KEY_GAP: Duration = Duration::from_millis(1);

/// 当前键盘布局（KWin 发来的 xkb 键盘映射与生效的布局序号）。
pub struct Layout {
    keymap: Option<xkb::Keymap>,
    pub active: u32,
}

impl Layout {
    pub fn new(keymap: &str, active: u32) -> Self {
        let context = xkb::Context::new(xkb::CONTEXT_NO_DEFAULT_INCLUDES);
        let keymap = (!keymap.is_empty()).then(|| xkb::Keymap::new_from_string(&context, keymap.to_owned(), xkb::KEYMAP_FORMAT_TEXT_V1, xkb::KEYMAP_COMPILE_NO_FLAGS)).flatten();
        Self { keymap, active }
    }

    /// 虚拟键码在当前布局里的 evdev 键码，以及要不要按 Shift。`shift` 为配置里是否带 Shift。
    pub(crate) fn locate(&self, vk: u16, shift: bool) -> Option<(u16, bool)> {
        let fallback = vk_to_evdev(vk)?;
        let (Some(keymap), Some(character)) = (&self.keymap, us_character(vk)) else { return Some((fallback, shift)) };
        let find = |character: char, layout: u32, level: u32| {
            let wanted = xkb::utf32_to_keysym(character as u32);
            (keymap.min_keycode().raw()..=keymap.max_keycode().raw())
                .filter(|code| (XKB_OFFSET + 1..=XKB_OFFSET + 250).contains(code) && layout < keymap.num_layouts_for_key((*code).into()))
                .find(|code| keymap.key_get_syms_by_level((*code).into(), layout, level) == [wanted])
                .map(|code| (code - XKB_OFFSET) as u16)
        };
        // 带 Shift 的标点（如 `?`）在配置里按美式拆成了 Shift + 键，这里还原成字符再找
        if let Some(symbol) = US_PUNCTUATION.iter().find(|p| p.0 == vk && shift).map(|p| p.2) {
            if let Some(level) = (0..2).find(|level| find(symbol, self.active, *level).is_some()) {
                return find(symbol, self.active, level).map(|code| (code, level == 1));
            }
        }
        if let Some(code) = find(character, self.active, 0) {
            return Some((code, shift));
        }
        // 数字行在有的布局里要按 Shift，但快捷键认的是位置
        if !character.is_ascii_digit() {
            if let Some(code) = find(character, self.active, 1) {
                return Some((code, true));
            }
        }
        // 俄语等非拉丁布局：程序会按其他已启用的布局或美式位置解读快捷键
        Some(((0..keymap.num_layouts()).find_map(|layout| find(character, layout, 0)).unwrap_or(fallback), shift))
    }
}

/// 美式布局的标点键：(虚拟键码, 不按 Shift, 按 Shift)。
const US_PUNCTUATION: [(u16, char, char); 11] = [
    (0xC0, '`', '~'), (0xBD, '-', '_'), (0xBB, '=', '+'), (0xDB, '[', '{'), (0xDD, ']', '}'), (0xDC, '\\', '|'),
    (0xBA, ';', ':'), (0xDE, '\'', '"'), (0xBC, ',', '<'), (0xBE, '.', '>'), (0xBF, '/', '?'),
];

/// 字符键在美式布局上不按 Shift 打出的字符。
fn us_character(vk: u16) -> Option<char> {
    match vk {
        0x30..=0x39 => Some(vk as u8 as char),
        0x41..=0x5A => Some((vk as u8 as char).to_ascii_lowercase()),
        _ => US_PUNCTUATION.iter().find(|p| p.0 == vk).map(|p| p.1),
    }
}

pub struct Keyboard(Virtual);

impl Keyboard {
    pub fn open() -> io::Result<Self> {
        Virtual::keyboard().map(Self)
    }

    /// `allowed` 变为 false（锁屏、切走用户）后，剩下的按键不再发送；已按下的照常抬起。
    pub fn play(&mut self, actions: &[Action], layout: &Layout, allowed: &AtomicBool) -> io::Result<()> {
        for action in actions {
            if !allowed.load(Ordering::Relaxed) {
                break;
            }
            match action {
                Action::SleepMs(ms) => std::thread::sleep(Duration::from_millis(*ms as u64)),
                Action::Key { key: Key::Vk(vk), mods, repeat } => {
                    let Some((code, shift)) = layout.locate(*vk, mods.contains(&ModKey::Shift)) else { continue };
                    let mut held: Vec<u16> = Vec::new();
                    let mods = mods.iter().filter_map(|m| match m {
                        ModKey::Ctrl => Some(29),
                        ModKey::Alt => Some(56),
                        ModKey::Shift => None,
                        ModKey::Win => Some(125),
                    });
                    for m in mods.chain(shift.then_some(SHIFT)) {
                        if !held.contains(&m) {
                            held.push(m);
                        }
                    }
                    let strokes = held.iter().map(|c| (*c, 1)).chain((0..*repeat).take_while(|_| allowed.load(Ordering::Relaxed)).flat_map(|_| [(code, 1), (code, 0)])).chain(held.iter().rev().map(|c| (*c, 0)));
                    for (code, value) in strokes {
                        self.0.emit(&[RawEvent { kind: 1, code, value }])?;
                        std::thread::sleep(KEY_GAP);
                    }
                }
                // 文字由调用方输入；鼠标键在检查配置时已按不支持处理
                _ => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(names: &str, active: u32) -> Layout {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        Layout { keymap: xkb::Keymap::new_from_names(&context, "", "", names, "", None, xkb::KEYMAP_COMPILE_NO_FLAGS), active }
    }

    /// 需要系统的 xkb-data；桌面系统与 CI 镜像都有。
    #[test]
    fn character_keys_follow_the_active_layout() {
        const A: u16 = 0x41;
        const SLASH: u16 = 0xBF;
        assert_eq!(layout("us", 0).locate(A, false), Some((30, false)));
        assert_eq!(layout("fr", 0).locate(A, false), Some((16, false)));
        assert_eq!(layout("us,fr", 1).locate(A, false), Some((16, false)));
        // 德语的斜杠是 Shift+7；法语数字行要按 Shift 才出数字，快捷键仍按位置
        assert_eq!(layout("de", 0).locate(SLASH, false), Some((8, true)));
        assert_eq!(layout("fr", 0).locate(0x31, false), Some((2, false)));
        // 问号：德语在 ß 键上按 Shift，法语在逗号键上按 Shift；德语的加号自成一键，不按 Shift
        assert_eq!(layout("de", 0).locate(SLASH, true), Some((12, true)));
        assert_eq!(layout("fr", 0).locate(SLASH, true), Some((50, true)));
        assert_eq!(layout("de", 0).locate(0xBB, true), Some((27, false)));
        assert_eq!(layout("us", 0).locate(A, true), Some((30, true)));
        // 俄语布局打不出拉丁字母：用另一个布局的位置，没有就用美式位置
        assert_eq!(layout("ru,fr", 0).locate(A, false), Some((16, false)));
        assert_eq!(layout("ru", 0).locate(A, false), Some((30, false)));
        // 功能键与位置无关；拿不到布局时按美式
        assert_eq!(layout("fr", 0).locate(0x74, false), Some((63, false)));
        assert_eq!(Layout::new("", 0).locate(A, false), Some((30, false)));
    }
}
