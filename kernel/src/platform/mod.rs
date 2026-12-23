/*
 * Filename: mod.rs
 * Purpose: Provides compile-time platform memory and MMIO layout constants.
 */

#[cfg(feature = "pi4")]
pub mod bcm2711;

#[cfg(feature = "pi4")]
pub const RAM_BASE: u64 = 0x0000_0000;
#[cfg(not(feature = "pi4"))]
pub const RAM_BASE: u64 = 0x4000_0000;

pub const RAM_SIZE: u64 = 0x4000_0000;
pub const RAM_END: u64 = RAM_BASE + RAM_SIZE;

#[cfg(feature = "pi4")]
pub const RAM_L1_INDEX: usize = 0;
#[cfg(not(feature = "pi4"))]
pub const RAM_L1_INDEX: usize = 1;

#[cfg(feature = "pi4")]
pub const DEVICE_L1_INDEX: usize = 3;
#[cfg(not(feature = "pi4"))]
pub const DEVICE_L1_INDEX: usize = 0;

#[cfg(feature = "pi4")]
pub const DEVICE_MAPPINGS: &[u64] = &[0xFE00_0000, 0xFE20_0000];
#[cfg(not(feature = "pi4"))]
pub const DEVICE_MAPPINGS: &[u64] = &[0x0800_0000, 0x0900_0000, 0x0A00_0000];
