# 更新实现与本机回归

更新协议与每日调度由 `mousetroke-core/src/update.rs` 共用；Windows 和 macOS 的网络入口
分别是 `mousetroke-win/src/update/http.rs`（WinHTTP）和 `mousetroke-engine/src/curl/update.rs`（系统的 curl，与 Linux 共用），不使用 Tauri updater。
默认每天先下载 GitHub Release 的 `latest.txt` 版本标记，再顺序请求现有 Release API，
可在偏好设置中关闭；不发送其他信息。API 是唯一依据，标记不能触发或抑制提示，
也不能改变返回的检查结果。标记请求失败、内容无效或与 API 版本不一致只记本地日志；
API 失败仍按原有方式处理。
关于页打开时只读取本地版本，手动点击调用 `check_update`，只请求 API，不请求标记。配置 `settings.update_check`
默认为 true；引擎的独立更新线程检查，引擎启动 3 分钟后才做第一次检查，每次尝试前将时间
写入配置旁的 `update-state.json`，失败也等待 24 小时。配置热加载只唤醒该线程。

`update-state.json` 还记录 `latest`（自动或手动检查得到的最新版本）和 `ignored`（用户忽略的版本），
引擎与设置进程共用。`latest` 比当前版本新且不等于 `ignored` 时视为待更新：设置侧栏"关于"显示圆点，
其他页面顶部显示提示条（查看更新 / 忽略此版本），Windows 托盘菜单和 macOS 菜单栏菜单显示"有新版本"。
更新线程每 60 秒重读该文件刷新菜单项，因此忽略或手动检查的结果最晚 60 秒反映到菜单。

自动检查首次发现某个版本、未被忽略且 `settings.update_notify`（默认 true）开启时，Windows 发系统通知：
在注册表 `HKCU\Software\Classes\AppUserModelId\io.github.eiaao.mousetroke` 登记应用身份后发"提醒"类通知，
带"查看更新""忽略此版本"按钮，在屏幕上停留 60 秒后收起；用户未处理时静默补放一份到通知中心，引擎持有这份副本直到用户点击或关闭，否则从通知中心点击按钮不会回调。
系统通知失败时回退到托盘气泡。成功提交后记入 `last_notified`，同一版本不再通知。点击通知或"查看更新"
通过 `settings --about` 启动设置；已有设置窗口时由单实例插件转交参数，发出 `show-about` 事件定位关于页；
按钮回调由运行中的引擎处理，引擎重启后点击旧通知无效。
Linux 通过桌面通知服务发同样的通知，按钮相同，60 秒后收起；关于页只提供 `mousetroke_amd64.deb` 的下载地址，由浏览器下载，不自动下载或安装。
macOS 不发系统通知，只靠菜单栏菜单项和设置窗口内的标记，偏好设置中也不显示该开关。
关于页在有待更新版本时自动检查一次以显示更新内容。

设置命令通过 `spawn_blocking` 执行同步 WinHTTP，钩子回调不参与网络、文件或进程工作。
发布正文使用同一次 API 响应的 `body`，按界面语言选择中文或英文条目，缺中文时回退英文；
剥离 Markdown/HTML 后最多显示 12 条、每条 300 字符，不额外请求正文。
API 只连接 HTTPS 的 `api.github.com`；下载及其每次跳转只允许 HTTPS 的 `github.com`、
`objects.githubusercontent.com`、`release-assets.githubusercontent.com`，端口 443。
正式标记地址为 `https://github.com/eiaao/mousetroke/releases/latest/download/latest.txt`，
沿用下载的 HTTPS 主机白名单、逐跳检查、User-Agent 和超时。标记响应上限为 64 字节，
只接受 `vMAJOR.MINOR.PATCH`，末尾可有一个 LF 或 CRLF；其他空白、额外行和无效版本均拒绝。
发布流程生成标签加一个 LF 的 `latest.txt`，逐字节校验后将它列入 `SHA256SUMS.txt` 并上传。
禁用自动重定向及自动登录，逐次检查 Location，不打印完整 URL。API/校验文件上限
1 MiB，Windows 程序上限 64 MiB；Windows 单次网络操作超时约 10 秒，
安装文件最长下载 30 分钟，其他请求 2 分钟。下载在内存中完成后使用 BCrypt
验证 `SHA256SUMS.txt` 中精确的 `mousetroke.exe` 条目，再写入同目录 `.new`。

替换顺序：原程序 → `.old`，`.new` → 原程序名。移动失败尝试恢复原程序。
设置进程启动 `mousetroke.exe --after-update <引擎 PID，缺省 0> <设置 PID> --config <路径> --updated`，
然后查找 `MousetrokeTray` 隐藏控制窗口，发送与托盘「退出」完全相同的
`WM_COMMAND/MENU_QUIT`。引擎卸载钩子并结束消息循环，设置命令成功后退出设置进程。
启动失败或退出消息发送失败会终止继任者并回滚。继任者最多等待旧进程合计 10 秒，
退出后才取得 `Mousetroke::single-instance`；超时不启动第二个引擎。
引擎初始化成功后尝试清除 `.old`，失败忽略；新版启动失败时 `.old` 还在，可以手动改回原名。
带 `--updated` 启动时随后打开设置窗口的关于页，提示已更新。从 0.4.16 及更早版本第一次更新上来时，执行更新的是旧程序，
看不到进度，也不会自动打开设置。不可写目录返回结构化错误，界面打开固定发布页。

