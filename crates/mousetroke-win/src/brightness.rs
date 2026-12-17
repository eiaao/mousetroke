//! 显示器亮度：外接显示器走 DDC/CI（dxva2），笔记本内屏回落到 WMI。
//!
//! 两条路径都可能不可用（显示器关了 DDC、虚拟机等），失败返回 `None`。
//! WMI 在进程内直接调用（COM），不经过 PowerShell（启动一次要几秒，#166）；
//! 探测结果按显示器缓存。连续滚轮调节时同一显示器的调节合并成批（见 [`adjust`]）。

use std::collections::HashMap;
use std::sync::{Condvar, Mutex};

use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetMonitorContrast, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, SetMonitorContrast, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, HMONITOR, MONITOR_DEFAULTTONEAREST};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Backend {
    Ddc,
    Wmi,
    None,
}

static BACKENDS: Mutex<Option<HashMap<isize, Backend>>> = Mutex::new(None);

fn cached(m: HMONITOR) -> Option<Backend> {
    BACKENDS.lock().ok()?.as_ref()?.get(&(m.0 as isize)).copied()
}

fn remember(m: HMONITOR, b: Backend) {
    if let Ok(mut g) = BACKENDS.lock() {
        g.get_or_insert_with(HashMap::new).insert(m.0 as isize, b);
    }
}

/// 读取 (x, y) 所在显示器亮度（0..=100）。
pub fn get(x: i32, y: i32) -> Option<u32> {
    adjust(x, y, 0)
}

/// 调整 (x, y) 所在显示器亮度 `delta` 个百分点，返回新的亮度（0..=100）。
///
/// 连续滚轮时每格一个线程同时调用：同一显示器同一时间只有一个调用真正去调，
/// 调节期间新来的增量累加，下一轮一次调完；其余调用等包含自己增量的那一轮结束，
/// 返回不早于那一轮的最新结果。慢的路径（WMI）不会被同时调用多次、互相覆盖读到的旧值。
pub fn adjust(x: i32, y: i32, delta: i32) -> Option<u32> {
    let mon = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
    batched(mon.0 as isize, delta, |d| apply(HMONITOR(mon.0), d))
}

#[derive(Default)]
struct Slot {
    pending: i32,
    busy: bool,
    submitted: u64,
    done: u64,
    last: Option<u32>,
}

static SLOTS: Mutex<Option<HashMap<isize, Slot>>> = Mutex::new(None);
static SLOT_DONE: Condvar = Condvar::new();

fn batched(key: isize, delta: i32, apply: impl Fn(i32) -> Option<u32>) -> Option<u32> {
    let mut slots = SLOTS.lock().ok()?;
    let slot = slots.get_or_insert_with(HashMap::new).entry(key).or_default();
    slot.pending += delta;
    slot.submitted += 1;
    let ticket = slot.submitted;
    loop {
        let slot = slots.as_mut()?.get_mut(&key)?;
        if slot.done >= ticket {
            return slot.last;
        }
        if slot.busy {
            slots = SLOT_DONE.wait(slots).ok()?;
            continue;
        }
        slot.busy = true;
        let (d, upto) = (std::mem::take(&mut slot.pending), slot.submitted);
        drop(slots);
        let result = apply(d);
        slots = SLOTS.lock().ok()?;
        let slot = slots.as_mut()?.get_mut(&key)?;
        (slot.busy, slot.done, slot.last) = (false, upto, result);
        SLOT_DONE.notify_all();
    }
}

/// 鼠标所在显示器的对比度调整 `delta` 个百分点，并提示结果。只有 DDC/CI（外接显示器）支持。
pub fn adjust_contrast(delta: i32) {
    use mousetroke_core::i18n::{keys, t, tf};
    let mut pt = POINT::default();
    let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt) };
    let mon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    // 和亮度共用批处理，键取反区分
    match batched(!(mon.0 as isize), delta, |d| ddc_with(HMONITOR(mon.0), d, CONTRAST)) {
        Some(v) => crate::engine::push_toast(tf(keys::OVERLAY_CONTRAST, &[("value", &v.to_string())]), 900),
        None => crate::engine::push_toast(t(keys::OVERLAY_CONTRAST_UNSUPPORTED).into(), 1500),
    }
}

/// DDC/CI 的一项设置：读（最小、当前、最大）和写。
struct Vcp {
    get: unsafe fn(windows::Win32::Foundation::HANDLE, *mut u32, *mut u32, *mut u32) -> i32,
    set: unsafe fn(windows::Win32::Foundation::HANDLE, u32) -> i32,
}

const BRIGHTNESS: Vcp = Vcp { get: |h, a, b, c| unsafe { GetMonitorBrightness(h, a, b, c) }, set: |h, v| unsafe { SetMonitorBrightness(h, v) } };
const CONTRAST: Vcp = Vcp { get: |h, a, b, c| unsafe { GetMonitorContrast(h, a, b, c) }, set: |h, v| unsafe { SetMonitorContrast(h, v) } };

/// 实际调一次：按缓存的路径；首次先试 DDC 再试 WMI，并记住结果。
fn apply(mon: HMONITOR, delta: i32) -> Option<u32> {
    match cached(mon) {
        Some(Backend::Ddc) => ddc(mon, delta),
        Some(Backend::Wmi) => wmi(delta),
        Some(Backend::None) => None,
        None => {
            let (r, b) = match ddc(mon, delta) {
                Some(v) => (Some(v), Backend::Ddc),
                None => match wmi(delta) {
                    Some(v) => (Some(v), Backend::Wmi),
                    None => (None, Backend::None),
                },
            };
            remember(mon, b);
            r
        }
    }
}

fn ddc(mon: HMONITOR, delta: i32) -> Option<u32> {
    ddc_with(mon, delta, BRIGHTNESS)
}

