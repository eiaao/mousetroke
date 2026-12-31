//! 按目标平台选择入口；Windows 命令处理保留原实现。
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod windows;
#[cfg(windows)]
fn main() { windows::main(); }

#[cfg(target_os = "macos")]
fn main() {
    // 内部静默探针先于配置、日志和 AppKit 初始化；退出码是两项权限位。
    mousetroke_mac::permissions::exit_if_probe();
    use mousetroke_core::i18n::{self, keys, t, tf};
    i18n::init_from_config(&mousetroke_core::schema::default_config_path(), &mousetroke_mac::system_langs());
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("update-relaunch") if args.len() == 5 => {
            let result = args[1].parse().ok().zip(args[2].parse().ok())
                .ok_or(mousetroke_mac::update::Error::Restart)
                .and_then(|(engine, settings)| mousetroke_mac::update::relaunch(engine, settings, std::path::Path::new(&args[3]), std::path::Path::new(&args[4])));
            std::process::exit(if result.is_ok() { 0 } else { 1 });
        }
        Some("settings") | Some("--settings") => mousetroke_settings::run(args.get(1).filter(|s| !s.starts_with("--")).map(Into::into)),
        None | Some("run") | Some("--config") if valid_mac_run_args(&args) => match mousetroke_mac::run_with_config(mac_config_arg(&args), args.iter().any(|s| s == "--updated")) {
            Ok(code) => std::process::exit(code),
            Err(error) => {
                eprintln!("{}", tf(keys::CLI_RUN_FAILED, &[("err", &error)]));
                std::process::exit(1);
            }
        },
        Some("--help") | Some("-h") => println!("{}", tf(keys::MAC_CLI_HELP, &[("version", env!("CARGO_PKG_VERSION"))])),
        _ => { eprintln!("{}", t(keys::MAC_CLI_UNSUPPORTED)); std::process::exit(2); }
    }
}

#[cfg(target_os = "macos")]
fn mac_config_arg(args: &[String]) -> Option<std::path::PathBuf> {
    args.windows(2).find(|pair| pair[0] == "--config").map(|pair| (&pair[1]).into())
}

#[cfg(target_os = "macos")]
fn valid_mac_run_args(args: &[String]) -> bool {
    let args = if args.first().is_some_and(|s| s == "run") { &args[1..] } else { args };
    // 重启助手在更新成功后附加，见 mousetroke-mac 的 update/relaunch.rs
    let args = args.strip_suffix(&["--updated".to_string()]).unwrap_or(args);
    args.is_empty() || (args.len() == 2 && args[0] == "--config" && !args[1].is_empty())
}

#[cfg(target_os = "linux")]
fn main() {
    use mousetroke_core::i18n::{self, keys, t, tf};
    use mousetroke_linux::{app, guard, setup, system};
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    // 输入守护：从标准输入取得已连接的 socket，不读配置、不写日志文件
    if args == ["lua-worker"] {
        std::process::exit(mousetroke_linux::lua::worker());
    }
    if args == ["input-guard"] {
        if let Err(e) = guard::serve_stdin() {
            eprintln!("mousetroke input-guard: {e}");
            std::process::exit(1);
        }
        return;
    }
    let default_config = mousetroke_core::schema::default_config_path();
    i18n::init_from_config(&default_config, &system::languages());
    let run = |config: std::path::PathBuf| app::run(config, &["input-guard"]);
    let forward = |command: &str| match app::forward(command, "") {
        Ok(true) => Ok(()),
        Ok(false) => Err(tf(keys::CLI_DIAG_ENGINE_RUNNING, &[("state", t(keys::CLI_DIAG_NO))])),
        Err(e) => Err(e),
    };
    let result = match args[..] {
        [] | ["run"] => run(default_config),
        ["--config", path] | ["run", "--config", path] if !path.is_empty() => std::path::absolute(path).map_err(|e| e.to_string()).and_then(run),
        ["setup"] => setup::run(),
        ["resume"] => forward("Resume"),
        ["pause"] => forward("Pause"),
        ["settings"] => forward("Settings"),
        ["quit"] => forward("Quit"),
        ["--help" | "-h"] => {
            println!("{}", tf(keys::LINUX_CLI_HELP, &[("version", env!("CARGO_PKG_VERSION"))]));
            return;
        }
        _ => {
            eprintln!("{}", tf(keys::CLI_UNKNOWN_COMMAND, &[("cmd", &args.join(" "))]));
            std::process::exit(2);
        }
    };
    if let Err(e) = result {
        eprintln!("{}", tf(keys::CLI_RUN_FAILED, &[("err", &e)]));
        std::process::exit(1);
    }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn main() {}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn relaunch_after_update_keeps_the_config_and_accepts_only_the_known_flag() {
        let args = |s: &str| s.split(' ').filter(|s| !s.is_empty()).map(String::from).collect::<Vec<_>>();
        // 重启助手实际使用的参数，见 update/relaunch.rs 的 open
        let relaunch = args("--config /tmp/c.json --updated");
        assert!(valid_mac_run_args(&relaunch));
        assert_eq!(mac_config_arg(&relaunch), Some("/tmp/c.json".into()));
        for ok in ["", "run", "--config /tmp/c.json", "run --config /tmp/c.json"] {
            assert!(valid_mac_run_args(&args(ok)), "{ok}");
        }
        for bad in ["--config", "--config --updated", "--updated --config /tmp/c.json", "--config /tmp/c.json --unknown"] {
            assert!(!valid_mac_run_args(&args(bad)), "{bad}");
        }
    }
}
