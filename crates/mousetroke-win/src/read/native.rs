//! 直接读取记事本、Notepad++ 里圈住的文字，不用识别。
//!
//! 只发系统会代为搬运数据的消息（多行 Edit 控件），或只带数值的消息（Scintilla），
//! 不读写对方内存，不改选区和剪贴板。字的中心在圈内才算。拿不准或太慢就返回 `None`，改用识别。

use mousetroke_core::snip::Rect;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Globalization::{MultiByteToWideChar, MULTI_BYTE_TO_WIDE_CHAR_FLAGS};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Controls::{EM_GETFIRSTVISIBLELINE, EM_GETLINE, EM_GETLINECOUNT, EM_GETPASSWORDCHAR, EM_LINEINDEX, EM_LINELENGTH, EM_POSFROMCHAR};
use windows::Win32::UI::WindowsAndMessaging::*;

/// 全部消息加起来的时限。
const LIMIT: Duration = Duration::from_millis(300);
/// Scintilla 要逐字节读，圈得很大时改用识别。
const MAX_BYTES: isize = 4096;

struct Control {
    hwnd: HWND,
    deadline: Instant,
}

impl Control {
    fn send(&self, msg: u32, wp: usize, lp: isize) -> Option<isize> {
        let left = self.deadline.checked_duration_since(Instant::now())?;
        let mut result = 0usize;
        let ok = unsafe { SendMessageTimeoutW(self.hwnd, msg, WPARAM(wp), LPARAM(lp), SMTO_ABORTIFHUNG | SMTO_BLOCK, left.as_millis() as u32 + 1, Some(&mut result)) };
        (ok.0 != 0).then_some(result as isize)
    }
}

pub(super) fn read(area: Rect) -> Option<String> {
    let center = POINT { x: area.x + area.w / 2, y: area.y + area.h / 2 };
    let hwnd = unsafe { WindowFromPoint(center) };
    let mut class = [0u16; 32];
    let len = unsafe { GetClassNameW(hwnd, &mut class) } as usize;
    let mut origin = POINT { x: area.x, y: area.y };
    let _ = unsafe { ScreenToClient(hwnd, &mut origin) };
    let area = Rect::new(origin.x, origin.y, area.w, area.h);
    // 圈到了控件外面，直接读会漏掉那部分
    let mut client = RECT::default();
    unsafe { GetClientRect(hwnd, &mut client) }.ok()?;
    if area.x < 0 || area.y < 0 || area.right() > client.right || area.bottom() > client.bottom {
        return None;
    }
    let control = Control { hwnd, deadline: Instant::now() + LIMIT };
    let lines = match String::from_utf16_lossy(&class[..len]).as_str() {
        "Edit" => edit(&control, area),
        "Scintilla" => scintilla(&control, area),
        _ => None,
    }?;
    let text = lines.join("\n");
    (!text.trim().is_empty()).then_some(text)
}

/// 经典记事本。只认多行的：单行输入框旁边常有别的内容，圈的多半不只是它。
fn edit(c: &Control, area: Rect) -> Option<Vec<String>> {
    let style = unsafe { GetWindowLongPtrW(c.hwnd, GWL_STYLE) };
    if style & ES_MULTILINE as isize == 0 || style & ES_PASSWORD as isize != 0 || c.send(EM_GETPASSWORDCHAR, 0, 0)? != 0 {
        return None;
    }
    let position = |i: isize| c.send(EM_POSFROMCHAR, i as usize, 0).map(|v| (v as i16 as i32, (v >> 16) as i16 as i32));
    let (first, count) = (c.send(EM_GETFIRSTVISIBLELINE, 0, 0)?, c.send(EM_GETLINECOUNT, 0, 0)?);
    let top = position(c.send(EM_LINEINDEX, first as usize, 0)?)?.1;
    // 只有一行时量不出行高，交给识别
    let height = position(c.send(EM_LINEINDEX, first as usize + 1, 0).filter(|i| *i >= 0)?)?.1 - top;
    if height <= 0 {
        return None;
    }
    let mut out = Vec::new();
    for line in first..count {
        let middle = top + height * (line - first) as i32 + height / 2;
        if middle > area.bottom() {
            break;
        }
        if middle < area.y {
            continue;
        }
        let start = c.send(EM_LINEINDEX, line as usize, 0)?;
        let len = c.send(EM_LINELENGTH, start as usize, 0)? as usize;
        // 缓冲区的第一个字存放它的大小
        let mut text = vec![0u16; len + 1];
        text[0] = u16::try_from(len + 1).ok()?;
        let got = c.send(EM_GETLINE, line as usize, text.as_mut_ptr() as isize)? as usize;
        text.truncate(got);
        // 第一个中心在 x 右边的字
        let find = |x: i32| -> Option<usize> {
            let (mut lo, mut hi) = (0, got);
            while lo < hi {
                let mid = (lo + hi) / 2;
                let left = position(start + mid as isize)?.0;
                let right = if mid + 1 < got { position(start + mid as isize + 1)?.0 } else { left + height / 2 };
                if (left + right) / 2 < x { lo = mid + 1 } else { hi = mid }
            }
            Some(lo)
        };
        let (from, to) = (find(area.x)?, find(area.right())?);
        if from < to {
            out.push(String::from_utf16_lossy(&text[from..to]));
        }
    }
    Some(out)
}

