//! 下载与验证先完成，最后才切换 bundle；失败清理仅针对本次创建的文件。
use super::{fetch_release, http, sha256::sha256, switching, Error, Progress, Release, Source, CAP};
use crate::update_helpers::{
    absent, architectures, bundle_root, Identity, UpdatePaths, BUNDLE_ID, PAYLOAD,
};
use mousetroke_core::update::{checksum_for, version, with_fallback};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub(super) fn run(command: &mut Command, error: Error) -> Result<std::process::Output, Error> {
    let output = command.stdin(Stdio::null()).output().map_err(|_| error)?;
    if !output.status.success() {
        crate::log!(
            "更新命令失败：{:?}，{}",
            command.get_program(),
            String::from_utf8_lossy(&output.stderr).trim()
        );
        return Err(error);
    }
    Ok(output)
}

pub(super) fn trash(path: &Path) -> Result<PathBuf, Error> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    crate::log!("更新副本移到废纸篓：{}", path.display());
    let url = NSURL::fileURLWithPath(&NSString::from_str(path.to_str().ok_or(Error::Replace)?));
    let mut result = None;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, Some(&mut result))
        .map_err(|error| {
            crate::log!("移到废纸篓失败：{}", error.localizedDescription());
            Error::Replace
        })?;
    result
        .and_then(|url| url.path())
        .map(|s| PathBuf::from(s.to_string()))
        .ok_or(Error::Replace)
}

struct Staging(PathBuf);
impl Drop for Staging {
    fn drop(&mut self) {
        if std::fs::symlink_metadata(&self.0).is_ok() {
            // 下载或验证开始前仅预留了空目录，可直接释放；已有应用内容则只能移到废纸篓。
            if std::fs::remove_dir(&self.0).is_ok() {
                return;
            }
            if let Err(error) = trash(&self.0) {
                crate::log!("清理更新暂存副本失败，保留原位置：{error:?}");
            }
        }
    }
}

struct Workspace(PathBuf);
impl Workspace {
    fn new() -> Result<Self, Error> {
        use std::os::unix::fs::DirBuilderExt;
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| Error::Replace)?
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("mousetroke-update-{}-{nonce}", std::process::id()));
        // create + 0700 保证不会复用其他进程准备的目录或符号链接。
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .map_err(|_| Error::NotWritable)?;
        let workspace = Self(path);
        std::fs::create_dir(workspace.0.join("mounts")).map_err(|_| Error::Replace)?;
        Ok(workspace)
    }

    fn detach(&self) -> Result<(), Error> {
        let entries = match std::fs::read_dir(self.0.join("mounts")) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(_) => return Err(Error::Replace),
        };
        let mut failed = false;
        for entry in entries {
            let entry = entry.map_err(|_| Error::Replace)?;
            if !entry.file_type().map_err(|_| Error::Replace)?.is_dir() {
                continue;
            }
            let mount = entry.path();
            crate::log!("卸载更新镜像：{}", mount.display());
            if run(
                Command::new("/usr/bin/hdiutil").arg("detach").arg(&mount),
                Error::Replace,
            )
            .is_err()
                && run(
                    Command::new("/usr/bin/hdiutil")
                        .args(["detach", "-force"])
                        .arg(&mount),
                    Error::Replace,
                )
                .is_err()
            {
                failed = true;
            } else {
                // hdiutil 通常会删除随机挂载点；只尝试移除空目录。
                let _ = std::fs::remove_dir(&mount);
            }
        }
        if failed {
            Err(Error::Replace)
        } else {
            Ok(())
        }
    }

    fn mount(&self, image: &Path) -> Result<PathBuf, Error> {
        crate::log!("只读挂载更新镜像");
        // 守卫在 attach 前已经存在，即使 attach 部分成功后报错也会卸载。
        run(
            Command::new("/usr/bin/hdiutil")
                .args([
                    "attach",
                    "-nobrowse",
                    "-readonly",
                    "-noautoopen",
                    "-mountrandom",
                ])
                .arg(self.0.join("mounts"))
                .arg(image),
            Error::Replace,
        )?;
        let mut bundles = Vec::new();
        for entry in std::fs::read_dir(self.0.join("mounts")).map_err(|_| Error::Replace)? {
            let path = entry
                .map_err(|_| Error::Replace)?
                .path()
                .join("Mousetroke.app");
            if std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir()) {
                bundles.push(path);
            }
        }
        if bundles.len() != 1 {
            return Err(Error::Signature);
        }
        Ok(bundles.remove(0))
    }
}
impl Drop for Workspace {
    fn drop(&mut self) {
        if self.detach().is_ok() {
            // 只删除由本守卫独占创建的临时目录，绝不递归删除用户的 app。
            if let Err(error) = std::fs::remove_dir_all(&self.0) {
                crate::log!("清理更新临时文件失败：{error}");
            }
        } else {
            crate::log!(
                "镜像仍被占用，保留临时目录避免误删挂载内容：{}",
                self.0.display()
            );
        }
    }
}

