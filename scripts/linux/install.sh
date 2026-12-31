#!/bin/bash
# 把 Mousetroke 装到当前用户的目录。只有鼠标权限规则需要 sudo，由 `mousetroke setup` 说明并确认后安装。
# 用法：scripts/linux/install.sh [放有 mousetroke 和 mousetroke-settings 的文件夹]
#   不给文件夹时，先找脚本所在的文件夹，再找仓库的 target/release。
# 写入的文件（uninstall.sh 会全部删除）：
#   ~/.local/bin/mousetroke、mousetroke-settings
#   ~/.local/share/applications/org.mousetroke.Mousetroke.desktop、mousetroke-settings.desktop
#   ~/.local/share/icons/hicolor/256x256/apps/org.mousetroke.Mousetroke.png
#   /etc/udev/rules.d/70-mousetroke.rules（需要 sudo）
set -euo pipefail
say() { case "${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}" in zh*) echo "$1" ;; *) echo "$2" ;; esac; }
fail() { say "$1" "$2" >&2; exit 1; }

[ "$(id -u)" != 0 ] || fail "请用普通用户运行，不要加 sudo。" "Run this as your normal user, without sudo."
[ ! -e /usr/bin/mousetroke ] || fail "已经用安装包装过 Mousetroke。要改用脚本安装，请先运行：sudo apt remove mousetroke" "Mousetroke is already installed from the package. To use this script instead, run this first: sudo apt remove mousetroke"
here=$(cd "$(dirname "$0")" && pwd)
from=${1:-$here}
[ $# -gt 0 ] || [ -x "$here/mousetroke" ] || from=$here/../../target/release
[ -x "$from/mousetroke" ] && [ -x "$from/mousetroke-settings" ] ||
  fail "$from 里没有 mousetroke 和 mousetroke-settings。" "mousetroke and mousetroke-settings were not found in $from."
icon=$here/icon.png
[ -f "$icon" ] || icon=$here/../../crates/mousetroke-settings/icons/icon.png

missing=$(ldd "$from/mousetroke" "$from/mousetroke-settings" | sed -n 's/^\s*\(\S*\) => not found$/\1/p' | sort -u | tr '\n' ' ')
[ -z "$missing" ] || fail \
  "缺少系统库：$missing
请先运行：sudo apt install libwebkit2gtk-4.1-0 libxkbcommon0" \
  "Missing system libraries: $missing
Run this first: sudo apt install libwebkit2gtk-4.1-0 libxkbcommon0"
for tool in busctl wpctl kscreen-doctor xdg-open curl; do
  command -v $tool >/dev/null || say "提示：没有找到 $tool，部分功能不能使用。" "Note: $tool was not found; some features will not work."
done

mkdir -p ~/.local/bin
bin=$(realpath ~/.local/bin)
case "${XDG_DATA_HOME:-}" in /*) data=$XDG_DATA_HOME ;; *) data=~/.local/share ;; esac
# KWin 用 Exec 与程序的实际路径逐字比较来决定授权，所以不能加引号或参数
case "$bin" in *[!A-Za-z0-9/._@+-]*) fail "安装路径 $bin 含空格或特殊字符，KWin 无法授权输入。" "The path $bin contains spaces or special characters, so KWin cannot grant input access." ;; esac

running=
if [ -x "$bin/mousetroke" ] && "$bin/mousetroke" quit 2>/dev/null; then
  running=1
  sleep 2
fi
install -m 755 "$from/mousetroke" "$from/mousetroke-settings" "$bin/"
install -D -m 644 "$icon" "$data/icons/hicolor/256x256/apps/org.mousetroke.Mousetroke.png"
mkdir -p "$data/applications"
cat > "$data/applications/org.mousetroke.Mousetroke.desktop" <<D
[Desktop Entry]
Type=Application
Name=Mousetroke
Comment=Mouse gestures
Comment[zh_CN]=鼠标手势
Icon=org.mousetroke.Mousetroke
Exec=$bin/mousetroke
Categories=Utility;
StartupNotify=false
X-KDE-Wayland-Interfaces=org_kde_kwin_fake_input
D
# 设置窗口的图标和名称；不在菜单里出现
cat > "$data/applications/mousetroke-settings.desktop" <<D
[Desktop Entry]
Type=Application
Name=Mousetroke
Icon=org.mousetroke.Mousetroke
Exec=$bin/mousetroke-settings
NoDisplay=true
D
# 让 KWin 和菜单马上看到新的 .desktop
if command -v kbuildsycoca6 >/dev/null; then kbuildsycoca6 >/dev/null 2>&1 || true; fi
say "已安装到 $bin。" "Installed to $bin."
echo

"$bin/mousetroke" setup || say "权限设置没有完成。以后可以运行：$bin/mousetroke setup" "The permission setup was not completed. You can run this later: $bin/mousetroke setup"

if [ -n "$running" ]; then
  setsid "$bin/mousetroke" >/dev/null 2>&1 </dev/null &
  say "已重新启动 Mousetroke。" "Mousetroke was restarted."
else
  say "从应用程序菜单打开 Mousetroke 即可开始使用；开机自启在它的设置里打开。" "Open Mousetroke from the application menu to start. You can turn on autostart in its settings."
fi
