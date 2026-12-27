#!/bin/bash
# 在 QEMU 里用真实内核跑输入守护的测试；不碰本机鼠标，不需要 root 或 KVM。
# 需要 qemu-system-x86_64、busybox（静态）和一个内置 evdev/uinput 的内核。
# 用法：scripts/linux/kernel-test.sh [vmlinuz]
set -euo pipefail
cd "$(dirname "$0")/../.."
kernel=${1:-$(ls /boot/vmlinuz-* | sort -V | tail -1)}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
test=$(cargo test -p mousetroke-linux --test guard_kernel --no-run --message-format=json 2>/dev/null \
  | sed -n 's/.*"executable":"\([^"]*guard_kernel[^"]*\)".*/\1/p' | tail -1)
root=$work/root
mkdir -p "$root"/{bin,dev,proc,sys}
cp "$(command -v busybox)" "$root/bin/busybox"
# 去掉调试信息：内存盘放不下时解压会中断，执行时报 Text file busy
strip -o "$root/guard_test" "$test"
ldd "$test" | grep -o '/[^ ]*' | while read -r lib; do mkdir -p "$root$(dirname "$lib")"; cp -L "$lib" "$root$lib"; done
cat > "$root/init" <<'I'
#!/bin/busybox sh
/bin/busybox mount -t devtmpfs d /dev; /bin/busybox mount -t sysfs s /sys; /bin/busybox mount -t proc p /proc
echo 1 > /proc/sys/kernel/printk # 免得内核消息插进测试输出
echo BOOTED
MOUSETROKE_KERNEL_TEST=1 /guard_test
/bin/busybox poweroff -f
I
chmod +x "$root/init"
(cd "$root" && find . | busybox cpio -o -H newc 2>/dev/null | gzip -1) > "$work/initrd.gz"
accel=tcg
[ -w /dev/kvm ] && accel=kvm
# 不要 QEMU 自带的 PS/2 鼠标，否则独占数量对不上
# 默认的虚拟 CPU 没有 AVX，而 GitHub runner 装的是 amd64v3 软件包，busybox 一启动就崩溃
timeout 180 qemu-system-x86_64 -accel $accel -cpu max -machine q35,i8042=off -m 1024 -smp 2 -nographic -no-reboot \
  -kernel "$kernel" -initrd "$work/initrd.gz" -append 'console=ttyS0 earlyprintk=ttyS0 panic=1' > "$work/log" 2>&1 || true
# 以测试程序自己打印的汇总行为准，不看退出码
if grep -q "^全部 [0-9]* 项通过" "$work/log"; then
  sed -n '/BOOTED/,$p' "$work/log"
else
  # 失败时给出完整的启动过程，不然看不出虚拟机停在哪里
  cat "$work/log"
  echo "内核测试没有通过：$kernel，加速 $accel，$(qemu-system-x86_64 --version | head -1)" >&2
  exit 1
fi
