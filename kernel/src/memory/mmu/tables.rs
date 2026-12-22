/*
 * Filename: tables.rs
 * Purpose: Constructs and validates the initial identity-mapped AArch64 translation tables.
 */

use super::descriptors::{self, L1_BLOCK_SIZE, L2_BLOCK_SIZE};

const TABLE_ENTRIES: usize = 512;
const RAM_BASE: u64 = 0x4000_0000;

const GIC_BASE: u64 = 0x0800_0000;
const UART_BASE: u64 = 0x0900_0000;
const VIRTIO_BASE: u64 = 0x0A00_0000;

#[repr(C, align(4096))]
struct TranslationTable {
    entries: [u64; TABLE_ENTRIES],
}

static mut L1_TABLE: TranslationTable = TranslationTable { entries: [0; TABLE_ENTRIES] };
static mut L2_DEVICE_TABLE: TranslationTable = TranslationTable { entries: [0; TABLE_ENTRIES] };

fn l2_index(address: u64) -> usize {
    ((address / L2_BLOCK_SIZE) % TABLE_ENTRIES as u64) as usize
}

pub fn initialize() -> bool {
    unsafe {
        let l1 = core::ptr::addr_of_mut!(L1_TABLE);
        let l2 = core::ptr::addr_of_mut!(L2_DEVICE_TABLE);

        core::ptr::write_bytes(l1, 0, 1);
        core::ptr::write_bytes(l2, 0, 1);

        let l1_address = l1 as u64;
        let l2_address = l2 as u64;

        if l1_address % 4096 != 0 || l2_address % 4096 != 0 {
            return false;
        }

        core::ptr::write_volatile(core::ptr::addr_of_mut!((*l1).entries[0]), descriptors::table_descriptor(l2_address));
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*l1).entries[1]), descriptors::ram_block(RAM_BASE));

        for address in [GIC_BASE, UART_BASE, VIRTIO_BASE] {
            let index = l2_index(address);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*l2).entries[index]), descriptors::device_block(address));
        }

        crate::uart_puts("[MMU] L1 table: ");
        crate::uart_put_hex(l1_address);
        crate::uart_puts("\n[MMU] L2 device table: ");
        crate::uart_put_hex(l2_address);
        crate::uart_puts("\n");

        crate::uart_puts("[MMU] RAM identity map: ");
        crate::uart_put_hex(RAM_BASE);
        crate::uart_puts(" - ");
        crate::uart_put_hex(RAM_BASE + L1_BLOCK_SIZE);
        crate::uart_puts("\n");

        for address in [GIC_BASE, UART_BASE, VIRTIO_BASE] {
            crate::uart_puts("[MMU] Device identity map: ");
            crate::uart_put_hex(address);
            crate::uart_puts("\n");
        }
    }

    true
}

pub fn validate() -> bool {
    unsafe {
        let l1 = core::ptr::addr_of!(L1_TABLE);
        let l2 = core::ptr::addr_of!(L2_DEVICE_TABLE);

        let l1_address = l1 as u64;
        let l2_address = l2 as u64;

        if l1_address & 0xFFF != 0 || l2_address & 0xFFF != 0 {
            return false;
        }

        let l1_entry_0 = core::ptr::read_volatile(core::ptr::addr_of!((*l1).entries[0]));
        let l1_entry_1 = core::ptr::read_volatile(core::ptr::addr_of!((*l1).entries[1]));

        // A valid table descriptor must have type bits 0b11.
        if l1_entry_0 & 0b11 != 0b11 {
            return false;
        }

        // The table descriptor must point to our L2 table.
        if l1_entry_0 & descriptors::OUTPUT_ADDRESS_MASK != l2_address {
            return false;
        }

        // A valid L1 block descriptor must have type bits 0b01.
        if l1_entry_1 & 0b11 != 0b01 {
            return false;
        }

        // Verify the RAM output address and memory attributes.
        if l1_entry_1 & descriptors::L1_BLOCK_ADDRESS_MASK != RAM_BASE {
            return false;
        }

        if (l1_entry_1 >> 2) & 0b111 != super::attributes::ATTR_NORMAL {
            return false;
        }

        if (l1_entry_1 >> 8) & 0b11 != 0b11 || l1_entry_1 & (1 << 10) == 0 {
            return false;
        }

        // Verify each MMIO block independently.
        for address in [GIC_BASE, UART_BASE, VIRTIO_BASE] {
            let entry = core::ptr::read_volatile(core::ptr::addr_of!((*l2).entries[l2_index(address)]));

            if entry & 0b11 != 0b01 {
                return false;
            }

            if entry & descriptors::L2_BLOCK_ADDRESS_MASK != address {
                return false;
            }

            if (entry >> 2) & 0b111 != super::attributes::ATTR_DEVICE {
                return false;
            }

            if entry & (1 << 53) == 0 || entry & (1 << 54) == 0 {
                return false;
            }

            if entry & (1 << 10) == 0 {
                return false;
            }
        }
    }

    crate::uart_puts("[MMU] Table descriptor type: verified\n");
    crate::uart_puts("[MMU] RAM block address and attributes: verified\n");
    crate::uart_puts("[MMU] MMIO block addresses and attributes: verified\n");
    crate::uart_puts("[MMU] Execute-never permissions: verified\n");

    true
}

pub fn root_address() -> u64 {
    core::ptr::addr_of!(L1_TABLE) as u64
}