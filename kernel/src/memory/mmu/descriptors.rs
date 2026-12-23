/*
 * Filename: descriptors.rs
 * Purpose: Defines AArch64 stage-1 translation-table descriptor encodings and page permissions.
 */

use super::attributes::{ATTR_DEVICE, ATTR_NORMAL};

const VALID: u64 = 1 << 0;
const TABLE: u64 = 1 << 1;
const BLOCK: u64 = 0b01;

const ATTR_INDEX_SHIFT: u64 = 2;
const AP_SHIFT: u64 = 6;
const INNER_SHAREABLE: u64 = 0b11 << 8;
const ACCESS_FLAG: u64 = 1 << 10;
const PXN: u64 = 1 << 53;
const UXN: u64 = 1 << 54;

pub const PHYSICAL_ADDRESS_MASK: u64 = 0x0000_0FFF_FFFF_FFFF;
pub const OUTPUT_ADDRESS_MASK: u64 = PHYSICAL_ADDRESS_MASK & !0xFFF;
pub const L1_BLOCK_ADDRESS_MASK: u64 = PHYSICAL_ADDRESS_MASK & !((1 << 30) - 1);
pub const L2_BLOCK_ADDRESS_MASK: u64 = PHYSICAL_ADDRESS_MASK & !((1 << 21) - 1);

pub const L1_BLOCK_SIZE: u64 = 1 << 30;
pub const L2_BLOCK_SIZE: u64 = 1 << 21;
pub const PAGE_SIZE: u64 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PagePermissions {
    KernelReadWrite,
    KernelReadOnly,
    KernelReadExecute,
    KernelReadOnlyExecute,
    UserReadWrite,
    UserReadOnly,
}

const fn page_access_permissions(permissions: PagePermissions) -> u64 {
    match permissions {
        PagePermissions::KernelReadWrite | PagePermissions::KernelReadExecute => 0b00 << AP_SHIFT,
        PagePermissions::KernelReadOnly | PagePermissions::KernelReadOnlyExecute => {
            0b10 << AP_SHIFT
        }
        PagePermissions::UserReadWrite => 0b01 << AP_SHIFT,
        PagePermissions::UserReadOnly => 0b11 << AP_SHIFT,
    }
}

const fn page_execute_permissions(permissions: PagePermissions) -> u64 {
    match permissions {
        PagePermissions::KernelReadExecute | PagePermissions::KernelReadOnlyExecute => UXN,
        _ => PXN | UXN,
    }
}

pub const fn table_descriptor(address: u64) -> u64 {
    (address & OUTPUT_ADDRESS_MASK) | VALID | TABLE
}

pub const fn ram_block(address: u64) -> u64 {
    (address & L1_BLOCK_ADDRESS_MASK)
        | VALID
        | BLOCK
        | (ATTR_NORMAL << ATTR_INDEX_SHIFT)
        | INNER_SHAREABLE
        | ACCESS_FLAG
        | UXN
}

pub const fn device_block(address: u64) -> u64 {
    (address & L2_BLOCK_ADDRESS_MASK)
        | VALID
        | BLOCK
        | (ATTR_DEVICE << ATTR_INDEX_SHIFT)
        | ACCESS_FLAG
        | PXN
        | UXN
}

pub const fn ram_page(address: u64, permissions: PagePermissions) -> u64 {
    (address & OUTPUT_ADDRESS_MASK)
        | VALID
        | TABLE
        | (ATTR_NORMAL << ATTR_INDEX_SHIFT)
        | page_access_permissions(permissions)
        | INNER_SHAREABLE
        | ACCESS_FLAG
        | page_execute_permissions(permissions)
}

pub const fn ram_l2_block(address: u64) -> u64 {
    (address & L2_BLOCK_ADDRESS_MASK)
        | VALID
        | BLOCK
        | (ATTR_NORMAL << ATTR_INDEX_SHIFT)
        | INNER_SHAREABLE
        | ACCESS_FLAG
        | PXN
        | UXN
}
