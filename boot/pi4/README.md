# Raspberry Pi 4 boot files

Build the Pi desktop/debug image from the project root with `./build-pi4.sh`. The
script builds the `pi4,desktop` Cargo features and converts the ELF into the raw
`kernel8.img` expected by the
Raspberry Pi 4 firmware. It does not modify or format any USB device.

Copy `kernel8.img` to the root of the existing FAT32 boot partition. Merge the
settings in `config.txt` into that partition's existing `config.txt`; do not replace
the firmware files or delete its existing device-tree files.

The Pi build uses the firmware-provided FDT pointer, starts at `0x80000`, configures
the BCM2711 mini-UART on GPIO14/15, and requests a 1280x720 HDMI framebuffer through
the property mailbox. The allocator intentionally manages only the first 1 GiB of
physical RAM during this bring-up stage.

The default `cargo build` and `./run.sh` remain the QEMU/virtio build. To rebuild the
QEMU image after building Pi, run `cd kernel && cargo build` as before.

For a Pi mobile profile without the on-screen boot log console, build with
`cd kernel && cargo build --release --no-default-features --features pi4,mobile`.
