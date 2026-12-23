/*
 * Filename: build.rs
 * Purpose: Selects the platform linker script without changing the default QEMU build.
 */

use std::path::PathBuf;

fn main() {
    let pi4 = std::env::var_os("CARGO_FEATURE_PI4").is_some();
    let script_name = if pi4 { "linker-pi4.ld" } else { "linker.ld" };
    let script = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap()).join(script_name);
    println!("cargo:rustc-link-arg=-T{}", script.display());
    println!("cargo:rerun-if-changed={}", script.display());
    println!("cargo:rerun-if-changed=../boot/aarch64/boot.S");
    println!("cargo:rerun-if-changed=../boot/aarch64/boot-pi4.S");
}
