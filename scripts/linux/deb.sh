#!/bin/bash
# 把编译好的程序打成 deb。先构建设置界面和两个程序的 release 版（见 crates/mousetroke-linux/README.md）。
# 用法：scripts/linux/deb.sh [输出文件，默认 dist/mousetroke_amd64.deb]
# 要在 Ubuntu 26.04 上运行（需要 dpkg-dev）：依赖的软件包按本机的动态库算出。
set -euo pipefail
cd "$(dirname "$0")/../.."
bin=${CARGO_TARGET_DIR:-target}/release
out=${1:-dist/mousetroke_amd64.deb}
src=scripts/linux/deb
version=$(python3 scripts/changelog.py version)

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root=$work/root
install -D -m 755 -t "$root/usr/bin" "$bin/mousetroke" "$bin/mousetroke-settings"
install -D -m 644 -t "$root/usr/share/applications" $src/*.desktop
install -D -m 644 -t "$root/usr/lib/udev/rules.d" crates/mousetroke-linux/assets/70-mousetroke.rules
install -D -m 644 crates/mousetroke-settings/icons/icon.png "$root/usr/share/icons/hicolor/256x256/apps/org.mousetroke.Mousetroke.png"
install -D -m 644 LICENSE "$root/usr/share/doc/mousetroke/copyright"
size=$(du -sk "$root" | cut -f1)

# dpkg-shlibdeps 要求当前文件夹里有 debian/control
mkdir "$work/debian"
echo 'Source: mousetroke' > "$work/debian/control"
shlibs=$(cd "$work" && dpkg-shlibdeps -O root/usr/bin/mousetroke root/usr/bin/mousetroke-settings)
shlibs=${shlibs#shlibs:Depends=}
[ -n "$shlibs" ]

install -D -m 755 -t "$root/DEBIAN" $src/postinst $src/prerm $src/postrm
sed "s/@VERSION@/$version/; s/@SIZE@/$size/; s/@SHLIBS@/$shlibs/" $src/control > "$root/DEBIAN/control"
chmod -R u=rwX,go=rX "$root"
mkdir -p "$(dirname "$out")"
dpkg-deb --root-owner-group -Zxz --build "$root" "$out"
