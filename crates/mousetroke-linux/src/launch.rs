//! 启动程序、打开文件与网址、运行命令。除“运行命令”外都直接传参数，不经过 shell。
use std::io;
use std::path::Path;
use std::process::{Command, Stdio};

use mousetroke_core::vars::{self, Vars};

use crate::desktop::{self, Entry};

/// 按 shell 习惯拆分参数（单双引号、反斜杠）；引号不完整时返回 None。
fn arguments(text: &str) -> Option<Vec<String>> {
    let (mut args, mut word, mut started, mut quote) = (Vec::new(), String::new(), false, None);
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match (c, quote) {
            ('\\', None | Some('"')) => {
                let next = chars.next()?;
                if quote.is_some() && !"\"\\$`".contains(next) {
                    word.push(c); // 双引号里的反斜杠只对这几个字符起转义作用
                }
                word.push(next);
                started = true;
            }
            (_, Some(q)) if q == c => quote = None,
            (_, Some(_)) => word.push(c),
            ('\'' | '"', None) => {
                quote = Some(c);
                started = true;
            }
            (_, None) if c.is_whitespace() => {
                if std::mem::take(&mut started) {
                    args.push(std::mem::take(&mut word));
                }
            }
            _ => {
                word.push(c);
                started = true;
            }
        }
    }
    if started {
        args.push(word);
    }
    quote.is_none().then_some(args)
}

/// 启动命令：`extra` 放在 `%f`、`%u` 等占位符的位置，没有占位符就放在最后。
pub fn command_line(entry: &Entry, extra: Vec<String>) -> Option<Vec<String>> {
    let mut extra = Some(extra);
    let mut out = Vec::new();
    for word in arguments(&entry.exec)? {
        match word.as_str() {
            "%f" | "%F" | "%u" | "%U" => out.extend(extra.take().into_iter().flatten()),
            "%i" if !entry.icon.is_empty() => out.extend(["--icon".to_owned(), entry.icon.clone()]),
            "%c" => out.push(entry.name.clone()),
            "%k" if !entry.path.as_os_str().is_empty() => out.push(entry.path.to_string_lossy().into_owned()),
            "%i" | "%k" | "%d" | "%D" | "%n" | "%N" | "%v" | "%m" => {}
            _ => out.push(word.replace("%%", "%")),
        }
    }
    out.extend(extra.into_iter().flatten());
    (!out.is_empty()).then_some(out)
}

/// 启动后不再管它：自成会话，Mousetroke 退出不影响；等待线程负责回收，不留僵尸进程。
fn detach(mut command: Command) -> io::Result<()> {
    use std::os::unix::process::CommandExt;
    if command.get_current_dir().is_none() {
        command.current_dir(std::env::var_os("HOME").unwrap_or_else(|| "/".into()));
    }
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // 安全：fork 之后只调用异步信号安全的函数；信号集由 sigemptyset 初始化。
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            // 主程序屏蔽了退出信号（见 app::signal_fd），不恢复的话启动的程序收不到
            let mut none: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut none);
            libc::sigprocmask(libc::SIG_SETMASK, &none, std::ptr::null_mut());
            Ok(())
        })
    };
    let mut child = command.spawn()?;
    std::thread::spawn(move || {
        if let Ok(status) = child.wait() {
            if !status.success() {
                crate::log!("启动的进程以 {status} 结束");
            }
        }
    });
    Ok(())
}

/// 运行系统工具并取得输出；失败时返回它的错误说明。
pub fn output(tool: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(tool).args(args).stdin(Stdio::null()).output().map_err(|e| format!("{tool}: {e}"))?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
    if out.status.success() { Ok(text(&out.stdout)) } else { Err(format!("{tool}: {}", text(&out.stderr))) }
}

/// 启动程序。`program` 是程序标识（.desktop 文件名）、.desktop 路径、可执行文件路径或 PATH 里的名称。
/// 参数先拆分再代入变量，变量里的空格和引号不会多拆出参数。
pub fn program(program: &str, args: &str, vars: &Vars) -> io::Result<()> {
    let args = arguments(args).ok_or_else(|| invalid("unbalanced quotes in arguments"))?;
    start(program, args.iter().map(|a| vars::expand(a, vars)).collect())
}

fn invalid(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, what.to_owned())
}

fn start(program: &str, args: Vec<String>) -> io::Result<()> {
    let entry = match program.strip_suffix(".desktop") {
        Some(id) if program.starts_with('/') => std::fs::read(program).ok().and_then(|t| desktop::parse(id, &String::from_utf8_lossy(&t), &[]))
            .map(|e| desktop::Entry { path: program.into(), ..e }),
        Some(_) => desktop::find(desktop::identity(program)),
        None if program.contains('/') => None,
        None => desktop::find(program),
    };
    let Some(entry) = entry.filter(|e| !e.exec.is_empty()) else {
        return run(Path::new(program), args);
    };
    let mut line = command_line(&entry, args).ok_or_else(|| invalid("invalid Exec line"))?;
    if entry.terminal {
        line.splice(0..0, ["konsole".to_owned(), "-e".to_owned()]);
    }
    let mut command = Command::new(&line[0]);
    command.args(&line[1..]);
    if let Some(directory) = entry.directory.filter(|d| Path::new(d).is_dir()) {
        command.current_dir(directory);
    }
    detach(command)
}

