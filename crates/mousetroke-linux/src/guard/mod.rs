//! 输入守护：独占鼠标、经虚拟鼠标转发，按键由主进程裁决。单独成进程，任一方卡死都不会让鼠标失灵：
//! 主进程不答复 → 守护放行并退出；守护不答复 → 主进程杀掉它，内核随即解除独占并松开虚拟按键。
//!
//! 守护只需要一个已连接的流式 socket（[`serve`]），不关心由谁启动。
mod client;
mod device;
mod protocol;
mod router;
mod server;

pub use device::{Virtual, PHYS};
pub use router::Event as RawEvent;
pub use client::{Client, Notice};
pub use protocol::{Button, FromGuard, Inject};
pub use server::{serve, serve_stdin};