fn plist(bundle: &Path, key: &str) -> Result<String, Error> {
    let output = run(
        Command::new("/usr/libexec/PlistBuddy")
            .args(["-c", &format!("Print :{key}")])
            .arg(bundle.join("Contents/Info.plist")),
        Error::Signature,
    )?;
    String::from_utf8(output.stdout)
        .map(|s| s.trim_end_matches(['\r', '\n']).into())
        .map_err(|_| Error::Signature)
}

/// 核实签名并返回身份：全部架构严格验签，每个架构声明同一身份，且实际证书满足该身份的固定要求。
pub(crate) fn identity(bundle: &Path) -> Result<Identity, Error> {
    let codesign = |args: &[&str]| {
        let output = run(
            Command::new("/usr/bin/codesign").args(args).arg(bundle),
            Error::Signature,
        )?;
        // codesign 把要求写到标准输出，其余信息写到标准错误
        Ok(format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ))
    };
    codesign(&["--verify", "--deep", "--strict", "--all-architectures"])?;
    let description = codesign(&["-dv"])?;
    let mut declared = architectures(&description)?
        .into_iter()
        .map(|architecture| Identity::declared(&codesign(&["-d", "-r-", "--architecture", architecture])?));
    let identity = declared.next().ok_or(Error::Signature)??;
    for other in declared {
        if other? != identity {
            return Err(Error::Signature);
        }
    }
    codesign(&["-v", "--all-architectures", &format!("-R={}", identity.requirement())])?;
    Ok(identity)
}

/// 验证更新包，返回它的签名身份；`current` 是当前应用的身份。
fn validate(bundle: &Path, latest: &str, current: &Identity) -> Result<Identity, Error> {
    crate::log!("验证更新包标识、版本与签名：{}", bundle.display());
    if plist(bundle, "CFBundleIdentifier")? != BUNDLE_ID
        || plist(bundle, "CFBundleShortVersionString")? != latest
        || plist(bundle, "CFBundleExecutable")? != "mousetroke"
        || !std::fs::symlink_metadata(bundle.join("Contents/MacOS/mousetroke"))
            .is_ok_and(|m| m.is_file())
    {
        return Err(Error::Signature);
    }
    let target = identity(bundle)?;
    if !current.accepts(&target) {
        crate::log!("更新包的签名身份不能接替当前应用：{current:?} → {target:?}");
        return Err(Error::Signature);
    }
    Ok(target)
}

/// 验证挂载的包并复制到暂存位置；复制后重新验证，两次必须是同一身份。
fn stage(
    mounted: &Path,
    staging: &Path,
    latest: &str,
    current: &Identity,
    progress: &dyn Fn(Progress),
) -> Result<(), Error> {
    let target = validate(mounted, latest, current)?;
    progress(Progress::Installing);
    crate::log!("复制到同目录更新暂存包");
    run(
        Command::new("/usr/bin/ditto").arg(mounted).arg(staging),
        Error::Replace,
    )?;
    strip_quarantine(staging)?;
    if validate(staging, latest, current)? != target {
        return Err(Error::Signature);
    }
    crate::log!("签名身份：{current:?} → {target:?}");
    Ok(())
}

