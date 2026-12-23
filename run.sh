#!/usr/bin/env bash
#
# Filename: run.sh
# Purpose: Launches Amborvyn in QEMU with configurable virtual device profiles.
#

set -euo pipefail

ROOT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
KERNEL="$ROOT_DIR/kernel/target/aarch64-unknown-none/debug/amborvyn-kernel"

DEVICE_TYPE="phone"
WIDTH=1080
HEIGHT=2400
DISPLAY="-display gtk"
GPU="-device virtio-gpu-device,xres=${WIDTH},yres=${HEIGHT}"

usage() {
    echo "Usage: $0 [--devicetype=TYPE]"
    echo
    echo "Available device types:"
    echo "  phone           1080 x 2400 (default)"
    echo "  nodisplay       Headless UART-only mode"
    echo "  tablets12u      2960 x 1848"
    echo "  tabletipadpro   2752 x 2064"
}

for ARG in "$@"; do
    case "$ARG" in
        --devicetype=*)
            DEVICE_TYPE="${ARG#*=}"
            ;;
        --help|-h)
            usage
            exit 0
            ;;
        *)
            echo "[ERROR] Unknown argument: $ARG"
            usage
            exit 1
            ;;
    esac
done

case "$DEVICE_TYPE" in
    phone)
        WIDTH=1080
        HEIGHT=2400
        GPU="-device virtio-gpu-device,xres=${WIDTH},yres=${HEIGHT}"
        ;;
    nodisplay)
        DISPLAY="-display none"
        GPU=""
        ;;
    tablets12u)
        WIDTH=2960
        HEIGHT=1848
        GPU="-device virtio-gpu-device,xres=${WIDTH},yres=${HEIGHT}"
        ;;
    tabletipadpro)
        WIDTH=2752
        HEIGHT=2064
        GPU="-device virtio-gpu-device,xres=${WIDTH},yres=${HEIGHT}"
        ;;
    *)
        echo "[ERROR] Unsupported device type: $DEVICE_TYPE"
        usage
        exit 1
        ;;
esac

if [[ ! -f "$KERNEL" ]]; then
    echo "[ERROR] Kernel binary not found: $KERNEL"
    echo "[INFO] Build it first using: cd kernel && cargo build"
    exit 1
fi

echo "[AMBORVYN] Starting QEMU"
echo "[AMBORVYN] Device type: $DEVICE_TYPE"

if [[ "$DEVICE_TYPE" != "nodisplay" ]]; then
    echo "[AMBORVYN] Resolution: ${WIDTH}x${HEIGHT}"
else
    echo "[AMBORVYN] Running headless (UART only)"
fi

exec qemu-system-aarch64 \
    -machine virt \
    -cpu cortex-a72 \
    -smp 4 \
    -m 1G \
    -drive if=none,id=amborvyn_disk,format=raw,file="$ROOT_DIR/storage/amborvyn-data.img" \
    -device virtio-blk-device,drive=amborvyn_disk \
    $GPU \
    $DISPLAY \
    -serial stdio \
    -monitor none \
    -no-reboot \
    -no-shutdown \
    -device loader,file="$KERNEL",cpu-num=0