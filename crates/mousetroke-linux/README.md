# Mousetroke Linux（试用阶段）

这是首个 Linux 版本，**还在试用**：只在 Kubuntu 26.04 上测过，没有安装包，需要自己构建。欢迎试用和反馈问题。

## 系统要求

- Kubuntu 26.04，Plasma 6.6 或更高，**Wayland** 会话，64 位。
- 不支持 X11 会话，也不支持 GNOME 等其他桌面：窗口信息和窗口操作都来自 KWin。

运行时需要的软件包，Kubuntu 一般只缺第一个：

```bash
sudo apt install libwebkit2gtk-4.1-0 libxkbcommon0 fontconfig
```

## 构建与安装

需要 Rust（stable）、Node.js 22.22+、Python 3。在仓库根目录运行：

```bash
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libxkbcommon-dev python-is-python3
npm --prefix crates/mousetroke-settings/ui ci
npm --prefix crates/mousetroke-settings/ui run build
cargo build --release --locked -p mousetroke -p mousetroke-settings
bash scripts/linux/install.sh
```

安装脚本用普通用户运行，不要加 sudo。它把程序装到 `~/.local/bin`，把菜单项和图标装到 `~/.local/share`，然后运行 `mousetroke setup` 授予鼠标权限。只有这一步需要 sudo，运行前会列出全部内容，并等你确认。

装好后从应用程序菜单打开 Mousetroke。托盘出现蓝色图标，按住右键画 `↓→` 试试关闭标签页。开机自启在设置里打开。更新时重新构建，再运行一次安装脚本即可，配置会保留。

安装路径不能含空格或特殊字符，否则 KWin 不允许它发送按键，脚本会直接拒绝。

## 鼠标权限的含义和风险

Wayland 不让程序监听全局鼠标，所以 Mousetroke 直接读取鼠标设备，再用虚拟鼠标把事件转发给桌面。这需要一条系统规则 `/etc/udev/rules.d/70-mousetroke.rules`，允许当前登录的用户读取鼠标、创建虚拟输入设备。

**权限给的是用户，不只是 Mousetroke。** 授权后，你运行的任何程序都能读取鼠标动作，也能模拟鼠标和键盘输入。规则不开放键盘的读取。不能接受这一点，就不要安装。

## 出问题时

- **鼠标不听使唤**：同时按住左右键 3 秒，Mousetroke 会立即放开鼠标并停用手势。之后从托盘菜单点“恢复手势”，或运行 `mousetroke resume`。
- **锁屏或切换到别的用户时**：手势自动停用，鼠标由桌面直接使用；解锁或切回后自动恢复。每个用户要各自安装。
- **托盘图标是灰色**：手势已暂停，或没有鼠标权限。点开菜单看提示。
- 日志在 `~/.local/state/mousetroke/mousetroke.log`，配置在 `~/.config/mousetroke/config.json`。

## 卸载

```bash
bash scripts/linux/uninstall.sh          # 保留配置和日志
bash scripts/linux/uninstall.sh --purge  # 全部删除
```

脚本会删除安装的文件、开机自启和系统规则，并撤销已经给出的鼠标权限。

## 功能

| 支持 | 暂不支持 |
|---|---|
| 右键、中键、侧键手势，滚轮组合，录制手势 | 键盘参与的手势、忽略键、暂停快捷键、屏幕边角 |
| 按程序设置、分组、停用程序、全屏时暂停 | 手势列表面板、悬浮按钮、趣味特效、实验功能 |
| 轨迹、光晕、未识别时变灰、方向箭头、手势名称，多屏与分数缩放 | 弹出菜单、Lua 脚本 |
| 发送按键、输入文字、窗口操作、打开程序和网址、运行命令 | 内置截图与文字识别（可用 Spectacle 截图） |
| 音量、麦克风、媒体键，切换桌面、概览、锁屏、睡眠 | 屏幕亮度、单个程序的音量 |
| 托盘、开机自启、导入导出配置 | 检查更新、WebDAV 同步 |

从其他平台导入的配置里，不支持的动作会保留，触发时提示“暂不支持”。

## 已知限制

- 几只鼠标的左右手习惯不同时，左右键手势停用。改左撇子设置后，要重新启动 Mousetroke。
- 名称相同的鼠标共用一份 KDE 鼠标设置。
- “隐私窗口”动作发送 Ctrl+Shift+N，适用于 Chrome 系浏览器；Firefox 用的是 Ctrl+Shift+P，请改用“发送按键”。
- 使用输入法时，“输入文字”会短暂借用剪贴板再还原。剪贴板里是图片等无法还原的内容时，不会输入，只给出提示。
- xterm 和 foot 里，借用剪贴板的方式会贴成最近选中的内容。
- “选中的文字”取自系统的选区：取消选择后，可能仍是上一次选中的内容。

## 开发

```bash
cargo test -p mousetroke-linux
# KWin 脚本桥：在独立的虚拟 KWin 会话里运行，不影响正在使用的桌面
bash scripts/linux/kwin-test.sh
# 输入守护：在 QEMU 里用真实内核运行，不碰本机鼠标。内核文件默认只有 root 能读，先复制一份
sudo install -m 644 "/boot/vmlinuz-$(uname -r)" /tmp/vmlinuz
bash scripts/linux/kernel-test.sh /tmp/vmlinuz
```

程序分两个进程：主程序运行引擎，`mousetroke input-guard` 独占并转发鼠标。任何一方退出，鼠标会立即放开。主程序卡住时，点击最多等 0.1 秒就照常放行，连续 3 次后放开鼠标。需要的额外软件包写在两个脚本的开头。
