/*
 * Filename: attributes.rs
 * Purpose: Defines MAIR indices and stage-1 memory attribute configurations.
 */

pub const ATTR_NORMAL: u64 = 0;
pub const ATTR_DEVICE: u64 = 1;

pub const MAIR_NORMAL_WB: u64 = 0xFF;
pub const MAIR_DEVICE_NGNRNE: u64 = 0x00;

pub const MAIR_VALUE: u64 =
    (MAIR_NORMAL_WB << (ATTR_NORMAL * 8)) | (MAIR_DEVICE_NGNRNE << (ATTR_DEVICE * 8));
