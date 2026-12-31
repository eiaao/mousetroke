//! 系统主音量、程序自己的音量（音量合成器）和麦克风音量（Core Audio）。

use std::time::{Duration, Instant};

use mousetroke_core::i18n::{keys, t, tf};
use mousetroke_core::presets::native::LevelChange;
use windows::core::Interface;
use windows::Win32::Foundation::S_OK;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, AudioSessionStateExpired, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};

use crate::engine::push_toast;
use crate::targeting::Target;

/// 在动作的临时线程上初始化 COM 后执行；本线程已按别的模型初始化过 COM 也照样能用。
fn with_com<T>(f: impl FnOnce() -> windows::core::Result<T>) -> windows::core::Result<T> {
    let init = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let result = f();
    if init {
        unsafe { CoUninitialize() };
    }
    result
}

fn devices() -> windows::core::Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER) }
}

fn percent(scalar: f32) -> u8 {
    (scalar * 100.0).round().clamp(0.0, 100.0) as u8
}

/// 把默认播放设备的主音量设为 `level`%（0..=100）。
pub(crate) fn set_master(level: u8) -> Result<(), String> {
    with_com(|| unsafe {
        let device = devices()?.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
        volume.SetMasterVolumeLevelScalar(f32::from(level.min(100)) / 100.0, std::ptr::null())
    })
    .map_err(|e| format!("Set volume failed: {e}"))
}

/// 音量键异步生效：最后一次按键之后再读这么久。
const VOLUME_SETTLE: Duration = Duration::from_millis(240);
/// 正在读音量的线程读到什么时候为止；None = 没有线程在读。
static READING: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);

/// 发出音量键，再把生效后的主音量交给手势提示（#315，在动作的临时线程上调用）。
/// 连续调时只有一个线程在读，其余的发完键只把它的截止时间往后推；它刚好读完退出了就接着读。
pub(crate) fn report_after(press: impl FnOnce()) {
    let reading = || READING.lock().unwrap_or_else(|e| e.into_inner());
    let result = with_com(|| unsafe {
        let open = || -> windows::core::Result<(IAudioEndpointVolume, u8)> {
            let volume: IAudioEndpointVolume = devices()?.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
            let level = percent(volume.GetMasterVolumeLevelScalar()?);
            Ok((volume, level))
        };
        let idle = reading().is_none();
        let opened = idle.then(open);
        press(); // 读不到音量也照常调
        // 发完键才算期限；登记和读的线程退出用同一把锁，不会都以为对方在读
        if reading().replace(Instant::now() + VOLUME_SETTLE).is_some() {
            return Ok(());
        }
        let (volume, mut level) = opened.unwrap_or_else(open)?;
        for round in 1.. {
            std::thread::sleep(Duration::from_millis(15));
            let now = percent(volume.GetMasterVolumeLevelScalar()?);
            let mut until = reading();
            let done = until.is_none_or(|t| Instant::now() >= t);
            // 已经到头时再按也不会变，不必等到最后才报
            if done || now != level || (round == 3 && matches!(now, 0 | 100)) {
                level = now;
                crate::tray::post_volume(Some(level));
            }
            if done {
                *until = None;
                break;
            }
        }
        Ok(())
    });
    if let Err(e) = result {
        *reading() = None;
        crate::tray::post_volume(None);
        crate::log!("读取系统音量失败，提示不显示音量: {e}");
    }
}

/// 读改写音量的动作一个接一个来：滚轮连发时每个动作各开一个线程，同时读到旧值会少调一格。
static ADJUSTING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// 找不到设备（HRESULT_FROM_WIN32(ERROR_NOT_FOUND)）：没有可用的录音设备。
const NOT_FOUND: windows::core::HRESULT = windows::core::HRESULT(0x8007_0490_u32 as i32);

/// 默认录音设备：增减、设定音量，或切换系统的麦克风静音（不改音量）。
pub(crate) fn mic(change: LevelChange) -> Result<(), String> {
    let _turn = ADJUSTING.lock().unwrap_or_else(|e| e.into_inner());
    // 只有取默认录音设备时的“找不到”才算没有麦克风；之后的调用出错照常报失败
    let result = with_com(|| unsafe {
        let device = match devices()?.GetDefaultAudioEndpoint(eCapture, eConsole) {
            Ok(device) => device,
            Err(e) if e.code() == NOT_FOUND => return Ok(None),
            Err(e) => return Err(e),
        };
        let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
        if let LevelChange::ToggleMute { .. } = change {
            let mute = !volume.GetMute()?.as_bool();
            volume.SetMute(mute, std::ptr::null())?;
            return Ok(Some(t(if mute { keys::OVERLAY_MIC_MUTED } else { keys::OVERLAY_MIC_UNMUTED }).to_string()));
        }
        let level = change.level_from(percent(volume.GetMasterVolumeLevelScalar()?));
        volume.SetMasterVolumeLevelScalar(f32::from(level) / 100.0, std::ptr::null())?;
        Ok(Some(tf(keys::OVERLAY_MIC_VOLUME, &[("value", &level.to_string())])))
    });
    match result {
        Ok(Some(msg)) => {
            push_toast(msg, 900);
            Ok(())
        }
        Ok(None) => {
            // 没有录音设备：只给友好提示，不当执行失败报出技术错误
            crate::log!("麦克风音量：没有默认录音设备");
            push_toast(t(keys::OVERLAY_MIC_UNAVAILABLE).into(), 1500);
            Ok(())
        }
        Err(e) => Err(format!("Microphone volume failed: {e}")),
    }
}

fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_lowercase()
}

/// 程序自己的音量：`app` 为空时调手势作用的程序。按 exe 文件名匹配所有播放设备上的会话
/// （浏览器的声音常来自子进程，按进程号对不上）。
pub(crate) fn app(app: Option<&str>, change: LevelChange, target: Option<&Target>) -> Result<(), String> {
    let Some(exe) = app.map(str::to_string).or_else(|| target.filter(|t| !t.is_desktop).and_then(|t| t.exe.clone())) else {
        push_toast(t(keys::OVERLAY_APP_MISSING).into(), 1500);
        return Ok(());
    };
    let name = file_name(&exe);
    let _turn = ADJUSTING.lock().unwrap_or_else(|e| e.into_inner());
    // COM 对象只在同一次初始化里用
    let msg = with_com(|| unsafe {
        let sessions = sessions_of(&name)?;
        let label = display_name(sessions.first().map(|(path, _)| path.as_str()).unwrap_or(&exe));
        let Some((_, first)) = sessions.first() else {
            return Ok(Err(tf(keys::OVERLAY_APP_SILENT, &[("app", &label)])));
        };
        if let LevelChange::ToggleMute { .. } = change {
            let mute = !first.GetMute()?.as_bool();
            for (_, v) in &sessions {
                v.SetMute(mute, std::ptr::null())?;
            }
            return Ok(Ok(tf(if mute { keys::OVERLAY_APP_MUTED } else { keys::OVERLAY_APP_UNMUTED }, &[("app", &label)])));
        }
        // 增减按各会话自己的音量算（同一程序的会话可能各不相同），提示第一个的结果
        let mut shown = None;
        for (_, v) in &sessions {
            let level = change.level_from(percent(v.GetMasterVolume()?));
            v.SetMasterVolume(f32::from(level) / 100.0, std::ptr::null())?;
            shown.get_or_insert(level);
        }
        let level = shown.unwrap_or_default();
        Ok(Ok(tf(keys::OVERLAY_APP_VOLUME, &[("app", &label), ("value", &level.to_string())])))
    })
    .map_err(|e| format!("App volume failed: {e}"))?;
    match msg {
        Ok(msg) => push_toast(msg, 900),
        Err(silent) => push_toast(silent, 1500),
    }
    Ok(())
}

/// 文件名为 `name`（小写）的程序在各播放设备上的会话：(exe 路径, 音量控制)。
fn sessions_of(name: &str) -> windows::core::Result<Vec<(String, ISimpleAudioVolume)>> {
    let mut found = Vec::new();
    unsafe {
        let list = devices()?.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for i in 0..list.GetCount()? {
            let manager: IAudioSessionManager2 = list.Item(i)?.Activate(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            for j in 0..sessions.GetCount()? {
                let Ok(control) = sessions.GetSession(j).and_then(|c| c.cast::<IAudioSessionControl2>()) else { continue };
                if control.IsSystemSoundsSession() == S_OK || control.GetState().is_ok_and(|s| s == AudioSessionStateExpired) {
                    continue;
                }
                let Ok(pid) = control.GetProcessId() else { continue };
                let Some(path) = crate::targeting::exe_of(pid) else { continue };
                if file_name(&path) == name {
                    if let Ok(volume) = control.cast::<ISimpleAudioVolume>() {
                        found.push((path, volume));
                    }
                }
            }
        }
    }
    Ok(found)
}

/// 程序名：版本信息里的文件说明（如“Google Chrome”），取不到用文件名。
fn display_name(exe: &str) -> String {
    let path: Vec<u16> = exe.encode_utf16().chain([0]).collect();
    unsafe { crate::panel::file_description(&path) }.unwrap_or_else(|| {
        let name = exe.rsplit(['\\', '/']).next().unwrap_or(exe);
        name.strip_suffix(".exe").or_else(|| name.strip_suffix(".EXE")).unwrap_or(name).to_string()
    })
}
