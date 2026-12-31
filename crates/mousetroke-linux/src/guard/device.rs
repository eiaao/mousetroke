//! evdev 鼠标与 uinput 虚拟鼠标。只用到很少几个 ioctl，直接调用 libc。
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use super::router::{Event, Item, EV_KEY, EV_REL};

const EV_SYN: u16 = 0;
const EV_ABS: u16 = 3;
const SYN_REPORT: u16 = 0;
const SYN_DROPPED: u16 = 3;
const BTN_LEFT: usize = 0x110;
const KEY_CNT: usize = 0x300;
const REL_CNT: usize = 0x10;
const REL_HWHEEL: u16 = 6;
const REL_WHEEL: u16 = 8;
const REL_WHEEL_HI_RES: u16 = 11;
const REL_HWHEEL_HI_RES: u16 = 12;

/// 自己建的虚拟鼠标的 phys 前缀：枚举时据此排除。
pub const PHYS: &str = "mousetroke/";

const WRITE: libc::c_ulong = 1;
const READ: libc::c_ulong = 2;
const fn ioc(dir: libc::c_ulong, group: u8, nr: usize, size: usize) -> libc::c_ulong {
    dir << 30 | (size as libc::c_ulong) << 16 | (group as libc::c_ulong) << 8 | nr as libc::c_ulong
}

fn check(result: libc::c_int) -> io::Result<libc::c_int> {
    if result < 0 { Err(io::Error::last_os_error()) } else { Ok(result) }
}

/// 参数是整数的 ioctl。
fn ioctl_int(file: &File, group: u8, nr: usize, value: libc::c_int) -> io::Result<()> {
    // 安全：这些请求按值传整数，不访问用户内存。
    check(unsafe { libc::ioctl(file.as_raw_fd(), ioc(WRITE, group, nr, 4) as _, value as libc::c_ulong) }).map(drop)
}

/// 把内核数据读进 `buffer`。
fn ioctl_read(file: &File, nr: usize, buffer: &mut [u8]) -> io::Result<usize> {
    // 安全：请求号里带有缓冲区长度，内核最多写入这么多字节。
    check(unsafe { libc::ioctl(file.as_raw_fd(), ioc(READ, b'E', nr, buffer.len()) as _, buffer.as_mut_ptr()) }).map(|n| n as usize)
}

fn bit(bits: &[u8], index: usize) -> bool {
    bits[index / 8] & (1 << (index % 8)) != 0
}

fn read_text(file: &File, nr: usize) -> String {
    let mut buffer = [0; 80];
    let n = ioctl_read(file, nr, &mut buffer).unwrap_or(0);
    let text = &buffer[..n];
    String::from_utf8_lossy(text.split(|b| *b == 0).next().unwrap_or_default()).into_owned()
}

pub struct Mouse {
    file: File,
    keys: [u8; KEY_CNT / 8],
    rels: [u8; REL_CNT / 8],
    frame: Vec<Event>,
    /// 内核缓冲溢出，丢弃到下一个 SYN_REPORT，再按实际状态补齐按键。
    dropped: bool,
    down: Vec<u16>,
}

impl Mouse {
    /// 不是可用的鼠标（键盘、触摸板、绝对坐标设备、自己的虚拟鼠标）返回 `Ok(None)`。
    pub fn open(path: &Path) -> io::Result<Option<Self>> {
        let file = OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(path)?;
        let (mut keys, mut rels, mut types) = ([0; KEY_CNT / 8], [0; REL_CNT / 8], [0; 4]);
        ioctl_read(&file, 0x20, &mut types)?;
        ioctl_read(&file, 0x20 + EV_KEY as usize, &mut keys)?;
        ioctl_read(&file, 0x20 + EV_REL as usize, &mut rels)?;
        // 与 udev 的 ID_INPUT_KEYBOARD 相同：1..31 号键齐全才算键盘，带几个宏键的鼠标仍是鼠标
        let keyboard = (1..32).all(|k| bit(&keys, k));
        let mouse = bit(&rels, 0) && bit(&rels, 1) && bit(&keys, BTN_LEFT) && !bit(&types, EV_ABS as usize) && !keyboard;
        if !mouse || read_text(&file, 0x07).starts_with(PHYS) {
            return Ok(None);
        }
        Ok(Some(Self { file, keys, rels, frame: Vec::new(), dropped: false, down: Vec::new() }))
    }

    pub fn fd(&self) -> i32 {
        self.file.as_raw_fd()
    }

