#!/usr/bin/env bash
# Filename: build-pi4.sh
# Purpose: Builds the dedicated Raspberry Pi 4 kernel image without changing the QEMU build.

set -euo pipefail
ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
KERNEL_DIR="$ROOT_DIR/kernel"
ELF="$KERNEL_DIR/target/aarch64-unknown-none/release/amborvyn-kernel"
OUTPUT="$ROOT_DIR/kernel8.img"

cd "$KERNEL_DIR"
cargo build --release --no-default-features --features pi4,desktop

OBJCOPY="${OBJCOPY:-}"
if [[ -z "$OBJCOPY" ]]; then
    for candidate in llvm-objcopy rust-objcopy aarch64-linux-gnu-objcopy; do
        if command -v "$candidate" >/dev/null 2>&1; then OBJCOPY="$candidate"; break; fi
    done
fi

if [[ -z "$OBJCOPY" ]]; then
    echo "[ERROR] No compatible objcopy found. Install llvm-objcopy or binutils-aarch64-linux-gnu." >&2
    exit 1
fi

"$OBJCOPY" -O binary "$ELF" "$OUTPUT"
echo "[AMBORVYN] Raspberry Pi 4 image created: $OUTPUT"
echo "[AMBORVYN] Copy kernel8.img to the root of the existing FAT32 boot partition."
