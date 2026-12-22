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

const MAX_TABLES: usize = 32;
const ADDRESS_SPACE_SIZE: u64 = 1 << 39;
const TEST_VIRTUAL_ADDRESS: u64 = 0x8000_0000;
const PAGE_SIZE: u64 = descriptors::PAGE_SIZE;

#[repr(C, align(4096))]
struct TranslationTable {
    entries: [u64; TABLE_ENTRIES],
}

static mut L1_TABLE: TranslationTable = TranslationTable { entries: [0; TABLE_ENTRIES] };
static mut L2_DEVICE_TABLE: TranslationTable = TranslationTable { entries: [0; TABLE_ENTRIES] };
static mut TABLE_POOL: [TranslationTable; MAX_TABLES] = [const { TranslationTable { entries: [0; TABLE_ENTRIES] } }; MAX_TABLES];
static mut TABLE_POOL_USED: [bool; MAX_TABLES] = [false; MAX_TABLES];

fn l2_index(address: u64) -> usize {
    ((address / L2_BLOCK_SIZE) % TABLE_ENTRIES as u64) as usize
}

fn l1_index(address: u64) -> usize {
    ((address >> 30) & 0x1FF) as usize
}

fn l3_index(address: u64) -> usize {
    ((address >> 12) & 0x1FF) as usize
}

unsafe fn allocate_table() -> Option<u64> {
    let used = core::ptr::addr_of_mut!(TABLE_POOL_USED).cast::<bool>();
    let pool = core::ptr::addr_of_mut!(TABLE_POOL);

    for index in 0..MAX_TABLES {
        let slot = unsafe { used.add(index) };
        if unsafe { core::ptr::read_volatile(slot) } {
            continue;
        }

        unsafe {
            core::ptr::write_volatile(slot, true);
            let table = pool.cast::<TranslationTable>().add(index);
            core::ptr::write_bytes(table, 0, 1);
            return Some(table as u64);
        }
    }

    None
}

unsafe fn table_at(address: u64) -> *mut TranslationTable {
    address as *mut TranslationTable
}

unsafe fn get_or_create_table(parent: *mut TranslationTable, index: usize) -> Option<*mut TranslationTable> {
    let entry_pointer = unsafe { core::ptr::addr_of_mut!((*parent).entries[index]) };
    let entry = unsafe { core::ptr::read_volatile(entry_pointer) };

    if entry & 1 == 0 {
        let address = unsafe { allocate_table()? };
        unsafe { core::ptr::write_volatile(entry_pointer, descriptors::table_descriptor(address)) };
        return Some(unsafe { table_at(address) });
    }

    if entry & 0b11 != 0b11 {
        return None;
    }

    Some(unsafe { table_at(entry & descriptors::OUTPUT_ADDRESS_MASK) })
}

pub fn map_page(virtual_address: u64, physical_address: u64, permissions: descriptors::PagePermissions) -> bool {
    if virtual_address >= ADDRESS_SPACE_SIZE || virtual_address & (PAGE_SIZE - 1) != 0 || physical_address & (PAGE_SIZE - 1) != 0 || physical_address & !descriptors::OUTPUT_ADDRESS_MASK != 0 {
        return false;
    }

    unsafe {
        let root = core::ptr::addr_of_mut!(L1_TABLE);
        let l2 = match get_or_create_table(root, l1_index(virtual_address)) {
            Some(table) => table,
            None => return false,
        };

        let l3 = match get_or_create_table(l2, l2_index(virtual_address)) {
            Some(table) => table,
            None => return false,
        };

        let entry_pointer = core::ptr::addr_of_mut!((*l3).entries[l3_index(virtual_address)]);

        if core::ptr::read_volatile(entry_pointer) != 0 {
            return false;
        }

        core::ptr::write_volatile(entry_pointer, descriptors::ram_page(physical_address, permissions));
    }

    super::tlb::invalidate_all();
    true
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

pub fn map_test_page(physical_address: u64) -> bool {
    map_page(TEST_VIRTUAL_ADDRESS, physical_address, descriptors::PagePermissions::KernelReadWrite)
}

pub fn unmap_test_page() -> bool {
    unmap_page(TEST_VIRTUAL_ADDRESS)
}

pub const fn test_virtual_address() -> u64 {
    TEST_VIRTUAL_ADDRESS
}

pub fn translate_address(virtual_address: u64) -> Option<u64> {
    if virtual_address >= ADDRESS_SPACE_SIZE {
        return None;
    }

    unsafe {
        let root = core::ptr::addr_of!(L1_TABLE);
        let l1_entry = core::ptr::read_volatile(core::ptr::addr_of!((*root).entries[l1_index(virtual_address)]));

        if l1_entry & 1 == 0 {
            return None;
        }

        if l1_entry & 0b11 == 0b01 {
            return Some((l1_entry & descriptors::L1_BLOCK_ADDRESS_MASK) | (virtual_address & (descriptors::L1_BLOCK_SIZE - 1)));
        }

        let l2 = table_at(l1_entry & descriptors::OUTPUT_ADDRESS_MASK);
        let l2_entry = core::ptr::read_volatile(core::ptr::addr_of!((*l2).entries[l2_index(virtual_address)]));

        if l2_entry & 1 == 0 {
            return None;
        }

        if l2_entry & 0b11 == 0b01 {
            return Some((l2_entry & descriptors::L2_BLOCK_ADDRESS_MASK) | (virtual_address & (descriptors::L2_BLOCK_SIZE - 1)));
        }

        let l3 = table_at(l2_entry & descriptors::OUTPUT_ADDRESS_MASK);
        let l3_entry = core::ptr::read_volatile(core::ptr::addr_of!((*l3).entries[l3_index(virtual_address)]));

        if l3_entry & 0b11 != 0b11 {
            return None;
        }

        Some((l3_entry & descriptors::OUTPUT_ADDRESS_MASK) | (virtual_address & (PAGE_SIZE - 1)))
    }
}

pub fn unmap_page(virtual_address: u64) -> bool {
    if virtual_address >= ADDRESS_SPACE_SIZE || virtual_address & (PAGE_SIZE - 1) != 0 {
        return false;
    }

    unsafe {
        let root = core::ptr::addr_of_mut!(L1_TABLE);
        let l1_entry = core::ptr::read_volatile(core::ptr::addr_of!((*root).entries[l1_index(virtual_address)]));

        if l1_entry & 0b11 != 0b11 {
            return false;
        }

        let l2 = table_at(l1_entry & descriptors::OUTPUT_ADDRESS_MASK);
        let l2_entry = core::ptr::read_volatile(core::ptr::addr_of!((*l2).entries[l2_index(virtual_address)]));

        if l2_entry & 0b11 != 0b11 {
            return false;
        }

        let l3 = table_at(l2_entry & descriptors::OUTPUT_ADDRESS_MASK);
        let entry_pointer = core::ptr::addr_of_mut!((*l3).entries[l3_index(virtual_address)]);

        if core::ptr::read_volatile(entry_pointer) & 0b11 != 0b11 {
            return false;
        }

        core::ptr::write_volatile(entry_pointer, 0);
    }

    super::tlb::invalidate_all();
    true
}