# Mousetroke

[![CI](https://github.com/eiaao/mousetroke/actions/workflows/ci.yml/badge.svg)](https://github.com/eiaao/mousetroke/actions/workflows/ci.yml) [![Release](https://img.shields.io/github/v/release/eiaao/mousetroke?include_prereleases)](https://github.com/eiaao/mousetroke/releases/latest) [![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE) ![Windows 10/11](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0098d9)

**免费开源的鼠标手势工具，支持 Windows 和 macOS（测试版），另有 Linux 试用版（仅 Kubuntu 26.04）。** 按住右键画一笔：`←` 后退，`↓→` 关闭标签页，`↙` 最小化窗口。
鼠标推到屏幕左下角打开开始菜单（Mac 是 Spotlight），贴着上边滚动滚轮调音量。只是单击右键时，菜单照常弹出。常驻内存约 19 MB，空闲时几乎不占 CPU。

**[产品主页](https://mousetroke.com/) · [下载](https://github.com/eiaao/mousetroke/releases/latest) · [English](README.md)**

文档 / Documentation：[使用指南](docs/guide/zh-CN/index.md) · [User guide](docs/guide/en/index.md) · [繁體中文指南](docs/guide/zh-TW/index.md)

![Mousetroke 演示：画 ← 后退、↓→ 关闭标签页，贴着上边滚动调音量；程序分组与外观设置](docs/images/mousetroke-demo.gif)

![Mousetroke 设置界面：“浏览器”分组和组内手势](docs/images/settings-zh.png)

- 占用小：常驻内存约 19 MB，任务管理器里通常只显示几 MB；手势引擎用 Rust 写成，没有浏览器内核，设置窗口用时才打开
- 内置五十多个手势（Mac、Linux 少一些），全部可改；在设置里画一遍就能录一个自己的
- 程序分组：浏览器、代码编辑器、办公、聊天软件可以各用一套手势，匹配顺序是 程序 → 分组 → 所有程序
- 按程序分别设置，或在远程桌面、3D、设计软件里整体禁用手势
- 屏幕边角（Windows、Mac）：开始菜单或 Spotlight、显示桌面、音量、亮度（Windows 外接显示器走 DDC/CI）
- 八种动作：发送按键、窗口操作、打开程序、打开网址、运行命令、媒体与系统、弹出菜单、Lua 脚本
- 弹出菜单支持自定义图标、分隔线和子菜单。Windows 和 Linux 可以调整样式和大小，Mac 使用系统菜单。
  打开设置时，Mousetroke 会在后台向菜单里的网站请求缺失或过期的图标。请求 `/favicon.ico` 时只取网址中的域名，网站能看到你的 IP 和访问时间。弹出菜单只读本机缓存。
- 截图（Windows、macOS 14 及以上、Linux）：框选或点选窗口，标注、取色、复制或保存。Windows 和 macOS 还可以钉在屏幕上
- 圈一下识别文字（Windows、macOS 14 及以上、Linux）：画个圈就能识别文字，再复制、翻译或搜索；可用系统自带的识别或大模型，Linux 本机识别用 Tesseract，Windows 上还可以用本机微信的识别引擎
- 圈一下交给大模型（Windows、macOS 14 及以上、Linux）：圈出屏幕上的内容，让大模型解释、总结、翻译、提取表格或解题。用你自己的服务商和密钥，也可以用 Ollama 等本机模型；截图直接发给你设置的服务，不经过我们的服务器
- 手势库：同一个手势可以在多个程序里共用；也可以跨程序复制或移动手势
- 配置同步：把配置存到坚果云等 WebDAV 服务器，在另一台电脑上下载；上传的副本不含账号和应用密码
- 轨迹、方向箭头、手势名可以分别显示或隐藏，带动态预览
- [实验性功能](docs/guide/zh-CN/labs.md) 提供按键显示、可自由搭配外设的桌宠（Windows、Mac）和触屏用的悬浮按钮（Windows），默认关闭
- 全屏游戏、视频、演示时默认自动暂停，可全局关闭或按程序设置；`Win+Esc` 随时暂停（Mac 为 `Control+Option+Command+P`，Linux 从托盘暂停）
- 单个 exe（约 24 MB）或便携版 zip；界面支持 11 种语言

## 安装

1. 从 [最新版本](https://github.com/eiaao/mousetroke/releases/latest) 下载 `mousetroke.exe`，并用同页的 `SHA256SUMS.txt` 核对校验值。GitHub 打不开或很慢时可以用镜像：[mousetroke.exe](https://dl.mousetroke.com/latest/mousetroke.exe) · [便携版 zip](https://dl.mousetroke.com/latest/mousetroke-portable.zip) · [SHA256SUMS.txt](https://dl.mousetroke.com/latest/SHA256SUMS.txt)。应用内更新连不上 GitHub 时会自动改用镜像。
2. 双击运行。任务栏右下角出现图标：左键打开设置，右键暂停或退出。第一次运行有简短的使用引导。

系统要求：Windows 10 1809 及以上或 Windows 11，64 位。设置界面使用 Microsoft Edge WebView2（Windows 11 自带）。
exe 暂未做代码签名，首次运行时 SmartScreen 可能提示，点 **更多信息 → 仍要运行**。

便携版：改为下载 `mousetroke-portable.zip`，解压到一个可写的文件夹。设置、统计和日志保存在 `mousetroke.exe` 旁的 `data` 文件夹，不写入 `%APPDATA%`，自动更新照常可用。详见[便携版](docs/guide/zh-CN/config.md#便携版windows)。

卸载：在偏好设置里关掉开机自启，右键托盘图标选「退出」，再删除 `mousetroke.exe` 和 `%APPDATA%\mousetroke` 文件夹（便携版删除整个文件夹即可）。

## macOS 测试版

macOS 测试版提供 [通用 DMG](https://github.com/eiaao/mousetroke/releases/latest/download/Mousetroke.dmg)（[镜像](https://dl.mousetroke.com/latest/Mousetroke.dmg)），支持 macOS 11+、Apple silicon 和 Intel。拖入“应用程序”并打开；从 DMG 打开时也可选择“移到应用程序”，安装后自动重新打开，共享目录不可写时改用 `~/Applications`。测试版未公证，如被拦截，到“系统设置 → 隐私与安全性 → 仍要打开”（旧系统右键 → 打开）。跟随设置引导，点击“授权…”开启辅助功能，让 Mousetroke 看见鼠标手势、操作窗口和发送快捷键；引擎事件 tap 启用后显示“准备就绪”，再试着按住右键画 `←`。也可以跳过，以后从菜单栏授权。引擎每两秒静默获取新鲜权限状态，运行中撤权也能检测；辅助功能开启几秒后仍无法监听或启用 tap，引导和菜单栏才显示输入监控兜底项，旧系统按提示开启即可。若授权后仍未生效，引导会自动重启一次，失败后提供“重启 Mousetroke”，保留设置窗口。手势无需屏幕录制权限，“截图并标注”、“截图并识别文字”和“截图并交给大模型”需要，第一次使用时才会询问。打开系统设置授权页时，旁边会出现一个小窗口，列表里没自动出现应用时可直接把图标拖进列表再打开开关。偏好设置的“系统权限”里也可以随时查看辅助功能、输入监控、录屏与系统录音的授权状态并直接去授权。关于页“立即更新”会下载并验证 SHA-256、标识、版本和签名身份（当前证书，或本项目的 Developer ID），原地替换后自动重启，旧版在旧进程退出后移到废纸篓。替换或重启交接失败会回滚；应用内下载不带浏览器隔离属性，更新无需再次“仍要打开”；证书和安装路径不变时，更新后权限保留。目录不可写或更新失败时可选择“手动下载”，浏览器下载的副本可能仍需“仍要打开”。偏好设置控制每日检查。

**计划更换签名证书**：目前的版本仍是自签名，以后某个版本会改用 Apple 的 Developer ID 证书。macOS 的授权跟证书绑定，所以那一次更新后需要重新授权一次辅助功能，即使系统设置里的开关还显示打开。在 Mousetroke 里点“授权…”，再打开开关。新版本会先尝试清除失效的旧条目；如果仍不生效，到“系统设置 → 隐私与安全性 → 辅助功能”选中 Mousetroke，点“–”删除，再回来点“授权…”。之后的更新不用再授权。目前有应用内更新的 Mac 版本（0.2.1 至 0.4.16）不认识新证书，直接更新到换证书的版本会提示签名证书验证失败，已安装的应用不受影响；点“手动下载”安装一次即可，以后可以正常在应用内更新。

Mac 卸载：从菜单栏退出，删除应用、`~/Library/Application Support/mousetroke`、`~/Library/Logs/mousetroke`，并在系统设置中移除登录项。构建、签名与验收见 [Mac 指南](crates/mousetroke-mac/README.md)。

## Linux 试用版

只支持 Kubuntu 26.04（Plasma 6.6 或更高、Wayland、64 位），还在试用，功能比 Windows 版少。

**安装就表示同意鼠标权限**：装好后，在这台电脑上登录的用户运行的任何程序都能读取鼠标、模拟鼠标和键盘输入，不只是 Mousetroke。不开放键盘的读取，卸载后撤销。不能接受就不要安装。

从[最新版本](https://github.com/eiaao/mousetroke/releases/latest)下载 `mousetroke_amd64.deb`（[镜像](https://dl.mousetroke.com/latest/mousetroke_amd64.deb)），在下载文件夹里运行：

```bash
sudo apt install ./mousetroke_amd64.deb
```

也可以双击文件，在 Discover 里点“安装”。Mousetroke 每天检查一次新版本（可关闭），有新版本会提醒，但不会自动下载或安装。更新时用新文件运行同一条命令；卸载用 `sudo apt remove mousetroke`，配置保留。以前用脚本装过的，先按 [Linux 说明](crates/mousetroke-linux/README.md)卸载旧版。功能与已知限制也在那里。

## 从源码构建

在 Windows 上需要 Rust（stable，MSVC 工具链）、Node.js 22.22+、Python 3。

```bat
scripts\build.cmd            :: 前端 + release exe → dist\mousetroke.exe
cargo test --workspace       :: 引擎、导入器、多语言与设置界面的测试
```

目录说明见 [README.md](README.md#build-from-source)。

[产品主页](https://mousetroke.com/) 在独立仓库中维护和部署。
网站更新日志从 raw.githubusercontent.com 读取本仓库 `main` 分支的 `CHANGELOG.md`。

## 安全

"运行命令"和 Lua 脚本拥有你的用户权限，只导入可信来源的配置。程序做了什么、怎么报告漏洞，见 [SECURITY.md](SECURITY.md)。

## 参与贡献

欢迎提问题、补翻译、提 PR，见 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 许可证

[MIT](LICENSE)