/// Notepad++ 等使用的 Scintilla 编辑器。
fn scintilla(c: &Control, area: Rect) -> Option<Vec<String>> {
    const GET_CHAR_AT: u32 = 2007;
    const POSITION_FROM_POINT: u32 = 2022;
    const GET_CODE_PAGE: u32 = 2137;
    const POINT_X_FROM_POSITION: u32 = 2164;
    const POINT_Y_FROM_POSITION: u32 = 2165;
    const TEXT_HEIGHT: u32 = 2279;
    let height = c.send(TEXT_HEIGHT, 0, 0)?.max(1) as i32;
    let code_page = c.send(GET_CODE_PAGE, 0, 0)? as u32;
    let (mut out, mut total) = (Vec::new(), 0);
    // 行从控件顶端开始排
    let mut y = area.y.max(0) / height * height + height / 2;
    if y < area.y {
        y += height;
    }
    while y <= area.bottom() {
        let at = |x: i32| c.send(POSITION_FROM_POINT, x.max(0) as usize, y as isize);
        let (from, to) = (at(area.x)?, at(area.right())?);
        // 圈在文末以下时，返回的是最后一行的位置
        let same_row = |pos: isize| c.send(POINT_Y_FROM_POSITION, 0, pos).map(|top| (top as i32 - (y - height / 2)).abs() <= height / 2);
        if to > from && same_row(from)? && (c.send(POINT_X_FROM_POSITION, 0, from)? as i32) < area.right() {
            total += to - from;
            if total > MAX_BYTES {
                return None;
            }
            let bytes = (from..to).map(|p| c.send(GET_CHAR_AT, p as usize, 0).map(|b| b as u8)).collect::<Option<Vec<u8>>>()?;
            out.push(decode(&bytes, code_page)?);
        }
        y += height;
    }
    Some(out)
}

/// 按代码页转成文字（0 是系统默认代码页）。
fn decode(bytes: &[u8], code_page: u32) -> Option<String> {
    let mut wide = vec![0u16; bytes.len()];
    let n = unsafe { MultiByteToWideChar(code_page, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, Some(&mut wide)) };
    (n > 0).then(|| String::from_utf16_lossy(&wide[..n as usize]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_utf8_and_gbk() {
        assert_eq!(decode("金额 12.80".as_bytes(), 65001).as_deref(), Some("金额 12.80"));
        assert_eq!(decode(&[0xBD, 0xF0, 0xB6, 0xEE], 936).as_deref(), Some("金额"));
    }
    /// 在隐藏桌面上打开程序读文字：`MOUSETROKE_EDITOR` 是带文件名的命令行，文件每行是“第N行 金额 128.50 元 abc”。
    #[test]
    #[ignore = "需要本机的编辑器，会打开窗口（在隐藏桌面上）"]
    fn live_native() {
        use windows::core::{w, PWSTR};
        use windows::Win32::Foundation::RECT;
        use windows::Win32::System::StationsAndDesktops::{CreateDesktopW, SetThreadDesktop, DESKTOP_CONTROL_FLAGS};
        use windows::Win32::System::Threading::{CreateProcessW, TerminateProcess, WaitForInputIdle, PROCESS_INFORMATION, STARTUPINFOW};
        unsafe extern "system" fn largest(hwnd: HWND, best: LPARAM) -> windows::core::BOOL {
            let mut class = [0u16; 32];
            let n = GetClassNameW(hwnd, &mut class) as usize;
            let mut r = RECT::default();
            let _ = GetWindowRect(hwnd, &mut r);
            let best = &mut *(best.0 as *mut RECT);
            if matches!(String::from_utf16_lossy(&class[..n]).as_str(), "Edit" | "Scintilla") && IsWindowVisible(hwnd).as_bool() && (r.right - r.left) * (r.bottom - r.top) > (best.right - best.left) * (best.bottom - best.top) {
                *best = r;
            }
            true.into()
        }
        unsafe extern "system" fn top(hwnd: HWND, best: LPARAM) -> windows::core::BOOL {
            let _ = EnumChildWindows(Some(hwnd), Some(largest), best);
            true.into()
        }
        unsafe {
            let desktop = CreateDesktopW(w!("mousetroke-native-test"), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1000_0000, None).unwrap();
            SetThreadDesktop(desktop).unwrap();
            let mut name: Vec<u16> = "winsta0\\mousetroke-native-test\0".encode_utf16().collect();
            let mut command: Vec<u16> = std::env::var("MOUSETROKE_EDITOR").unwrap().encode_utf16().chain([0]).collect();
            let startup = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(name.as_mut_ptr()), ..Default::default() };
            let mut process = PROCESS_INFORMATION::default();
            CreateProcessW(None, Some(PWSTR(command.as_mut_ptr())), None, None, false, Default::default(), None, None, &startup, &mut process).unwrap();
            println!("pid {}", process.dwProcessId);
            WaitForInputIdle(process.hProcess, 10_000);
            std::thread::sleep(Duration::from_secs(2));
            let mut r = RECT::default();
            let _ = EnumWindows(Some(top), LPARAM(&mut r as *mut _ as isize));
            let started = Instant::now();
            let whole = read(Rect::new(r.left, r.top + 2, r.right - r.left - 30, 50));
            let part = read(Rect::new(r.left + 90, r.top + 2, 100, 50));
            println!("{:?}\n{whole:?}\n{part:?}", started.elapsed() / 2);
            // 先结束自己开的程序，再判断
            let _ = TerminateProcess(process.hProcess, 0);
            let (whole, part) = (whole.unwrap(), part.unwrap());
            assert!(whole.starts_with("第1行 金额 128.50 元 abc\n第2行 金额 128.50 元 abc"));
            assert!(part.lines().all(|l| !l.is_empty() && whole.contains(l)) && part.len() < whole.len());
        }
    }
}
