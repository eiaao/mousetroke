# Mousetroke Linux（试用阶段）

Linux 版**还在试用**：只在 Kubuntu 26.04 上测过。欢迎试用和反馈问题。

## 系统要求

- Kubuntu 26.04，Plasma 6.6 或更高，**Wayland** 会话，64 位。
- 不支持 X11 会话，也不支持 GNOME 等其他桌面：窗口信息和窗口操作都来自 KWin。

## 安装

**先了解鼠标权限的风险，安装就表示同意。** 装好后，任何在这台电脑上登录的用户，其运行的**任何程序**都能读取鼠标动作，也能模拟鼠标和键盘输入，不只是 Mousetroke，也包括不用 Mousetroke 的用户。规则不开放键盘的读取，卸载后撤销。原因见[鼠标权限](#鼠标权限的含义和风险)。不能接受就不要安装。

以前用脚本装过的，先运行一次 `bash scripts/linux/uninstall.sh`（不要加 `--purge`），否则菜单打开的仍是旧版。配置会保留，开机自启要重新打开。

从[最新版本](https://github.com/eiaao/mousetroke/releases/latest)下载 `mousetroke_amd64.deb`（[镜像](https://dl.mousetroke.com/latest/mousetroke_amd64.deb)），并用同页的 `SHA256SUMS.txt` 核对校验值。然后在下载文件夹里运行：

```bash
sudo apt install ./mousetroke_amd64.deb
```

也可以双击文件，在 Discover 里点“安装”。

装好后从应用程序菜单打开 Mousetroke。托盘出现蓝色图标，按住右键画 `↓→` 试试关闭标签页。开机自启在设置里打开。

**更新**：默认每天检查一次，有新版本时发通知，在“关于”里点“下载安装包”。下载后再运行同一条命令，或双击安装。更新时 Mousetroke 会退出，要从菜单重新打开。配置会保留。

## 自己构建

自己编译的可以用脚本装到当前用户的目录。已经装了 deb 的不要再用脚本。

需要 Rust（stable）、Node.js 22.22+、Python 3。在仓库根目录运行：

```bash
sudo apt install build-essential pkg-config curl libwebkit2gtk-4.1-dev libxkbcommon-dev python-is-python3
npm --prefix crates/mousetroke-settings/ui ci
npm --prefix crates/mousetroke-settings/ui run build
cargo build --release --locked -p mousetroke -p mousetroke-settings
bash scripts/linux/install.sh
```

安装脚本用普通用户运行，不要加 sudo。它把程序装到 `~/.local/bin`，把菜单项和图标装到 `~/.local/share`，然后运行 `mousetroke setup` 授予鼠标权限。只有这一步需要 sudo，运行前会列出全部内容，并等你确认。更新时重新构建，再运行一次安装脚本即可，配置会保留。

想打成 deb，在 Kubuntu 26.04 上再装 `dpkg-dev`，编译后运行 `bash scripts/linux/deb.sh`，文件在 `dist/`。

安装路径不能含空格或特殊字符，否则 KWin 不允许它发送按键，脚本会直接拒绝。

## 鼠标权限的含义和风险

Wayland 不让程序监听全局鼠标，所以 Mousetroke 直接读取鼠标设备，再用虚拟鼠标把事件转发给桌面。这需要一条系统规则 `70-mousetroke.rules`，允许当前登录的用户读取鼠标、创建虚拟输入设备。安装包把它放在 `/usr/lib/udev/rules.d/`，脚本放在 `/etc/udev/rules.d/`。

**权限给的是用户，不只是 Mousetroke。** 授权后，你运行的任何程序都能读取鼠标动作，也能模拟鼠标和键盘输入。规则不开放键盘的读取。不能接受这一点，就不要安装。

规则对整台电脑生效：坐在电脑前登录的每个用户都会得到权限，切换用户时权限跟着走。只从远程（SSH）登录的用户不会得到。

## 出问题时

- **鼠标不听使唤**：同时按住左右键 3 秒，Mousetroke 会立即放开鼠标并停用手势。之后从托盘菜单点“恢复手势”，或运行 `mousetroke resume`。
- **锁屏或切换到别的用户时**：手势自动停用，鼠标由桌面直接使用；解锁或切回后自动恢复。装 deb 后每个用户都能打开；用脚本安装的，每个用户要各自安装。
- **托盘图标是灰色**：手势已暂停，或没有鼠标权限。点开菜单看提示。
- 日志在 `~/.local/state/mousetroke/mousetroke.log`，配置在 `~/.config/mousetroke/config.json`。

## 卸载

用安装包装的：

```bash
sudo apt remove mousetroke
```

它会删除程序和系统规则，并撤销鼠标权限。每个用户的配置和日志会保留，不再需要时自己删除：

```bash
rm -rf ~/.config/mousetroke ~/.local/state/mousetroke ~/.config/autostart/org.mousetroke.Mousetroke.desktop
```

用脚本装的：

```bash
bash scripts/linux/uninstall.sh          # 保留配置和日志
bash scripts/linux/uninstall.sh --purge  # 全部删除
```

脚本会删除安装的文件、开机自启和系统规则，并撤销已经给出的鼠标权限。

## 功能

| 支持 | 暂不支持 |
|---|---|
| 右键、中键、侧键手势，滚轮组合，录制手势，触发角，先按 Ctrl、Shift 或 Alt 再按右键、中键或侧键 | 左键加键盘、普通键参与的手势、忽略键、暂停快捷键、贴边滚轮与摩擦 |
| 按程序设置、分组、停用程序、全屏时暂停 | 悬浮按钮、趣味特效、实验功能 |
| 轨迹、光晕、未识别时变灰、方向箭头、手势名称，多屏与分数缩放、Lua 脚本 | Lua 读取按键状态、调节亮度 |
| 发送按键、输入文字、窗口操作、打开程序和网址、运行命令、弹出菜单、手势列表、圈选或框选识别文字、截图并交给大模型、截图并标注 | 钉图 |
| 系统和应用音量、麦克风、媒体键，切换桌面、概览、锁屏、睡眠、Plasma 屏幕亮度 | 单个程序的静音 |
| 托盘、开机自启、导入导出配置、WebDAV 同步、新版本提醒 | 自动下载并安装更新 |

从其他平台导入的配置里，不支持的动作会保留，触发时提示“暂不支持”。

### 截图并标注

在手势所在的屏幕框选或点选窗口，也可以用手势外框。可直接复制，或用工具条标注后按 Enter 复制 PNG。按 Alt 打开放大镜，Shift 切换颜色格式，C 复制颜色。Ctrl+S 另存为，Ctrl+Shift+S 快速保存到指定目录，默认使用图片目录下的 Mousetroke 文件夹。截图和另存为需要 `sudo apt install kde-spectacle kdialog`。

### 圈一下

录制一个圆形手势，选择“截图并识别文字”或“截图并交给大模型”。选“手势画的范围”直接处理手势外框里的内容。选“自己框选”时，拖出矩形后可以拖边调整，按 Enter 确认，Esc 取消。面板里的“复制”保留原文和 Markdown 标记。

截图用 Spectacle。本机识别用 Tesseract，按界面语言加载语言包和英文。简体中文环境可运行 `sudo apt install kde-spectacle tesseract-ocr tesseract-ocr-eng tesseract-ocr-chi-sim`。选大模型时，只有选区图片会发给设置的服务。请先启用并解锁 KDE 钱包，密钥不随配置导出。

### Lua 脚本

在设置的动作选择器里选“高级 → Lua 脚本”，也可用作菜单项。只运行可信的脚本。Lua 5.4 和命令都使用当前用户权限，脚本进程并非沙箱。

```lua
function ms_action(pos, wid, pid, exe, title, mode)
  if wid ~= 0 and ms.get_win_state(wid) == "normal" then
    ms.set_win_state(wid, "max")
  end
end
```

- 兼容 `wgAction` 入口。每次运行独立，Lua 分配上限 8 MiB，5 秒后停止，包括加载、睡眠和输入时间。一次运行一个，忙时跳过并提示。已启动的外部命令可能继续运行。日志只给出脚本错误类别和可用行号，`ms.log` 显式写入的内容会留在日志中。
- `wid` 是 KWin 窗口编号，可能为负，0 表示无目标。用 `find_win_by_class` 查 KWin 资源类名，`find_win_by_title` 查标题，包括最小化的普通窗口。支持激活、置顶、最小化、最大化、还原和全屏，状态变化可能异步完成。
- 坐标是全局逻辑像素。移动光标和逐字输入依赖正式安装的桌面文件。按键发往当前焦点，必要时先调用 `ms.focus_win(wid)`。支持键盘、鼠标按钮和整格滚轮。按住和松开应写在同一个脚本中。结束、报错、锁屏或超时会释放脚本的虚拟设备。不能查询物理按键或调节亮度，查询返回 `nil`。
- 支持文本剪贴板、打开网址、启动程序、Bash 命令、暂停、设置和提示。其他平台的命令、路径、应用标识、快捷键及专属接口可能需要改写。

### 应用音量

在“媒体”中选增大、减小或设定应用音量。需要 Kubuntu 自带的 PipeWire Pulse 兼容服务和 `pactl`（`pulseaudio-utils`）。只修改播放流，静音状态保持不变。增减按每条流各自的音量计算，限制在 0–100%，提示显示第一条流。

默认按手势目标窗口和进程号匹配。指定程序时按桌面标识或窗口类名匹配，没有匹配窗口时可填完整可执行路径或文件名，此时只接受唯一的播放进程。窗口关闭、没有声音、流缺少可核实的进程信息或匹配有歧义时不调节。浏览器的独立音频进程、容器和沙箱应用可能无法识别，无法区分同一进程中的标签页。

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
