//! 守护与主进程之间的定长消息（12 字节，本机字节序；两端是同一个程序）。
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;

use mousetroke_core::schema::MouseButton;

pub const FRAME: usize = 12;

/// 鼠标键的 evdev 键码（`BTN_LEFT` 等）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Button(pub u16);

impl Button {
    pub const LEFT: Button = Button(0x110);
    pub const RIGHT: Button = Button(0x111);

    pub fn from_engine(button: MouseButton) -> Self {
        Button(match button {
            MouseButton::Left => 0x110,
            MouseButton::Right => 0x111,
            MouseButton::Middle => 0x112,
            MouseButton::X1 => 0x113,
            MouseButton::X2 => 0x114,
        })
    }

    /// 引擎不认识的键（更多侧键）返回 None，守护直接放行。
    pub fn to_engine(self) -> Option<MouseButton> {
        Some(match self.0 {
            0x110 => MouseButton::Left,
            0x111 => MouseButton::Right,
            0x112 => MouseButton::Middle,
            0x113 => MouseButton::X1,
            0x114 => MouseButton::X2,
            _ => return None,
        })
    }

    /// 在 [`ToGuard::Watch`] 里的位。
    pub fn bit(self) -> u32 {
        self.to_engine().map_or(0, |_| 1 << (self.0 - 0x110))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inject {
    /// 补发按下；物理键已经抬起时改为补发一次单击，不会留下按住的键。
    Down,
    /// 补发抬起；虚拟键没按着时忽略。
    Up,
    Click,
}

/// 守护自行停止的原因；主进程据此决定是否重启。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitReason {
    /// 用户同时按住左右键：保持释放，等用户恢复。
    Emergency,
    /// 主进程连续不答复裁决。
    Unresponsive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToGuard {
    /// 开始或停止独占。
    Grab(bool),
    /// 空闲时哪些键按下要裁决（[`Button::bit`] 的组合）；其他键直接放行。
    Watch(u32),
    Verdict { seq: u32, swallow: bool },
    Inject(Button, Inject),
    Ping,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FromGuard {
    /// 按键按下，等待 [`ToGuard::Verdict`]。
    Down { seq: u32, button: Button },
    /// 裁决过的键已抬起；是否转发由守护按虚拟键状态决定，无需答复。
    Up(Button),
    /// 按住触发键时的滚轮（120 = 一格，正 = 向上/向右），等待裁决。
    Wheel { seq: u32, horizontal: bool, delta: i32 },
    /// 裁决超时，已放行；或设备拔出、停止独占。主进程应取消进行中的手势。
    Reset,
    Exiting(ExitReason),
    Pong,
    ButtonsHeld(bool),
    /// 正在独占的鼠标数。
    Mice(u32),
}

type Raw = (u8, u8, u16, u32, i32);

fn pack((kind, flag, code, seq, value): Raw) -> [u8; FRAME] {
    let mut b = [0; FRAME];
    b[0] = kind;
    b[1] = flag;
    b[2..4].copy_from_slice(&code.to_ne_bytes());
    b[4..8].copy_from_slice(&seq.to_ne_bytes());
    b[8..].copy_from_slice(&value.to_ne_bytes());
    b
}

fn unpack(b: &[u8]) -> Raw {
    let word = |i: usize| [b[i], b[i + 1], b[i + 2], b[i + 3]];
    (b[0], b[1], u16::from_ne_bytes([b[2], b[3]]), u32::from_ne_bytes(word(4)), i32::from_ne_bytes(word(8)))
}

pub trait Message: Sized {
    fn encode(self) -> [u8; FRAME];
    fn decode(bytes: &[u8]) -> Option<Self>;
}

impl Message for ToGuard {
    fn encode(self) -> [u8; FRAME] {
        pack(match self {
            ToGuard::Grab(on) => (1, on as u8, 0, 0, 0),
            ToGuard::Watch(mask) => (2, 0, 0, mask, 0),
            ToGuard::Verdict { seq, swallow } => (3, swallow as u8, 0, seq, 0),
            ToGuard::Inject(button, how) => (4, how as u8, button.0, 0, 0),
            ToGuard::Ping => (5, 0, 0, 0, 0),
        })
    }
    fn decode(bytes: &[u8]) -> Option<Self> {
        let (kind, flag, code, seq, _) = unpack(bytes);
        Some(match kind {
            1 => ToGuard::Grab(flag != 0),
            2 => ToGuard::Watch(seq),
            3 => ToGuard::Verdict { seq, swallow: flag != 0 },
            4 => ToGuard::Inject(Button(code), [Inject::Down, Inject::Up, Inject::Click].into_iter().find(|i| *i as u8 == flag)?),
            5 => ToGuard::Ping,
            _ => return None,
        })
    }
}

impl Message for FromGuard {
    fn encode(self) -> [u8; FRAME] {
        pack(match self {
            FromGuard::Down { seq, button } => (1, 0, button.0, seq, 0),
            FromGuard::Up(button) => (2, 0, button.0, 0, 0),
            FromGuard::Wheel { seq, horizontal, delta } => (3, horizontal as u8, 0, seq, delta),
            FromGuard::Reset => (4, 0, 0, 0, 0),
            FromGuard::Exiting(reason) => (5, reason as u8, 0, 0, 0),
            FromGuard::ButtonsHeld(held) => (8, held as u8, 0, 0, 0),
            FromGuard::Pong => (6, 0, 0, 0, 0),
            FromGuard::Mice(n) => (7, 0, 0, n, 0),
        })
    }
    fn decode(bytes: &[u8]) -> Option<Self> {
        let (kind, flag, code, seq, value) = unpack(bytes);
        Some(match kind {
            1 => FromGuard::Down { seq, button: Button(code) },
            2 => FromGuard::Up(Button(code)),
            3 => FromGuard::Wheel { seq, horizontal: flag != 0, delta: value },
            4 => FromGuard::Reset,
            5 => FromGuard::Exiting(if flag == ExitReason::Emergency as u8 { ExitReason::Emergency } else { ExitReason::Unresponsive }),
            6 => FromGuard::Pong,
            7 => FromGuard::Mice(seq),
            8 => FromGuard::ButtonsHeld(flag != 0),
            _ => return None,
        })
    }
}

/// 非阻塞 socket 上的消息收发。
pub struct Channel {
    pub stream: UnixStream,
    buffer: Vec<u8>,
}

impl Channel {
    pub fn new(stream: UnixStream) -> io::Result<Self> {
        stream.set_nonblocking(true)?;
        Ok(Self { stream, buffer: Vec::with_capacity(64 * FRAME) })
    }

    /// 对方长时间不读、缓冲写满也算错误：调用方按对方已失去响应处理。
    pub fn send(&mut self, message: impl Message) -> io::Result<()> {
        self.stream.write_all(&message.encode())
    }

    /// 取出已到达的全部消息；对方关闭时返回 `UnexpectedEof`（之前到达的消息已放进 `out`）。
    pub fn receive<M: Message>(&mut self, out: &mut Vec<M>) -> io::Result<()> {
        let mut chunk = [0; 64 * FRAME];
        let result = loop {
            match self.stream.read(&mut chunk) {
                Ok(0) => break Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => self.buffer.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break Ok(()),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => break Err(e),
            }
        };
        let whole = self.buffer.len() / FRAME * FRAME;
        out.extend(self.buffer[..whole].chunks_exact(FRAME).filter_map(M::decode));
        self.buffer.drain(..whole);
        result
    }
}