校验和与程序来自同一 GitHub release：SHA-256 检测损坏/不匹配，不能代替独立签名。
断电、杀毒软件锁文件、进程挂起或 UIPI 阻止退出消息等情况仍需在真实桌面回归。
更新不会请求管理员权限。

安装进度的类型是 `mousetroke-core/src/update.rs` 的 `Progress`，由平台层上报，设置进程转发为 `update-progress` 事件；
界面收到第一个事件才弹出进度对话框。macOS 的流程见 `crates/mousetroke-mac/README.md`，两者的差别是：
Windows 在分块读取之间检查取消标记，不从别的线程关闭 WinHTTP 句柄，卡在连接或读取时要等这次操作超时（实测约 13 秒），
期间显示“正在取消”；Windows 验证 SHA-256 后写入 `.new` 并替换。总大小取自发布信息里安装文件的 `size`，只用于显示，
镜像的 `latest.json` 同样带这个字段（`scripts/r2-upload.sh`）。开始更新前先保存未写盘的设置；
有没画完的手势时不开始。

## 本地端到端回归（交互式 Windows 桌面）

以下 PowerShell 命令从此工作树根目录执行；使用独立测试配置，避免修改日常配置。
先从托盘退出已有引擎和设置窗口。仅 debug 构建读取 `MOUSETROKE_UPDATE_BASE`；
release 完全忽略它。测试服务只接受 `http://127.0.0.1:<端口>`，请求与跳转必须留在同一源；
标记始终使用该源根路径下的 `/latest.txt`，默认内容由 `--version` 生成。

```powershell
$env:CARGO_TARGET_DIR=Join-Path $PWD 'target/update-build'
$env:CARGO_BUILD_JOBS='2'
cargo build -p mousetroke --locked
New-Item -ItemType Directory -Force target/update-e2e | Out-Null
Copy-Item "$env:CARGO_TARGET_DIR/debug/mousetroke.exe" target/update-e2e/mousetroke.exe
python scripts/update-test-server.py --exe "$env:CARGO_TARGET_DIR/debug/mousetroke.exe" --version 999.0.0 --port 8770
```

保持服务运行，在第二个 PowerShell 窗口进入工作树根目录：

```powershell
$env:MOUSETROKE_UPDATE_BASE='http://127.0.0.1:8770'
& ./target/update-e2e/mousetroke.exe run --config "$PWD/target/update-e2e/config.json"
```

1. 关闭自动检查时，启动及进入关于页应没有请求。点击「检查更新」应只请求 API，显示 999.0.0。
2. 点击「立即更新」，确认进度对话框、旧引擎/设置退出、新引擎启动、设置窗口自动打开关于页，手势与托盘正常，`.old` 已清除。
   加 `--rate 500` 限速后下载中点取消：应提示已取消，无 `.new`，可再次更新。
   测试服务发布同一个 debug 程序但宣称 999.0.0，只验证交接，不改变内置版本号。
3. 重启服务并加 `--bad-checksum`，再次更新：应显示校验失败，旧引擎继续工作且无 `.new`。
4. 停止服务后检查：应显示网络错误，可重试及打开下载页。以普通用户在只读目录测试
   更新：应打开 GitHub 发布页，原程序保持可用。
5. 保持有效服务，打开自动检查；引擎启动约 3 分钟后的后台检查应先请求 `/latest.txt`，完成后再请求 API，
   随后出现右下角通知，点击应定位关于页。默认标记与 API 一致，不应出现标记错误日志。
   关闭设置窗口后及已打开其他设置页时各测试一次。重启引擎不应重复请求或通知。
   托盘菜单顶部应出现"发现新版本"，设置侧栏"关于"有圆点、其他页面有提示条；点"忽略此版本"后
   圆点和提示条立即消失，托盘菜单项最晚 60 秒消失（从通知按钮忽略时立即消失）。随后清除 `ignored` 和 `last_notified`，确认标记重新出现，
   关闭"发现新版本时显示通知"，再次到期检查不应通知，但标记仍在。
   查看独立配置旁的 `update-state.json`，测试日界线可在引擎退出后将 `last_check` 减少 86400。
   同一版本应不再通知。关闭开关后等待、重启均不应产生请求。
6. 分别以 `--bad-marker`、`--missing-marker`、`--marker-version 888.0.0` 重启服务，
   每次让独立配置的自动检查到期，并清除 `last_notified` 以便观察通知。
   标记无效、404 或与 API 不一致均应只记本地日志，随后仍请求 API，显示及通知版本仍为 999.0.0。
   将 API 的 `--version` 设为当前应用版本、标记设为 999.0.0，不应通知；
   API 返回新版本、标记返回旧版本时仍应通知。停止服务后自动检查不得出现更新通知。
   在这些标记故障下手动检查应只请求 API，并保持原有结果。
7. release 程序设置同一环境变量，确认仍只使用正式 HTTPS 标记与 API，不能连接此 HTTP 服务。
   完成后从托盘退出测试引擎，Ctrl+C 停止服务，移除测试用环境变量。

不依赖桌面的文件替换回归。只跑更新模块：其他 `ignored` 测试会让电脑睡眠、关闭显示器、向当前窗口输入文字。
这些测试会写运行日志，所以把 `APPDATA` 指到临时目录；用单独的 PowerShell 窗口执行，跑完关掉：

```powershell
$env:CARGO_TARGET_DIR=Join-Path $PWD 'target/update-build'
$env:CARGO_BUILD_JOBS='2'
$env:APPDATA=Join-Path $PWD 'target/update-test'
cargo test -p mousetroke-win --release -- update::tests:: --include-ignored
```
