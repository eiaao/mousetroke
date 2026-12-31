#![cfg(target_os = "macos")]
//! 最低支持 macOS 11，比它新的框架只能弱链接：强链接时系统找不到框架，程序启动就失败。

#[test]
fn frameworks_newer_than_macos_11_are_weakly_linked() {
    let output = std::process::Command::new("otool").args(["-l", env!("CARGO_BIN_EXE_mousetroke")]).output().unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    let kinds: Vec<_> = text
        .split("Load command ")
        .filter(|command| command.contains("/ScreenCaptureKit.framework/"))
        .map(|command| command.lines().find_map(|line| line.trim().strip_prefix("cmd ")).unwrap())
        .collect();
    assert_eq!(kinds, ["LC_LOAD_WEAK_DYLIB"]);
}
