#!/usr/bin/env bash
set -euo pipefail

DIR="$(cd "$(dirname "$0")" && pwd)"
ESP="$DIR/build/esp"
EDK2_CODE="/opt/homebrew/share/qemu/edk2-aarch64-code.fd"
ACCEL="${NIXA_ACCEL:-tcg}"
DISPLAY_MODE="${NIXA_DISPLAY:-cocoa}"

if [[ ! -f "$ESP/EFI/BOOT/BOOTAA64.EFI" || ! -f "$ESP/kernel.elf" ]]; then
  echo "NixaOS image not found. Run 'make esp' first."
  exit 1
fi

CPU_FLAG="cortex-a72"
if [[ "$ACCEL" == "hvf" ]]; then
  CPU_FLAG="host"
fi

echo "==> Booting NixaOS 1.0 Aurora (accel=$ACCEL, cpu=$CPU_FLAG, ramfb)..."
exec qemu-system-aarch64 \
  -machine virt \
  -accel "$ACCEL" \
  -cpu "$CPU_FLAG" \
  -m 1024M \
  -smp 2 \
  -drive if=pflash,format=raw,readonly=on,file="$EDK2_CODE" \
  -drive format=raw,file=fat:rw:"$ESP" \
  -device ramfb \
  -device virtio-tablet-pci \
  -device virtio-keyboard-pci \
  -net none \
  -serial stdio \
  -display "$DISPLAY_MODE" \
  "$@"
