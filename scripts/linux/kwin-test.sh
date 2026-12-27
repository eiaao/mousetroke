#!/bin/bash
# 在虚拟 KWin 里跑脚本桥的测试。会话总线、运行目录和显示都是临时的，不影响正在使用的桌面，不需要 root。
# 需要 kwin_wayland（6.6 或更高）、dbus-run-session，以及 konsole 或 foot（用来提供一个窗口）。
# 用法：scripts/linux/kwin-test.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
MOUSETROKE_TEST=$(cargo test -p mousetroke-linux --test kwin_bridge --no-run --message-format=json 2>/dev/null \
  | sed -n 's/.*"executable":"\([^"]*kwin_bridge[^"]*\)".*/\1/p' | tail -1)
MOUSETROKE_APP=$(command -v konsole || command -v foot)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export MOUSETROKE_TEST MOUSETROKE_APP HOME=$work XDG_RUNTIME_DIR=$work XDG_CURRENT_DESKTOP=KDE LIBGL_ALWAYS_SOFTWARE=1
unset DISPLAY WAYLAND_DISPLAY XDG_CONFIG_HOME XDG_DATA_HOME XDG_CACHE_HOME
dbus-run-session -- bash -c '
  # KWin 退出后重新启动，和 Plasma 会话一样
  (while :; do
    rm -f "$HOME"/wayland-test*
    kwin_wayland --virtual --no-lockscreen --socket wayland-test >"$HOME/kwin.log" 2>&1 &
    echo $! >"$HOME/kwin.pid"; wait $!; sleep 0.3
  done) & loop=$!
  # 中途按 Ctrl+C 也要停下，不能留下不断重启 KWin 的循环
  trap "kill $loop; kill \$(cat \"$HOME/kwin.pid\") 2>/dev/null" EXIT
  trap "exit 130" INT TERM HUP
  for _ in {1..100}; do [ -S "$HOME/wayland-test" ] && break; sleep 0.1; done
  WAYLAND_DISPLAY=wayland-test QT_QPA_PLATFORM=wayland "$MOUSETROKE_APP" >/dev/null 2>&1 &
  MOUSETROKE_KWIN_TEST=$HOME/kwin.pid "$MOUSETROKE_TEST"; result=$?
  [ $result = 0 ] || tail -5 "$HOME/kwin.log"
  exit $result'