    /// 总线、厂商号、产品号、版本号（`struct input_id`）与名称。
    pub fn identity(&self) -> io::Result<([u8; 8], String)> {
        let mut id = [0; 8];
        ioctl_read(&self.file, 0x02, &mut id)?;
        Ok((id, read_text(&self.file, 0x06)))
    }

    fn keys_down(&self) -> io::Result<Vec<u16>> {
        let mut state = [0; KEY_CNT / 8];
        ioctl_read(&self.file, 0x18, &mut state)?;
        Ok((0..KEY_CNT).filter(|k| bit(&state, *k)).map(|k| k as u16).collect())
    }

    /// 所有键都松开时才独占，否则桌面会收不到已按下的键的抬起。返回是否已独占。
    pub fn try_grab(&mut self) -> io::Result<bool> {
        if !self.keys_down()?.is_empty() {
            return Ok(false);
        }
        // 先清掉积压的事件（桌面已经处理过）；独占之后到达的都归守护，不能再丢
        self.read(&mut Vec::new())?;
        self.frame.clear();
        self.down.clear();
        ioctl_int(&self.file, b'E', 0x90, 1)?;
        // 检查和独占之间恰好按下：桌面已看到按下，退回去等它松开
        if !self.keys_down()?.is_empty() {
            ioctl_int(&self.file, b'E', 0x90, 0)?;
            return Ok(false);
        }
        Ok(true)
    }

    /// 读出已到达的事件，按帧拆成处理单位。设备拔出时返回错误。
    pub fn read(&mut self, out: &mut Vec<Item>) -> io::Result<()> {
        const SIZE: usize = std::mem::size_of::<libc::input_event>();
        let mut buffer = [0u8; SIZE * 64];
        loop {
            let n = match self.file.read(&mut buffer) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            // 重新同步时读取的按键状态比这批数据里剩下的按键事件更新，内核也已清掉队列里的那些
            let mut resynced = false;
            for raw in buffer[..n].chunks_exact(SIZE) {
                let at = SIZE - 8; // 前面是时间戳
                let event = Event {
                    kind: u16::from_ne_bytes([raw[at], raw[at + 1]]),
                    code: u16::from_ne_bytes([raw[at + 2], raw[at + 3]]),
                    value: i32::from_ne_bytes([raw[at + 4], raw[at + 5], raw[at + 6], raw[at + 7]]),
                };
                if !(resynced && event.kind == EV_KEY) {
                    resynced |= self.event(event, out)?;
                }
            }
        }
    }

    /// 返回是否刚按实际状态重新同步过按键。
    fn event(&mut self, event: Event, out: &mut Vec<Item>) -> io::Result<bool> {
        match (event.kind, event.code) {
            (EV_SYN, SYN_DROPPED) => {
                self.dropped = true;
                self.frame.clear();
            }
            (EV_SYN, SYN_REPORT) if self.dropped => {
                self.dropped = false;
                let now = self.keys_down()?;
                for code in self.down.clone() {
                    if !now.contains(&code) {
                        self.key(code, false, out);
                    }
                }
                for code in now {
                    if !self.down.contains(&code) {
                        self.key(code, true, out);
                    }
                }
                return Ok(true);
            }
            (EV_SYN, SYN_REPORT) => self.split_frame(out),
            (EV_KEY | EV_REL, _) if !self.dropped => self.frame.push(event),
            _ => {}
        }
        Ok(false)
    }

    fn key(&mut self, code: u16, down: bool, out: &mut Vec<Item>) {
        self.down.retain(|c| *c != code);
        if down {
            self.down.push(code);
        }
        out.push(Item::Key { code, down });
    }

    /// 同一帧内按“移动、滚轮、按键”的顺序，与 libinput 一致。
    fn split_frame(&mut self, out: &mut Vec<Item>) {
        let frame = std::mem::take(&mut self.frame);
        let of = |kind: u16, codes: &[u16], other: bool| -> Vec<Event> {
            frame.iter().filter(|e| e.kind == kind && codes.contains(&e.code) != other).copied().collect()
        };
        let motion = of(EV_REL, &[REL_WHEEL, REL_WHEEL_HI_RES, REL_HWHEEL, REL_HWHEEL_HI_RES], true);
        if !motion.is_empty() {
            out.push(Item::Pass(motion));
        }
        for (low, high, horizontal) in [(REL_WHEEL, REL_WHEEL_HI_RES, false), (REL_HWHEEL, REL_HWHEEL_HI_RES, true)] {
            let events = of(EV_REL, &[low, high], false);
            if events.is_empty() {
                continue;
            }
            let sum = |code: u16| events.iter().filter(|e| e.code == code).map(|e| e.value).sum::<i32>();
            // 有高精度滚轮的设备，低精度事件只是它的累计，不重复算
            let delta = if bit(&self.rels, high as usize) { sum(high) } else { sum(low) * 120 };
            out.push(Item::Wheel { events, horizontal, delta });
        }
        for event in frame.iter().filter(|e| e.kind == EV_KEY && e.value != 2) {
            self.key(event.code, event.value != 0, out);
        }
    }
}