fn strip_quarantine(staging: &Path) -> Result<(), Error> {
    let query = || {
        run(
            Command::new("/usr/bin/xattr").arg("-r").arg(staging),
            Error::Replace,
        )
    };
    if String::from_utf8_lossy(&query()?.stdout).contains("com.apple.quarantine") {
        run(
            Command::new("/usr/bin/xattr")
                .args(["-dr", "com.apple.quarantine"])
                .arg(staging),
            Error::Replace,
        )?;
        if String::from_utf8_lossy(&query()?.stdout).contains("com.apple.quarantine") {
            return Err(Error::Replace);
        }
    }
    crate::log!("更新暂存包已确认无 quarantine");
    Ok(())
}

fn engine_pid(bundle: &Path) -> Result<u32, Error> {
    if !crate::instance::engine_running() {
        return Ok(0);
    }
    let (pid, _) = crate::instance::input_state().ok_or(Error::Restart)?;
    let engine =
        objc2_app_kit::NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32)
            .ok_or(Error::Restart)?;
    let path = engine
        .bundleURL()
        .and_then(|url| url.path())
        .ok_or(Error::Restart)?;
    if Path::new(&path.to_string())
        .canonicalize()
        .map_err(|_| Error::Restart)?
        != bundle
    {
        return Err(Error::Restart);
    }
    Ok(pid)
}

static INSTALL: Mutex<()> = Mutex::new(());
static CANCEL: http::Cancel = http::Cancel::new();

/// 界面刷新下载进度的最短间隔。
const PROGRESS_EVERY: Duration = Duration::from_millis(200);

/// 取消连接或下载，并等安装流程清理完再返回；已经开始校验或安装时只等它做完。
/// 没有在更新时立即返回。
pub fn cancel() {
    CANCEL.request();
    drop(INSTALL.lock().unwrap_or_else(|e| e.into_inner()));
    CANCEL.reset();
}

/// 预留暂存目录。调用方已持有更新锁，此时还在的暂存副本只可能是上次更新中途退出留下的，先清掉；
/// 旧版备份不动，仍按忙处理。
fn reserve(paths: &UpdatePaths) -> Result<Staging, Error> {
    absent(&paths.old)?;
    drop(Staging(paths.staging.clone()));
    absent(&paths.staging)?;
    // 实际创建目录探测写权限；失败时 UI 显示不可写并提供手动下载。
    std::fs::create_dir(&paths.staging).map_err(|_| Error::NotWritable)?;
    Ok(Staging(paths.staging.clone()))
}

/// 下载安装文件并上报进度，返回前进入校验阶段。校验阶段起不能取消，之前收到的取消都要在这里生效。
fn download_payload(source: &Source, release: &Release, cancel: &http::Cancel, progress: &dyn Fn(Progress)) -> Result<Vec<u8>, Error> {
    // 实际比声明的大时，声明不可信，不再显示总大小。
    let downloading = |received: u64| progress(Progress::Downloading { received, total: release.size.filter(|&size| received <= size), mirror: source.mirror });
    let reported = Cell::new(Instant::now());
    downloading(0);
    let data = http::download(source, &release.exe, 64 * 1024 * 1024, cancel, &|received| {
        if reported.get().elapsed() >= PROGRESS_EVERY {
            reported.set(Instant::now());
            downloading(received);
        }
    })?;
    downloading(data.len() as u64);
    cancel.check()?;
    progress(Progress::Verifying);
    Ok(data)
}

