#!/bin/bash
# 真的安装、重装、卸载一次，检查文件、依赖和鼠标权限规则。会改动系统，只在 CI 或临时环境里用 root 运行。
# 用法：scripts/linux/deb-test.sh <deb 文件>
set -euo pipefail
deb=$(realpath "$1")
cd "$(dirname "$0")/../.."
rule=/usr/lib/udev/rules.d/70-mousetroke.rules
old=/etc/udev/rules.d/70-mousetroke.rules
files=(/usr/bin/mousetroke /usr/bin/mousetroke-settings "$rule"
  /usr/share/applications/{org.mousetroke.Mousetroke,mousetroke-settings}.desktop
  /usr/share/icons/hicolor/256x256/apps/org.mousetroke.Mousetroke.png)
fail() { echo "失败：$1" >&2; exit 1; }
# 容器里没有 udev，跳过实际授权的检查
granted() { udevadm info -q property -n /dev/uinput | grep -q '^CURRENT_TAGS=.*:uaccess:'; }
udev=
if udevadm control --ping 2>/dev/null && { modprobe uinput || true; [ -e /dev/uinput ]; }; then udev=1; fi
export DEBIAN_FRONTEND=noninteractive

[ "$(dpkg-deb -f "$deb" Version)" = "$(python3 scripts/changelog.py version)" ] || fail "版本号不对"
udevadm verify crates/mousetroke-linux/assets/70-mousetroke.rules

mkdir -p "$(dirname $old)"
cp crates/mousetroke-linux/assets/70-mousetroke.rules "$old" # 模拟脚本版留下的规则
apt-get install -y --no-install-recommends "$deb"
for f in "${files[@]}"; do [ -f "$f" ] || fail "缺少 $f"; done
[ ! -e "$old" ] || fail "没有清理脚本版的规则"
mousetroke --help | grep -F "$(dpkg-deb -f "$deb" Version)" || fail "程序不能运行"
! ldd /usr/bin/mousetroke /usr/bin/mousetroke-settings | grep 'not found' || fail "缺少系统库"
[ -z "$udev" ] || granted || fail "规则没有生效"

echo '# 用户改过' > "$old"
apt-get install -y --reinstall --no-install-recommends "$deb"
[ -e "$old" ] || fail "删掉了用户改过的规则"
rm "$old"
if [ -n "$udev" ]; then # 让包里的规则重新生效，否则下面检查不出卸载有没有撤销
  udevadm control --reload
  udevadm trigger --action=change --sysname-match=uinput
  udevadm settle
  granted || fail "规则没有重新生效"
fi

apt-get remove -y mousetroke
for f in "${files[@]}"; do [ ! -e "$f" ] || fail "没有删除 $f"; done
[ -z "$udev" ] || ! granted || fail "权限没有撤销"
echo "通过${udev:+（含规则生效与撤销）}"
