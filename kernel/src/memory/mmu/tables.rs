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

fn pool_index(address: u64) -> Option<usize> {
    let base = core::ptr::addr_of!(TABLE_POOL) as u64;
    let table_size = core::mem::size_of::<TranslationTable>() as u64;
    let offset = address.checked_sub(base)?;

    if offset >= table_size * MAX_TABLES as u64 || offset % table_size != 0 {
        return None;
    }

    Some((offset / table_size) as usize)
}

unsafe fn release_table(address: u64) -> bool {
    let index = match pool_index(address) {
        Some(index) => index,
        None => return false,
    };

    let used = core::ptr::addr_of_mut!(TABLE_POOL_USED).cast::<bool>();
    let slot = unsafe { used.add(index) };

    if !unsafe { core::ptr::read_volatile(slot) } {
        return false;
    }

    unsafe { core::ptr::write_volatile(slot, false); }
    true
}

unsafe fn table_is_empty(table: *const TranslationTable) -> bool {
    for index in 0..TABLE_ENTRIES {
        if unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*table).entries[index])) } != 0 {
            return false;
        }
    }

    true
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
        let l1_slot = core::ptr::addr_of_mut!((*root).entries[l1_index(virtual_address)]);
        let mut allocated_l2 = None;
        let mut allocated_l3 = None;

        let l1_entry = core::ptr::read_volatile(l1_slot);

        let l2 = if l1_entry == 0 {
            let address = match allocate_table() {
                Some(address) => address,
                None => return false,
            };

            allocated_l2 = Some(address);
            core::ptr::write_volatile(l1_slot, descriptors::table_descriptor(address));
            table_at(address)
        } else if l1_entry & 0b11 == 0b11 {
            table_at(l1_entry & descriptors::OUTPUT_ADDRESS_MASK)
        } else {
            return false;
        };

        let l2_slot = core::ptr::addr_of_mut!((*l2).entries[l2_index(virtual_address)]);
        let l2_entry = core::ptr::read_volatile(l2_slot);

        let l3 = if l2_entry == 0 {
            let address = match allocate_table() {
                Some(address) => address,
                None => {
                    if let Some(l2_address) = allocated_l2 {
                        core::ptr::write_volatile(l1_slot, 0);
                        release_table(l2_address);
                    }
                    return false;
                }
            };

            allocated_l3 = Some(address);
            core::ptr::write_volatile(l2_slot, descriptors::table_descriptor(address));
            table_at(address)
        } else if l2_entry & 0b11 == 0b11 {
            table_at(l2_entry & descriptors::OUTPUT_ADDRESS_MASK)
        } else {
            if let Some(l2_address) = allocated_l2 {
                core::ptr::write_volatile(l1_slot, 0);
                release_table(l2_address);
            }
            return false;
        };

        let l3_slot = core::ptr::addr_of_mut!((*l3).entries[l3_index(virtual_address)]);

        if core::ptr::read_volatile(l3_slot) != 0 {
            if let Some(l3_address) = allocated_l3 {
                core::ptr::write_volatile(l2_slot, 0);
                release_table(l3_address);
            }

            if let Some(l2_address) = allocated_l2 {
                core::ptr::write_volatile(l1_slot, 0);
                release_table(l2_address);
            }

            return false;
        }

        core::ptr::write_volatile(l3_slot, descriptors::ram_page(physical_address, permissions));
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

    let mut reclaim_l3 = None;
    let mut reclaim_l2 = None;

    unsafe {
        let root = core::ptr::addr_of_mut!(L1_TABLE);
        let l1_entry = core::ptr::read_volatile(core::ptr::addr_of!((*root).entries[l1_index(virtual_address)]));

        if l1_entry & 0b11 != 0b11 {
            return false;
        }

        let l2_address = l1_entry & descriptors::OUTPUT_ADDRESS_MASK;
        let l2 = table_at(l2_address);
        let l2_entry = core::ptr::read_volatile(core::ptr::addr_of!((*l2).entries[l2_index(virtual_address)]));

        if l2_entry & 0b11 != 0b11 {
            return false;
        }

        let l3_address = l2_entry & descriptors::OUTPUT_ADDRESS_MASK;
        let l3 = table_at(l3_address);
        let entry_pointer = core::ptr::addr_of_mut!((*l3).entries[l3_index(virtual_address)]);

        if core::ptr::read_volatile(entry_pointer) & 0b11 != 0b11 {
            return false;
        }

        core::ptr::write_volatile(entry_pointer, 0);

        if table_is_empty(l3) && pool_index(l3_address).is_some() {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*l2).entries[l2_index(virtual_address)]), 0);
            reclaim_l3 = Some(l3_address);

            if table_is_empty(l2) && pool_index(l2_address).is_some() {
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*root).entries[l1_index(virtual_address)]), 0);
                reclaim_l2 = Some(l2_address);
            }
        }
    }

    // Remove cached translations before making table memory reusable.
    super::tlb::invalidate_all();

    unsafe {
        if let Some(address) = reclaim_l3 {
            release_table(address);
        }

        if let Some(address) = reclaim_l2 {
            release_table(address);
        }
    }

    true
}