/// 设置进程的阻塞工作线程调用；只从当前可执行文件解析安装位置，不接受 WebView 路径或 URL。
/// `progress` 在各阶段开始时调用，下载期间按 PROGRESS_EVERY 限频。
pub fn install(config: &Path, progress: &dyn Fn(Progress)) -> Result<(), Error> {
    let _ = crate::log::init();
    let _guard = INSTALL.try_lock().map_err(|_| Error::Busy)?;
    let result = objc2::rc::autoreleasepool(|_| {
        let lock_path = crate::default_config_path();
        let _lock = crate::instance::acquire_named(
            lock_path.parent().ok_or(Error::NotWritable)?,
            "update.lock",
        )
        .map_err(|_| Error::NotWritable)?
        .ok_or(Error::Busy)?;
        let exe = std::env::current_exe().map_err(|_| Error::NotWritable)?;
        // 原路径和真实路径都检查，不能通过链接绕过挂载卷或 AppTranslocation 限制。
        if crate::first_run::needs_install(&exe) {
            return Err(Error::NotWritable);
        }
        let exe = exe.canonicalize().map_err(|_| Error::NotWritable)?;
        if crate::first_run::needs_install(&exe) {
            return Err(Error::NotWritable);
        }
        let paths = UpdatePaths::new(bundle_root(&exe)?)?;
        crate::log!("开始应用内更新：{}", paths.bundle.display());
        let pid = engine_pid(&paths.bundle)?;
        let _staging = reserve(&paths)?;
        // 获取发布信息和下载作为一个整体：GitHub 任一步连不上，整个流程改走镜像
        let (release, current, workspace, data) = with_fallback(switching, |source: &Source| {
            progress(Progress::Connecting { mirror: source.mirror });
            crate::log!("重新获取最新发布信息");
            let release = fetch_release(source, &CANCEL)?;
            if version(&release.latest) <= version(env!("CARGO_PKG_VERSION")) {
                return Err(Error::Current);
            }
            crate::log!("核实当前应用的签名身份");
            let current = identity(&paths.bundle)?;
            let workspace = Workspace::new()?;
            crate::log!("下载更新校验清单");
            let sums = http::get(source, &release.sums, false, CAP, &CANCEL)?;
            let expected = checksum_for(
                std::str::from_utf8(&sums).map_err(|_| Error::Checksum)?,
                PAYLOAD,
            )?;
            crate::log!("下载更新镜像，上限 64 MiB");
            let data = download_payload(source, &release, &CANCEL, progress)?;
            if sha256(&data)? != expected {
                return Err(Error::Checksum);
            }
            crate::log!("更新 SHA-256 校验成功：{}，来源 {}", release.latest, if source.mirror { mousetroke_core::update::MIRROR_HOST } else { "GitHub" });
            Ok((release, current, workspace, data))
        })?;
        let image = workspace.0.join(PAYLOAD);
        std::fs::write(&image, data).map_err(|_| Error::NotWritable)?;
        let mounted = workspace.mount(&image)?;
        stage(&mounted, &paths.staging, &release.latest, &current, progress)?;
        workspace.detach()?;
        // 复制期间引擎可能已退出或换了实例；不同 PID 时停止本次交接。
        if engine_pid(&paths.bundle)? != pid {
            return Err(Error::Restart);
        }
        progress(Progress::Restarting);
        crate::log!("切换新旧应用包");
        paths.swap()?;
        let handoff = start_helper(&paths, pid, config, &workspace.0.join("ready"));
        if let Err(error) = handoff {
            crate::log!("更新交接失败，恢复旧应用包：{error:?}");
            paths.rollback()?;
            return Err(error);
        }
        crate::log!("更新替换成功，等待设置进程退出后重启：{}", release.latest);
        Ok(())
    });
    if let Err(error) = result {
        crate::log!("安装更新失败：{error:?}");
    }
    result
}

