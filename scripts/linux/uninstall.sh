#!/bin/bash
# 卸载 Mousetroke：退出程序，删除 install.sh 写入的全部文件和开机自启，撤销鼠标权限（需要 sudo）。
# 配置和日志默认保留；`uninstall.sh --purge` 一并删除。
set -euo pipefail
say() { case "${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}" in zh*) echo "$1" ;; *) echo "$2" ;; esac; }

[ "$(id -u)" != 0 ] || { say "请用普通用户运行，不要加 sudo。" "Run this as your normal user, without sudo." >&2; exit 1; }
# 与程序一致，不认相对路径：否则会删到当前文件夹里的东西
absolute() { case "$1" in /*) echo "$1" ;; *) echo "$2" ;; esac; }
data=$(absolute "${XDG_DATA_HOME:-}" ~/.local/share)
config=$(absolute "${XDG_CONFIG_HOME:-}" ~/.config)
state=$(absolute "${XDG_STATE_HOME:-}" ~/.local/state)
cache=$(absolute "${XDG_CACHE_HOME:-}" ~/.cache)
runtime=$(absolute "${XDG_RUNTIME_DIR:-}" "/run/user/$(id -u)")

~/.local/bin/mousetroke quit 2>/dev/null || true
pkill -u "$(id -u)" -x mousetroke-sett || true # 进程名最多 15 个字符
rm -f ~/.local/bin/mousetroke ~/.local/bin/mousetroke-settings \
  "$data/applications/org.mousetroke.Mousetroke.desktop" "$data/applications/mousetroke-settings.desktop" \
  "$data/icons/hicolor/256x256/apps/org.mousetroke.Mousetroke.png" \
  "$config/autostart/org.mousetroke.Mousetroke.desktop"
rm -rf "$runtime/mousetroke"
if command -v kbuildsycoca6 >/dev/null; then kbuildsycoca6 >/dev/null 2>&1 || true; fi

if [ "${1:-}" = --purge ]; then
  rm -rf ~/.config/mousetroke "$state/mousetroke" "$data/dev.mousetroke.settings" "$cache/dev.mousetroke.settings" "$cache/mousetroke-settings"
  say "已删除程序、配置和日志。" "Removed the programs, configuration and logs."
else
  say "已删除程序。配置保留在 ~/.config/mousetroke，日志在 $state/mousetroke；加 --purge 可一并删除。" \
    "Removed the programs. Configuration is kept in ~/.config/mousetroke and logs in $state/mousetroke; use --purge to delete them too."
fi

rule=/etc/udev/rules.d/70-mousetroke.rules
[ -e $rule ] || exit 0
undo='set -e
rm -f /etc/udev/rules.d/70-mousetroke.rules
udevadm control --reload
udevadm trigger --action=change --subsystem-match=input
udevadm trigger --action=change --sysname-match=uinput
udevadm settle
# 已经给出的访问权限还留在设备文件上：现有规则不再授权的，去掉给本用户的那一条
if command -v setfacl >/dev/null; then
  for device in /dev/uinput /dev/input/event*; do
    info=$(udevadm info -q property -n "$device" || true)
    case "$device $info" in /dev/uinput*|*ID_INPUT_MOUSE=1*) ;; *) continue ;; esac
    case "$info" in *CURRENT_TAGS=*:uaccess:*) ;; *) setfacl -x "u:$SUDO_UID" "$device" ;; esac
  done
fi'
echo
say "撤销鼠标权限需要 sudo，将运行：" "Undoing the mouse permission needs sudo. It will run:"
printf '%s\n' "$undo" | sed '1d; /^#/d; s/^/  /'
if sudo sh -c "$undo"; then
  command -v setfacl >/dev/null || say "重启后权限完全撤销。" "The permission is fully revoked after a restart."
  say "鼠标权限已撤销。" "The mouse permission was revoked."
else
  say "没有撤销鼠标权限。以后可以再次运行本脚本，或手动删除 $rule。" "The mouse permission was not revoked. Run this script again later, or delete $rule yourself."
  exit 1
fi