/// 运行可执行文件，不解析也不替换参数。
pub fn run(program: &Path, args: impl IntoIterator<Item = impl AsRef<std::ffi::OsStr>>) -> io::Result<()> {
    let mut command = Command::new(program);
    command.args(args);
    detach(command)
}

/// 用默认程序打开绝对路径。
pub fn open_path(path: &Path) -> io::Result<()> {
    if !path.is_absolute() {
        return Err(invalid("path is not absolute"));
    }
    run(Path::new("xdg-open"), [path])
}

/// 打开网址；没有协议的文字不交给系统（可能被当成文件或选项）。
pub fn open_url(url: &str, browser: Option<&str>) -> io::Result<()> {
    let scheme = url.split_once(':').map_or("", |(s, _)| s);
    if !scheme.starts_with(|c: char| c.is_ascii_alphabetic()) || !scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) {
        return Err(invalid("not a URL"));
    }
    match browser.filter(|b| !b.is_empty()) {
        Some(browser) => start(browser, vec![url.into()]),
        None => run(Path::new("xdg-open"), [url]),
    }
}

/// 运行命令。变量经环境变量传入，选中的文字里有引号、`$(…)` 也不会被当成命令执行。
pub fn shell(script: &str, vars: &Vars) -> io::Result<()> {
    let mut command = Command::new("bash");
    command.arg("-c").arg(reference_variables(script, vars)).envs(vars);
    detach(command)
}

/// `%MS_X%` 换成对环境变量的引用，按所在的引号补齐，使结果总是一个整体。`"$(…)"` 里面的引号另算。
fn reference_variables(script: &str, vars: &Vars) -> String {
    let mut out = String::with_capacity(script.len());
    let (mut rest, mut quote, mut outer) = (script, None, Vec::new());
    while let Some(c) = rest.chars().next() {
        if c == '%' {
            if let Some((name, after)) = rest[1..].split_once('%').filter(|(n, _)| vars.contains_key(*n)) {
                out += &match quote {
                    None => format!("\"${{{name}}}\""),
                    Some('"') => format!("${{{name}}}"),
                    Some(_) => format!("'\"${{{name}}}\"'"),
                };
                rest = after;
                continue;
            }
        }
        let mut length = c.len_utf8();
        match (c, quote) {
            // 注释原样保留，里面的引号不算
            ('#', None) if out.is_empty() || out.ends_with(|p: char| p.is_whitespace() || ";&|()".contains(p)) => {
                length = rest.find('\n').unwrap_or(rest.len());
            }
            ('\\', None | Some('"')) => length += rest[1..].chars().next().map_or(0, char::len_utf8),
            ('\'' | '"', None) => quote = Some(c),
            (_, Some(q)) if q == c => quote = None,
            ('$', None | Some('"')) if rest.starts_with("$(") => {
                outer.push(quote.take());
                length = 2;
            }
            ('(', None) => outer.push(None),
            (')', None) => quote = outer.pop().flatten(),
            _ => {}
        }
        out.push_str(&rest[..length]);
        rest = &rest[length..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exec_lines_keep_quoted_paths_and_place_arguments() {
        let entry = |exec: &str| Entry { exec: exec.into(), name: "N".into(), ..Default::default() };
        let line = |exec: &str, extra: &[&str]| command_line(&entry(exec), extra.iter().map(|s| s.to_string()).collect()).unwrap();
        assert_eq!(line("\"/opt/a b/run\" --new %U -x", &["https://a.b/?q='"]), ["/opt/a b/run", "--new", "https://a.b/?q='", "-x"]);
        assert_eq!(line("run --title %c %i 100%%", &["f"]), ["run", "--title", "N", "100%", "f"]);
        assert_eq!(arguments(r#"'it'\''s' "a \"b\"" "" c\ d"#).unwrap(), ["it's", "a \"b\"", "", "c d"]);
        assert_eq!(arguments(r#""\d+" \d"#).unwrap(), [r"\d+", "d"]);
        assert!(arguments("'open").is_none() && arguments("a\\").is_none());
    }

    /// 真的交给 bash 跑：选中的文字无论写在哪种引号里，都原样到达、不被执行。
    #[test]
    fn shell_variables_are_never_executed() {
        let hostile = "$(echo x) `echo y` '; echo z; \" \\ 中文\n2";
        let vars: Vars = [("MS_T".to_string(), hostile.to_string())].into_iter().collect();
        for script in ["printf %s %MS_T%", "printf %s \"%MS_T%\"", "printf %s '%MS_T%'", "printf %s \\\"%MS_T%\\\"", "printf '%s' a%MS_T%b", "printf %s \"$(printf '%s' %MS_T%)\"", "# don't\nprintf %s \"%MS_T%\""] {
            let out = Command::new("bash").arg("-c").arg(reference_variables(script, &vars)).envs(&vars).output().unwrap();
            assert!(String::from_utf8_lossy(&out.stdout).contains(hostile), "{script}: {out:?}");
        }
        assert_eq!(reference_variables("echo %MS_OTHER% 100%", &vars), "echo %MS_OTHER% 100%");
    }

    #[test]
    fn only_urls_reach_the_system() {
        for bad in ["--help", "/etc/passwd", "foo%20bar", "", ":x", "1a:b"] {
            assert!(open_url(bad, None).is_err(), "{bad}");
        }
        assert!(open_path(Path::new("-x")).is_err());
    }
}