fn ddc_with(mon: HMONITOR, delta: i32, vcp: Vcp) -> Option<u32> {
    unsafe {
        let mut n = 0u32;
        GetNumberOfPhysicalMonitorsFromHMONITOR(mon, &mut n).ok()?;
        if n == 0 {
            return None;
        }
        let mut phys = vec![PHYSICAL_MONITOR::default(); n as usize];
        GetPhysicalMonitorsFromHMONITOR(mon, &mut phys).ok()?;
        let mut result = None;
        for p in &phys {
            let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
            if (vcp.get)(p.hPhysicalMonitor, &mut min, &mut cur, &mut max) == 0 || max <= min {
                continue;
            }
            // 按百分比换算到显示器自己的量程
            let range = (max - min) as f64;
            let pct = ((cur - min) as f64 / range * 100.0).round() as i32;
            let target = (pct + delta).clamp(0, 100);
            if delta != 0 {
                let raw = min + (target as f64 / 100.0 * range).round() as u32;
                if (vcp.set)(p.hPhysicalMonitor, raw) == 0 {
                    continue;
                }
            }
            result = Some(target as u32);
        }
        let _ = DestroyPhysicalMonitors(&phys);
        result
    }
}

/// 笔记本内屏：root\\WMI 的 WmiMonitorBrightness / WmiSetBrightness，进程内 COM 调用（几十毫秒）。
fn wmi(delta: i32) -> Option<u32> {
    use windows::core::BSTR;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
        EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
    };
    use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::System::Wmi::{
        IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY,
        WBEM_FLAG_RETURN_WBEM_COMPLETE,
    };
    // 调用线程是动作的临时线程；本线程已按别的模型初始化过 COM 也照样能用
    let init = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let result = (|| unsafe {
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
        let empty = BSTR::new();
        let services: IWbemServices = locator.ConnectServer(&BSTR::from("root\\WMI"), &empty, &empty, &empty, 0, &empty, None).ok()?;
        CoSetProxyBlanket(&services, RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE).ok()?;
        let first = |class: &str| -> Option<IWbemClassObject> {
            let rows = services
                .ExecQuery(&BSTR::from("WQL"), &BSTR::from(format!("SELECT * FROM {class}")), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None)
                .ok()?;
            let mut row = [None];
            let mut n = 0;
            rows.Next(5000, &mut row, &mut n).ok().ok()?;
            row[0].take().filter(|_| n == 1)
        };
        let get = |obj: &IWbemClassObject, name: &str| -> Option<VARIANT> {
            let mut v = VARIANT::default();
            obj.Get(&windows::core::HSTRING::from(name), 0, &mut v, None, None).ok()?;
            Some(v)
        };
        let current = u32::try_from(&get(&first("WmiMonitorBrightness")?, "CurrentBrightness")?).ok()? as i32;
        let target = (current + delta).clamp(0, 100);
        if delta != 0 {
            let methods = first("WmiMonitorBrightnessMethods")?;
            let path = get(&methods, "__PATH")?;
            if path.vt() != windows::Win32::System::Variant::VT_BSTR {
                return None;
            }
            let path: BSTR = (*path.Anonymous.Anonymous.Anonymous.bstrVal).clone();
            let mut class = None;
            services.GetObject(&BSTR::from("WmiMonitorBrightnessMethods"), WBEM_FLAG_RETURN_WBEM_COMPLETE, None, Some(&mut class), None).ok()?;
            let mut signature = None;
            class?.GetMethod(&windows::core::HSTRING::from("WmiSetBrightness"), 0, &mut signature, std::ptr::null_mut()).ok()?;
            let args = signature?.SpawnInstance(0).ok()?;
            args.Put(&windows::core::HSTRING::from("Timeout"), 0, &VARIANT::from(0i32), 0).ok()?;
            args.Put(&windows::core::HSTRING::from("Brightness"), 0, &VARIANT::from(target as u8), 0).ok()?;
            services
                .ExecMethod(&path, &BSTR::from("WmiSetBrightness"), WBEM_FLAG_RETURN_WBEM_COMPLETE, None, &args, None, None)
                .ok()?;
        }
        Some(target as u32)
    })();
    if init {
        unsafe { CoUninitialize() };
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
    use std::sync::Arc;

    /// 慢的调节（如 WMI）期间连续滚动：增量不丢，实际调节次数少于调用次数，最后的结果是总和（#166）。
    #[test]
    fn concurrent_adjustments_are_batched() {
        let value = Arc::new(AtomicI32::new(10));
        let calls = Arc::new(AtomicU32::new(0));
        let results: Vec<_> = (0..8)
            .map(|i| {
                let (value, calls) = (value.clone(), calls.clone());
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(i * 5));
                    batched(-1, 5, |d| {
                        calls.fetch_add(1, Ordering::SeqCst);
                        std::thread::sleep(std::time::Duration::from_millis(80));
                        Some((value.fetch_add(d, Ordering::SeqCst) + d) as u32)
                    })
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|h| h.join().unwrap())
            .collect();
        assert_eq!(value.load(Ordering::SeqCst), 50);
        assert!(calls.load(Ordering::SeqCst) <= 3, "{} 次", calls.load(Ordering::SeqCst));
        assert_eq!(results.iter().flatten().max(), Some(&50));
        assert!(results.iter().all(Option::is_some));
    }

    /// 本机 WMI 亮度的耗时（手动运行；没有内屏的机器返回 None）。
    #[test]
    #[ignore]
    fn wmi_brightness_timing() {
        for _ in 0..3 {
            let t = std::time::Instant::now();
            let v = wmi(0);
            println!("wmi(0) = {v:?}，{:?}", t.elapsed());
        }
    }
}