/// uinput 虚拟设备。
pub struct Virtual(File);

impl Virtual {
    /// 与物理鼠标能力、厂商号、产品号、名称相同：KWin 按后三项保存指针设置，加速等得以沿用。
    pub fn clone_of(mouse: &Mouse, id: u32) -> io::Result<Self> {
        let (input_id, name) = mouse.identity()?;
        let (keys, rels) = ((0..KEY_CNT).filter(|k| bit(&mouse.keys, *k)), (0..REL_CNT).filter(|r| bit(&mouse.rels, *r)));
        Self::create(keys, rels, input_id, &name, &format!("{PHYS}{id}"))
    }

    pub(crate) fn script_mouse() -> io::Result<Self> {
        Self::create(0x110..=0x114, [0, 1, 6, 8].into_iter(), [6,0,0,0,0,0,1,0], "Mousetroke script", &format!("{PHYS}script"))
    }

    /// 发送快捷键用的键盘：251 号之前的普通键与媒体键。
    pub fn keyboard() -> io::Result<Self> {
        let id = [0x06, 0, 0, 0, 0, 0, 1, 0]; // BUS_VIRTUAL，版本 1
        Self::create(1..=250, std::iter::empty(), id, "Mousetroke keyboard", &format!("{PHYS}keyboard"))
    }

    fn create(keys: impl Iterator<Item = usize>, rels: impl Iterator<Item = usize>, input_id: [u8; 8], name: &str, phys: &str) -> io::Result<Self> {
        let file = OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open("/dev/uinput")?;
        ioctl_int(&file, b'U', 100, EV_KEY as i32)?;
        for code in keys {
            ioctl_int(&file, b'U', 101, code as i32)?;
        }
        for code in rels {
            ioctl_int(&file, b'U', 100, EV_REL as i32)?;
            ioctl_int(&file, b'U', 102, code as i32)?;
        }
        let phys = std::ffi::CString::new(phys)?;
        // 安全：UI_SET_PHYS 从以 NUL 结尾的字符串复制，字符串在调用期间有效。
        check(unsafe { libc::ioctl(file.as_raw_fd(), ioc(WRITE, b'U', 108, std::mem::size_of::<usize>()) as _, phys.as_ptr()) })?;

        // struct uinput_setup：input_id(8) + name[80] + ff_effects_max(4)
        let mut setup = [0u8; 92];
        setup[..8].copy_from_slice(&input_id);
        let name = &name.as_bytes()[..name.len().min(79)];
        setup[8..8 + name.len()].copy_from_slice(name);
        if name.is_empty() {
            setup[8] = b'?'; // 内核拒绝空名称
        }
        // 安全：长度与内核的 struct uinput_setup 一致，只读。
        check(unsafe { libc::ioctl(file.as_raw_fd(), ioc(WRITE, b'U', 3, setup.len()) as _, setup.as_ptr()) })?;
        // 安全：UI_DEV_CREATE 没有参数。
        check(unsafe { libc::ioctl(file.as_raw_fd(), ioc(0, b'U', 1, 0) as _) })?;
        Ok(Self(file))
    }

    pub fn emit(&mut self, events: &[Event]) -> io::Result<()> {
        const SIZE: usize = std::mem::size_of::<libc::input_event>();
        let syn = Event { kind: EV_SYN, code: SYN_REPORT, value: 0 };
        let mut bytes = Vec::with_capacity(SIZE * (events.len() + 1));
        for event in events.iter().chain([&syn]) {
            bytes.resize(bytes.len() + SIZE - 8, 0); // 时间戳由内核填写
            bytes.extend(event.kind.to_ne_bytes());
            bytes.extend(event.code.to_ne_bytes());
            bytes.extend(event.value.to_ne_bytes());
        }
        self.0.write_all(&bytes)
    }
}
