---
title: "配置、备份与更新"
description: "查找配置和日志，导出、恢复与重置配置，了解热加载、自动检查更新、一键更新和卸载方法。"
order: 11
---

# 配置、备份与更新

## 文件位置

| 文件 | Windows | Mac |
|---|---|---|
| 配置 | `%APPDATA%\mousetroke\config.json` | `~/Library/Application Support/mousetroke/config.json` |
| 运行日志 | `%APPDATA%\mousetroke\mousetroke.log` | `~/Library/Logs/mousetroke/mousetroke.log` |

日志超过 1 MB 后轮转为 `mousetroke.log.old`。“关于 → 文件位置”显示实际路径，“打开文件夹”打开配置目录，“打开日志”打开运行日志，“导出诊断信息”把版本、系统、设置摘要和最近的日志存成一个文件放在日志旁边，并复制到剪贴板，供反馈问题时附上。“导入与导出”中，Windows 的“在资源管理器中显示”或 Mac 的“在 Finder 中显示”可定位配置。

## 便携版（Windows）

想让程序和数据放在一起（例如放在 U 盘或同步盘里，或者不想写入 `%APPDATA%`），下载 [`mousetroke-portable.zip`](https://github.com/eiaao/mousetroke/releases/latest/download/mousetroke-portable.zip)，解压到一个可写的文件夹即可。压缩包里除了 `mousetroke.exe`，还有一个模板 `mousetroke.ini.sample`。第一次启动时，程序把它复制为 `mousetroke.ini`：

```ini
[mousetroke]
edition=portable
data=data
```

`mousetroke.ini` 与 `mousetroke.exe` 在同一个文件夹并写有 `edition=portable` 时，配置、统计、运行日志、更新状态和设置窗口的缓存都保存在 exe 旁的 `data` 文件夹。`data=` 可以改成相对 exe 所在目录的路径，或绝对路径（例如 `D:\Sync\mousetroke`）。“关于”页的版本号后显示“便携版”，“文件位置”显示实际路径。

- 自动更新只替换 `mousetroke.exe`，`mousetroke.ini` 和数据不受影响。手动解压新版压缩包覆盖时，只会覆盖模板，不会冲掉改过的 `mousetroke.ini`。要改设置请改 `mousetroke.ini`，不要改模板。
- 程序所在的文件夹需要可写。放在 `C:\Program Files` 等受保护的目录时，数据写不进去，自动更新也会失败。
- 打开“开机时自动启用手势”仍会在注册表写入启动项；第一次弹出系统通知时会登记通知所需的应用名称。两者都在当前用户下，不需要管理员权限。
- 从普通版换成便携版：先从托盘退出 Mousetroke 并关闭设置，再把 `%APPDATA%\mousetroke` 里的文件复制到 `data` 文件夹；也可以启动便携版后用“导入与导出”。同时删除 `mousetroke.ini` 和 `mousetroke.ini.sample` 即回到普通版（只删 `mousetroke.ini` 时，下次启动会由模板重新生成）。修改或删除 `mousetroke.ini` 后，要退出 Mousetroke、关闭设置再重新启动才会生效。
- 便携版文件夹要在多台电脑之间同步（例如用 Syncthing）时，在 `mousetroke.ini` 里再加一行 `local=%LOCALAPPDATA%\mousetroke`。这样统计、运行日志、更新状态和设置窗口的缓存都留在各台电脑本地，只同步 `mousetroke.exe`、`mousetroke.ini` 和 `config.json`。换到新电脑时，直接运行同步文件夹里的 `mousetroke.exe` 即可。`%变量%` 会被展开；变量不存在时忽略 `local=`。设置仍然一次只在一台电脑上修改。
- 不要让两台电脑上的 Mousetroke 同时使用同一份数据（例如同步盘里的同一个 `data`），后保存的设置会覆盖先保存的。

## 全屏暂停配置

`settings.pause_on_fullscreen` 为布尔值，缺省为 `true`。程序作用域的 `fullscreen_policy` 可取 `"inherit"`（默认，跟随全局）、`"allow"`（全屏保持启用）或 `"pause"`（全屏暂停）。这两个设置同时作用于鼠标手势和触发角，旧配置缺字段时保持原来的全屏暂停行为。

`settings.scribble_bomb` 为布尔值，缺省为 `true`：手势超过 50 段被取消时在光标处扔一颗炸弹（30 秒内最多一次，前台全屏时不扔）。

## 导出、导入与恢复

“导入与导出 → Mousetroke 配置文件”中点“导出…”，保存 JSON 备份。“从文件导入…”读取 Mousetroke 配置 JSON，替换包含偏好设置的整份当前配置，不会将文件中的绑定合并进来。这个流程没有原生配置合并选项。设置窗口仍打开时，可用 Windows 的 Ctrl+Z 或 Mac 的 ⌘+Z 撤销导入。

手改 JSON 前先导出备份。直接恢复文件时，退出引擎并关闭设置，用备份替换 `config.json`，再打开 Mousetroke。恢复期间保持设置关闭，避免自动保存覆盖刚恢复的文件。

## 从 StrokesPlus.net 导入

仅 Windows 版提供。

“导入与导出 → 从 StrokesPlus.net 导入”中点“选择文件并预览…”，选择 StrokesPlus.net 的配置文件 `StrokesPlus.net.json`，打开导入页面。动作按程序分组，每行显示画法、转换后的动作和在 StrokesPlus.net 里用过的次数；点开一行可以看原来的步骤或脚本。动作分在三个页签里：

- **可导入**：能完整转换。默认勾选在 StrokesPlus.net 里启用并且用过的。
- **需确认**：能转换，但和原来可能不完全一样，例如点击改在鼠标当前位置；和已有手势或一起导入的手势画法相同的也放在这里。导入后是停用的，名称后有“（需确认）”，检查后再启用。
- **将跳过**：不会导入，按原因分组列出。包括改过或自己写的 JavaScript 脚本（只有 StrokesPlus.net 自带、没改过的脚本能转换）、一个动作里窗口或程序操作和其他步骤混在一起、独立热键、文本扩展、宏、事件动作、按屏幕区域触发、按窗口类名或标题匹配的程序规则等。

“可导入”和“需确认”各有“全选”和“全不选”，只作用于当前页签；“恢复默认建议”把勾选恢复成刚打开时的样子。“隐藏未使用过的”默认开启，关闭后可以看到并勾选从没用过的动作。

勾选“同时加入手势库”时，手势形状加入手势库，可在其他程序里复用；点开它可以挑选要加入的画法。程序规则转成程序；用 `|` 列出多个程序名的规则转成一个分组；StrokesPlus.net 自带的桌面规则转成“桌面”；忽略的程序转成禁用手势的程序。

导入方式选“合并到现有配置”时加到现有设置里；选“替换现有手势”时先清空现有的手势、手势库、分组和程序规则，偏好设置不变。设置窗口仍打开时可以用 Ctrl+Z 撤销导入。

## 热加载与重置

引擎根据文件时间戳检测配置变化。Windows 约每秒检查一次，Mac 在每两秒调度的维护分支中检查。画手势过程中收到的修改，会在捕获结束后应用。JSON 无效时保留此前生效的配置，并在日志记录错误。

当前设置界面没有恢复默认按钮。需要重新使用内置配置时，退出 Mousetroke 并关闭设置，备份后移除或重命名 `config.json`，再打开。文件不存在才会从统一默认配置初始化，预置动作按当前平台执行。损坏文件会原样保留：启动时仅在内存使用默认值，设置程序拒绝覆盖它。恢复或重命名该文件后才能继续保存。

已有版本 1 的配置仍可读取，启动时不会自动改写。保存含预置动作的配置时版本升为 2；首次用版本 2 覆盖版本 1 文件之前，会在旁边创建 `config.v1.bak.json`，保留原始字节，已有备份不会被覆盖。保存含[程序分组](per-app.md#程序分组)的配置时版本升为 3，首次覆盖版本 2 文件之前同样会创建 `config.v2.bak.json`；0.3.10 及更早的版本读不了版本 3，请不要降级。不认识的动作类型或预置 ID 在保存时保留，执行时跳过。

## 更新

“偏好设置 → 自动检查更新”默认开启，每天向 GitHub 检查一次。关闭即可停止自动检查。也可在“关于 → 检查更新”手动检查，用“更新内容”查看说明。菜单中的新版本入口同样会打开关于页面。

Windows 点“立即更新”后下载程序，校验 SHA-256，替换并重启。也可用“打开下载页”手动安装。

Mac 点“立即更新”后下载 DMG，校验 SHA-256、应用身份、版本和签名要求，替换应用并重启。关闭后旧副本进入废纸篓，替换或重启交接失败会恢复旧副本。目录不可写或更新失败时可用“手动下载”。应用内更新避免再次触发浏览器下载的隔离提示，并保留权限对应的安装身份。重新用浏览器下载可能需要再点“仍要打开”。

## 卸载

Windows：在偏好设置关闭“开机时自动启用手势”，从托盘“退出”，关闭设置，再删除程序文件；不再需要设置和日志时也可删除 `%APPDATA%\mousetroke`。便携版关闭开机启动后，直接删除整个文件夹即可；`data=` 指向其他位置时，那个文件夹也要另外删除。

Mac：从菜单栏“退出”，关闭设置，删除 `Mousetroke.app`。需要清理数据时，删除 `~/Library/Application Support/mousetroke` 和 `~/Library/Logs/mousetroke`，并从系统设置登录项中移除 Mousetroke。可能重装时请保留导出备份。

配置报错或找不到日志时，见[常见问题](troubleshooting.md)。