fn start_helper(
    paths: &UpdatePaths,
    engine: u32,
    config: &Path,
    ready: &Path,
) -> Result<(), Error> {
    use std::os::unix::process::CommandExt;
    let mut child = Command::new(paths.bundle.join("Contents/MacOS/mousetroke"))
        .arg("update-relaunch")
        .arg(engine.to_string())
        .arg(std::process::id().to_string())
        .arg(config)
        .arg(ready)
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Error::Restart)?;
    let handoff = (|| {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if std::fs::read_to_string(ready).is_ok_and(|s| s == child.id().to_string()) {
                break;
            }
            if child.try_wait().map_err(|_| Error::Restart)?.is_some() || Instant::now() >= deadline
            {
                return Err(Error::Restart);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        crate::log!("更新重启助手已就绪：{}", child.id());
        if engine != 0 {
            crate::instance::request_quit(engine).map_err(|_| Error::Restart)?;
        }
        Ok(())
    })();
    if handoff.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    handoff
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leftover_staging_from_an_interrupted_update_does_not_block_the_next_one() {
        let dir = std::env::temp_dir().join(format!("mousetroke-reserve-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let paths = UpdatePaths::new(&dir.join("Mousetroke.app")).unwrap();
        // 进程在下载途中退出：暂存目录留着，守卫没有执行
        std::fs::create_dir(&paths.staging).unwrap();
        let staging = reserve(&paths).unwrap();
        assert!(paths.staging.is_dir());
        drop(staging);
        assert!(!paths.staging.exists());
        // 旧版备份不是我们能判断的残留：保持原样并报忙
        std::fs::create_dir(&paths.old).unwrap();
        assert!(matches!(reserve(&paths), Err(Error::Busy)));
        assert!(paths.old.is_dir());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn cancel_after_the_last_byte_still_stops_before_verification() {
        use std::io::Write;
        for cancel_at_end in [false, true] {
            let source = http::tests::serve(vec![Box::new(|s| s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\ndata").unwrap())]);
            let release = Release {
                latest: "999.0.0".into(),
                notes_url: String::new(),
                body: String::new(),
                exe: format!("{}/Mousetroke.dmg", source.local.as_ref().unwrap()),
                size: Some(4),
                sums: String::new(),
            };
            let cancel = http::Cancel::new();
            let phases = std::cell::RefCell::new(Vec::new());
            let result = download_payload(&source, &release, &cancel, &|p| {
                // 下载已结束、界面还显示着取消按钮的那一刻
                if cancel_at_end && matches!(p, Progress::Downloading { received: 4, .. }) {
                    cancel.request();
                }
                phases.borrow_mut().push(p);
            });
            let verifying = phases.borrow().contains(&Progress::Verifying);
            assert_eq!((result, verifying), if cancel_at_end { (Err(Error::Cancelled), false) } else { (Ok(b"data".to_vec()), true) });
        }
    }

    const LATEST: &str = "999.0.0";

    fn tool(program: &str, args: &[&str]) {
        let output = Command::new(program).args(args).output().unwrap();
        assert!(output.status.success(), "{program} {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    }

    /// 用真实 codesign 签出的双架构小应用；测试结束时整个目录删掉。
    struct Fixtures(PathBuf);
    impl Fixtures {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("mousetroke-{name}-{}", std::process::id()));
            std::fs::create_dir(&dir).unwrap();
            let source = dir.join("main.c");
            std::fs::write(&source, "int main(void) { return 0; }").unwrap();
            tool("/usr/bin/clang", &["-arch", "arm64", "-arch", "x86_64", source.to_str().unwrap(), "-o", dir.join("binary").to_str().unwrap()]);
            Self(dir)
        }

        /// `requirement` 为 None 时由 codesign 生成默认要求。
        fn sign(&self, name: &str, certificate: &str, identifier: &str, requirement: Option<&str>) -> PathBuf {
            let bundle = self.0.join(name);
            std::fs::create_dir_all(bundle.join("Contents/MacOS")).unwrap();
            std::fs::copy(self.0.join("binary"), bundle.join("Contents/MacOS/mousetroke")).unwrap();
            let plist = include_str!("../../../../scripts/mac/Info.plist.in").replace("@VERSION@", LATEST);
            std::fs::write(bundle.join("Contents/Info.plist"), plist).unwrap();
            let requirement = requirement.map(|r| format!("-r=designated => {r}"));
            let mut args = vec!["--force", "--timestamp=none", "--identifier", identifier, "--sign", certificate];
            args.extend(requirement.as_deref());
            args.push(bundle.to_str().unwrap());
            tool("/usr/bin/codesign", &args);
            bundle
        }

        /// 各取一个架构拼成的包：两片各自签名有效，身份或声明不同。
        fn mix(&self, name: &str, first: &Path, second: &Path) -> PathBuf {
            let bundle = self.0.join(name);
            tool("/usr/bin/ditto", &[first.to_str().unwrap(), bundle.to_str().unwrap()]);
            let binary = |bundle: &Path| bundle.join("Contents/MacOS/mousetroke").to_str().unwrap().to_string();
            let slices: Vec<_> = [(first, "arm64"), (second, "x86_64")]
                .map(|(source, architecture)| {
                    let slice = self.0.join(architecture).to_str().unwrap().to_string();
                    tool("/usr/bin/lipo", &[&binary(source), "-thin", architecture, "-output", &slice]);
                    slice
                })
                .into();
            tool("/usr/bin/lipo", &["-create", &slices[0], &slices[1], "-output", &binary(&bundle)]);
            bundle
        }
    }
    impl Drop for Fixtures {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn adhoc_bundles_are_rejected_even_when_they_declare_an_accepted_identity() {
        let fixtures = Fixtures::new("adhoc");
        assert_eq!(identity(&fixtures.sign("plain.app", "-", BUNDLE_ID, None)), Err(Error::Signature));
        // 严格验签不核对声明的要求，只有 -R 能识破
        for (name, claimed) in [
            ("claims-developer-id.app", Identity::DeveloperId),
            ("claims-self-signed.app", Identity::SelfSigned("a".repeat(40))),
        ] {
            let bundle = fixtures.sign(name, "-", BUNDLE_ID, Some(&claimed.requirement()));
            tool("/usr/bin/codesign", &["--verify", "--deep", "--strict", "--all-architectures", bundle.to_str().unwrap()]);
            assert_eq!(identity(&bundle), Err(Error::Signature), "{name}");
        }
    }

    /// 需要本机钥匙串里的真实证书，三个变量都是 SHA-1 指纹：
    /// `MOUSETROKE_TEST_SELF_SIGNED`、`MOUSETROKE_TEST_DEVELOPER_ID`（本团队）、
    /// `MOUSETROKE_TEST_APPLE_DEVELOPMENT`（本团队，但不是 Developer ID）。
    #[test]
    #[ignore = "需要本机的签名证书"]
    fn real_certificates_follow_the_transition_rules() {
        let certificate = |name: &str| std::env::var(name).unwrap();
        let [old_certificate, new_certificate, development] = [
            "MOUSETROKE_TEST_SELF_SIGNED",
            "MOUSETROKE_TEST_DEVELOPER_ID",
            "MOUSETROKE_TEST_APPLE_DEVELOPMENT",
        ]
        .map(certificate);
        let fixtures = Fixtures::new("certificates");
        let old = Identity::SelfSigned(old_certificate.to_lowercase());
        let new = Identity::DeveloperId;
        let standard = new.requirement();
        let old_bundle = fixtures.sign("old.app", &old_certificate, BUNDLE_ID, Some(&old.requirement()));
        // 不指定要求：codesign 生成的默认要求必须就是程序内固定的那一条
        let new_bundle = fixtures.sign("new.app", &new_certificate, BUNDLE_ID, None);
        assert_eq!(identity(&old_bundle), Ok(old.clone()));
        assert_eq!(identity(&new_bundle), Ok(new.clone()));

        let check = |bundle: &Path, current: &Identity| validate(bundle, LATEST, current);
        assert_eq!(check(&old_bundle, &old), Ok(old.clone()));
        assert_eq!(check(&new_bundle, &old), Ok(new.clone()));
        assert_eq!(check(&new_bundle, &new), Ok(new.clone()));
        assert_eq!(check(&old_bundle, &new), Err(Error::Signature), "退回自签名");
        assert_eq!(check(&old_bundle, &Identity::SelfSigned("0".repeat(40))), Err(Error::Signature), "不同的自签根");
        assert_eq!(validate(&new_bundle, "999.0.1", &old), Err(Error::Signature), "版本不符");

        let wide = format!("identifier \"{BUNDLE_ID}\" and anchor apple generic");
        let wide = fixtures.sign("wide.app", &new_certificate, BUNDLE_ID, Some(&wide));
        let claims_old = fixtures.sign("claims-old.app", &new_certificate, BUNDLE_ID, Some(&old.requirement()));
        let detritus = fixtures.sign("detritus.app", &new_certificate, BUNDLE_ID, None);
        let finder_info = format!("{:0<64}", "000000000000000004");
        tool("/usr/bin/xattr", &["-wx", "com.apple.FinderInfo", &finder_info, detritus.join("Contents/MacOS/mousetroke").to_str().unwrap()]);
        let wide_x86 = fixtures.mix("wide-x86.app", &new_bundle, &wide);
        // 严格验签和 -R 都接受它，只有逐个架构核对声明才能发现
        tool("/usr/bin/codesign", &["--verify", "--deep", "--strict", "--all-architectures", &format!("-R={standard}"), wide_x86.to_str().unwrap()]);
        for (name, bundle) in [
            ("签名标识不同", fixtures.sign("identifier.app", &new_certificate, "io.github.eiaao.other", Some(&standard))),
            ("同团队的开发证书", fixtures.sign("development.app", &development, BUNDLE_ID, Some(&standard))),
            ("自签名谎称 Developer ID", fixtures.sign("claims.app", &old_certificate, BUNDLE_ID, Some(&standard))),
            ("另一架构是自签名", fixtures.mix("mixed.app", &new_bundle, &old_bundle)),
            ("另一架构声明的要求更宽（x86_64）", wide_x86),
            ("另一架构用 Developer ID 签名却声明自签名（x86_64）", fixtures.mix("claims-old-x86.app", &new_bundle, &claims_old)),
            ("另一架构用 Developer ID 签名却声明自签名（arm64）", fixtures.mix("claims-old-arm.app", &claims_old, &new_bundle)),
            ("严格验签才拒绝的附加信息", detritus),
            ("另一架构声明的要求更宽（arm64）", fixtures.mix("wide-arm.app", &wide, &new_bundle)),
        ] {
            assert_eq!(check(&bundle, &old), Err(Error::Signature), "{name}");
            assert_eq!(check(&bundle, &new), Err(Error::Signature), "{name}");
        }

        let copy = |bundle: &Path, name: &str| {
            let target = fixtures.0.join(name);
            tool("/usr/bin/ditto", &[bundle.to_str().unwrap(), target.to_str().unwrap()]);
            target
        };
        let staging = fixtures.0.join("staging.app");
        assert_eq!(stage(&new_bundle, &staging, LATEST, &old, &|_| {}), Ok(()));
        assert_eq!(identity(&staging), Ok(new.clone()));
        // 两次验证之间换成另一个单独看也允许的身份，或换成改过内容的包
        for (name, swap) in [("identity", true), ("tampered", false)] {
            let mounted = copy(&old_bundle, &format!("{name}-mounted.app"));
            let staging = fixtures.0.join(format!("{name}-staging.app"));
            let result = stage(&mounted, &staging, LATEST, &old, &|_| {
                if swap {
                    std::fs::remove_dir_all(&mounted).unwrap();
                    copy(&new_bundle, &format!("{name}-mounted.app"));
                } else {
                    std::fs::write(mounted.join("Contents/extra"), "x").unwrap();
                }
            });
            assert_eq!(result, Err(Error::Signature), "{name}");
        }
    }
}
