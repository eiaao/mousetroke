//! 系统主音量（Core Audio）。

use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};

/// 把默认播放设备的主音量设为 `level`%（0..=100）。
pub(crate) fn set_master(level: u8) -> Result<(), String> {
    // 调用线程是动作的临时线程；本线程已按别的模型初始化过 COM 也照样能用
    let init = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let result = unsafe {
        (|| -> windows::core::Result<()> {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
            let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            volume.SetMasterVolumeLevelScalar(f32::from(level.min(100)) / 100.0, std::ptr::null())
        })()
    };
    if init {
        unsafe { CoUninitialize() };
    }
    result.map_err(|e| format!("Set volume failed: {e}"))
}
