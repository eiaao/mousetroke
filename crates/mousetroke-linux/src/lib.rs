//! Linux 平台层（KDE Plasma 6 / Wayland）。输入守护是独立进程，KWin 脚本回传光标与窗口，主进程运行引擎。
#![cfg(target_os = "linux")]
#![deny(unsafe_op_in_unsafe_fn)]

pub use mousetroke_engine::curl::{site_icon, webdav};
/// 供导出的 `log!` 宏引用，调用方无需直接依赖引擎 crate。
#[doc(hidden)]
pub use mousetroke_engine as __engine;

mod actions;
pub mod app;
mod audio;
pub mod clipboard;
pub mod desktop;
pub mod guard;
pub mod identity;
mod keyboard;
pub mod lua;
pub mod kwin;
pub mod launch;
pub mod llm;
mod ocr;
mod overlay;
mod popup;
mod presence;
mod session;
pub mod setup;
pub mod system;
mod text;
mod tray;
mod typing;
pub mod update;

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => { $crate::__engine::log::write_args(format_args!($($arg)*)) };
}
