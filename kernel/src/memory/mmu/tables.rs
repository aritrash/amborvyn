/*
 * Filename: tables.rs
 * Purpose: Constructs and validates AArch64 identity mappings with section-aware kernel memory permissions.
 */

use super::descriptors::{self, L1_BLOCK_SIZE, L2_BLOCK_SIZE};

const TABLE_ENTRIES: usize = 512;
const RAM_BASE: u64 = crate::platform::RAM_BASE;
const ADDRESS_SPACE_SIZE: u64 = 1 << 39;
const TEST_VIRTUAL_ADDRESS: u64 = 0x8000_0000;
const PAGE_SIZE: u64 = descriptors::PAGE_SIZE;
const MAX_KERNEL_L3_TABLES: usize = 32;

#[repr(C, align(4096))]
struct TranslationTable {
    entries: [u64; TABLE_ENTRIES],
}

static mut L1_TABLE: TranslationTable = TranslationTable {
    entries: [0; TABLE_ENTRIES],
};
static mut L2_DEVICE_TABLE: TranslationTable = TranslationTable {
    entries: [0; TABLE_ENTRIES],
};
static mut RAM_L2_TABLE_ADDRESS: u64 = 0;

fn l2_index(address: u64) -> usize {
    ((address / L2_BLOCK_SIZE) % TABLE_ENTRIES as u64) as usize
}

fn l1_index(address: u64) -> usize {
    ((address >> 30) & 0x1FF) as usize
}

fn l3_index(address: u64) -> usize {
    ((address >> 12) & 0x1FF) as usize
}

fn kernel_page_permissions(
    address: u64,
    layout: &crate::memory::layout::KernelLayout,
) -> descriptors::PagePermissions {
    if address >= layout.text_start && address < layout.text_end {
        descriptors::PagePermissions::KernelReadOnlyExecute
    } else if address >= layout.rodata_start && address < layout.rodata_end {
        descriptors::PagePermissions::KernelReadOnly
    } else {
        descriptors::PagePermissions::KernelReadWrite
    }
}

unsafe fn allocate_table() -> Option<u64> {
    let address = unsafe { crate::memory::buddy::allocate_page()? };

    if address & (PAGE_SIZE - 1) != 0 {
        unsafe {
            crate::memory::buddy::free_page(address);
        }
        return None;
    }

    unsafe {
        core::ptr::write_bytes(address as *mut u8, 0, PAGE_SIZE as usize);
    }

    Some(address)
}

unsafe fn release_table(address: u64) -> bool {
    if address == 0 || address & (PAGE_SIZE - 1) != 0 {
        return false;
    }

    unsafe { crate::memory::buddy::free_page(address) }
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

/*
 * Construct permanent L3 tables for every 2 MiB block overlapping the kernel.
 *
 * All tables are allocated and populated before their descriptors are published.
 * If allocation fails, every previously allocated table is returned to the buddy allocator.
 */
fn install_kernel_l3_tables(
    ram_l2_address: u64,
    layout: &crate::memory::layout::KernelLayout,
) -> bool {
    if layout.start < RAM_BASE
        || layout.end > RAM_BASE + L1_BLOCK_SIZE
        || layout.start >= layout.end
    {
        crate::uart_puts("[MMU] Kernel image lies outside the supported RAM mapping\n");
        return false;
    }

    let first_block = layout.start & !(L2_BLOCK_SIZE - 1);

    let end_block = match layout.end.checked_add(L2_BLOCK_SIZE - 1) {
        Some(address) => address & !(L2_BLOCK_SIZE - 1),
        None => return false,
    };

    let table_count = ((end_block - first_block) / L2_BLOCK_SIZE) as usize;

    if table_count == 0 || table_count > MAX_KERNEL_L3_TABLES {
        crate::uart_puts("[MMU] Kernel L3 table requirement exceeds capacity\n");
        return false;
    }

    let mut addresses = [0u64; MAX_KERNEL_L3_TABLES];

    crate::uart_puts("[MMU] Preparing kernel section mappings...\n");
    crate::uart_puts("[MMU] Kernel image: ");
    crate::uart_put_hex(layout.start);
    crate::uart_puts(" - ");
    crate::uart_put_hex(layout.end);
    crate::uart_puts("\n[MMU] Splitting overlapping 2 MiB RAM blocks into 4 KiB pages\n");

    for index in 0..table_count {
        let address = match unsafe { allocate_table() } {
            Some(address) => address,
            None => {
                crate::uart_puts("[MMU] L3 allocation failed; rolling back allocated tables\n");

                for allocated in addresses[..index].iter().copied() {
                    unsafe {
                        release_table(allocated);
                    }
                }

                return false;
            }
        };

        let block_base = first_block + index as u64 * L2_BLOCK_SIZE;
        let table = unsafe { table_at(address) };

        for page_index in 0..TABLE_ENTRIES {
            let physical_address = block_base + page_index as u64 * PAGE_SIZE;
            let permissions = kernel_page_permissions(physical_address, layout);
            let descriptor = descriptors::ram_page(physical_address, permissions);

            unsafe {
                core::ptr::write_volatile(
                    core::ptr::addr_of_mut!((*table).entries[page_index]),
                    descriptor,
                );
            }
        }

        addresses[index] = address;

        crate::uart_puts("[MMU] Prepared L3 table for 2 MiB region: ");
        crate::uart_put_hex(block_base);
        crate::uart_puts(" | Table: ");
        crate::uart_put_hex(address);
        crate::uart_puts("\n");
    }

    // Publish the completed L3 tables in the RAM L2 hierarchy.
    let ram_l2 = unsafe { table_at(ram_l2_address) };

    for index in 0..table_count {
        let block_base = first_block + index as u64 * L2_BLOCK_SIZE;
        let slot = unsafe { core::ptr::addr_of_mut!((*ram_l2).entries[l2_index(block_base)]) };

        unsafe {
            core::ptr::write_volatile(slot, descriptors::table_descriptor(addresses[index]));
        }
    }

    crate::uart_puts("[MMU] Kernel L3 tables installed: ");
    crate::uart_put_hex(table_count as u64);
    crate::uart_puts(" (");
    crate::uart_put_hex((table_count * TABLE_ENTRIES) as u64);
    crate::uart_puts(" page descriptors)\n");

    crate::uart_puts(
        "[MMU] Kernel permissions: .text=RO+X, .rodata=RO+XN, .data/.bss/.stack=RW+XN\n",
    );

    true
}

pub fn map_page(
    virtual_address: u64,
    physical_address: u64,
    permissions: descriptors::PagePermissions,
) -> bool {
    if virtual_address >= ADDRESS_SPACE_SIZE
        || virtual_address & (PAGE_SIZE - 1) != 0
        || physical_address & (PAGE_SIZE - 1) != 0
        || physical_address & !descriptors::OUTPUT_ADDRESS_MASK != 0
    {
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
                        let _ = release_table(l2_address);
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
                let _ = release_table(l2_address);
            }
            return false;
        };

        let l3_slot = core::ptr::addr_of_mut!((*l3).entries[l3_index(virtual_address)]);

        if core::ptr::read_volatile(l3_slot) != 0 {
            if let Some(l3_address) = allocated_l3 {
                core::ptr::write_volatile(l2_slot, 0);
                let _ = release_table(l3_address);
            }

            if let Some(l2_address) = allocated_l2 {
                core::ptr::write_volatile(l1_slot, 0);
                let _ = release_table(l2_address);
            }

            return false;
        }

        core::ptr::write_volatile(
            l3_slot,
            descriptors::ram_page(physical_address, permissions),
        );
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

        if l1_address & 0xFFF != 0 || l2_address & 0xFFF != 0 {
            return false;
        }

        if core::ptr::read_volatile(core::ptr::addr_of!(RAM_L2_TABLE_ADDRESS)) != 0 {
            crate::uart_puts("[MMU] RAM L2 table already initialized\n");
            return false;
        }

        // Install the permanent platform MMIO mapping hierarchy.
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*l1).entries[crate::platform::DEVICE_L1_INDEX]),
            descriptors::table_descriptor(l2_address),
        );

        for address in crate::platform::DEVICE_MAPPINGS.iter().copied() {
            let index = l2_index(address);
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*l2).entries[index]),
                descriptors::device_block(address),
            );
        }

        crate::uart_puts("[MMU] L1 table: ");
        crate::uart_put_hex(l1_address);
        crate::uart_puts("\n[MMU] L2 device table: ");
        crate::uart_put_hex(l2_address);
        crate::uart_puts("\n");

        for address in crate::platform::DEVICE_MAPPINGS.iter().copied() {
            crate::uart_puts("[MMU] Device identity mapping prepared: ");
            crate::uart_put_hex(address);
            crate::uart_puts(" (2 MiB, Device-nGnRnE, XN)\n");
        }

        // Allocate and populate the permanent RAM L2 table.
        let ram_l2_address = match allocate_table() {
            Some(address) => address,
            None => {
                crate::uart_puts("[MMU] RAM L2 table allocation failed\n");
                return false;
            }
        };

        let ram_l2 = table_at(ram_l2_address);

        for index in 0..TABLE_ENTRIES {
            let address = RAM_BASE + index as u64 * L2_BLOCK_SIZE;

            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*ram_l2).entries[index]),
                descriptors::ram_l2_block(address),
            );
        }

        crate::uart_puts("[MMU] RAM L2 table allocated: ");
        crate::uart_put_hex(ram_l2_address);
        crate::uart_puts("\n[MMU] Prepared 512 identity-mapped RAM blocks (2 MiB each, RW+XN)\n");

        // Refine the kernel-containing blocks before publishing the RAM hierarchy.
        let layout = crate::memory::layout::current();

        if !crate::memory::layout::validate(&layout)
            || !install_kernel_l3_tables(ram_l2_address, &layout)
        {
            crate::uart_puts("[MMU] Kernel mapping construction failed; releasing RAM L2 table\n");
            let _ = release_table(ram_l2_address);
            return false;
        }

        // Publish the complete RAM hierarchy only after successful construction.
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*l1).entries[crate::platform::RAM_L1_INDEX]),
            descriptors::table_descriptor(ram_l2_address),
        );
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(RAM_L2_TABLE_ADDRESS),
            ram_l2_address,
        );

        crate::uart_puts("[MMU] RAM L1 descriptor installed successfully\n");
        crate::uart_puts("[MMU] RAM identity map: ");
        crate::uart_put_hex(RAM_BASE);
        crate::uart_puts(" - ");
        crate::uart_put_hex(RAM_BASE + L1_BLOCK_SIZE);
        crate::uart_puts("\n");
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

        let device_l1_entry = core::ptr::read_volatile(core::ptr::addr_of!((*l1).entries[crate::platform::DEVICE_L1_INDEX]));
        let ram_l1_entry = core::ptr::read_volatile(core::ptr::addr_of!((*l1).entries[crate::platform::RAM_L1_INDEX]));

        // Verify the permanent platform MMIO table descriptor.
        if device_l1_entry & 0b11 != 0b11 || device_l1_entry & descriptors::OUTPUT_ADDRESS_MASK != l2_address {
            return false;
        }

        // Verify the permanent RAM L2 table descriptor.
        if ram_l1_entry & 0b11 != 0b11 {
            return false;
        }

        let ram_l2_address = core::ptr::read_volatile(core::ptr::addr_of!(RAM_L2_TABLE_ADDRESS));

        if ram_l2_address == 0
            || ram_l2_address & 0xFFF != 0
            || ram_l1_entry & descriptors::OUTPUT_ADDRESS_MASK != ram_l2_address
        {
            return false;
        }

        let ram_l2 = table_at(ram_l2_address);
        let layout = crate::memory::layout::current();

        if !crate::memory::layout::validate(&layout) {
            return false;
        }

        let first_kernel_block = layout.start & !(L2_BLOCK_SIZE - 1);

        let end_kernel_block = match layout.end.checked_add(L2_BLOCK_SIZE - 1) {
            Some(address) => address & !(L2_BLOCK_SIZE - 1),
            None => return false,
        };

        let table_count = ((end_kernel_block - first_kernel_block) / L2_BLOCK_SIZE) as usize;

        if table_count == 0 || table_count > MAX_KERNEL_L3_TABLES {
            return false;
        }

        // Verify all 512 RAM entries, including the kernel's finer-grained mappings.
        for index in 0..TABLE_ENTRIES {
            let entry = core::ptr::read_volatile(core::ptr::addr_of!((*ram_l2).entries[index]));
            let block_base = RAM_BASE + index as u64 * L2_BLOCK_SIZE;

            if block_base >= first_kernel_block && block_base < end_kernel_block {
                if entry & 0b11 != 0b11 {
                    return false;
                }

                let l3_address = entry & descriptors::OUTPUT_ADDRESS_MASK;

                if l3_address == 0 || l3_address & 0xFFF != 0 {
                    return false;
                }

                let l3 = table_at(l3_address);

                for page_index in 0..TABLE_ENTRIES {
                    let page_address = block_base + page_index as u64 * PAGE_SIZE;
                    let permissions = kernel_page_permissions(page_address, &layout);
                    let expected = descriptors::ram_page(page_address, permissions);
                    let actual =
                        core::ptr::read_volatile(core::ptr::addr_of!((*l3).entries[page_index]));

                    if actual != expected {
                        crate::uart_puts("[MMU] Kernel page descriptor mismatch at: ");
                        crate::uart_put_hex(page_address);
                        crate::uart_puts("\n");
                        return false;
                    }
                }
            } else if entry != descriptors::ram_l2_block(block_base) {
                crate::uart_puts("[MMU] Ordinary RAM block descriptor mismatch at: ");
                crate::uart_put_hex(block_base);
                crate::uart_puts("\n");
                return false;
            }
        }

        // Verify each MMIO block independently.
        for address in crate::platform::DEVICE_MAPPINGS.iter().copied() {
            let entry =
                core::ptr::read_volatile(core::ptr::addr_of!((*l2).entries[l2_index(address)]));

            if entry & 0b11 != 0b01 || entry & descriptors::L2_BLOCK_ADDRESS_MASK != address {
                return false;
            }

            if (entry >> 2) & 0b111 != super::attributes::ATTR_DEVICE {
                return false;
            }

            if entry & (1 << 53) == 0 || entry & (1 << 54) == 0 || entry & (1 << 10) == 0 {
                return false;
            }
        }
    }

    crate::uart_puts("[MMU] L1 table and permanent table descriptors: verified\n");
    crate::uart_puts("[MMU] All 512 RAM regions: verified\n");
    crate::uart_puts("[MMU] Kernel 4 KiB identity mappings: verified\n");
    crate::uart_puts("[MMU] Kernel text: read-only and executable\n");
    crate::uart_puts("[MMU] Kernel rodata: read-only and execute-never\n");
    crate::uart_puts("[MMU] Kernel data/BSS/stack: read-write and execute-never\n");
    crate::uart_puts("[MMU] Ordinary RAM: read-write and execute-never\n");
    crate::uart_puts("[MMU] Platform MMIO mappings: verified\n");

    true
}

pub fn root_address() -> u64 {
    core::ptr::addr_of!(L1_TABLE) as u64
}

pub fn map_test_page(physical_address: u64) -> bool {
    map_page(
        TEST_VIRTUAL_ADDRESS,
        physical_address,
        descriptors::PagePermissions::KernelReadWrite,
    )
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
        let l1_entry = core::ptr::read_volatile(core::ptr::addr_of!(
            (*root).entries[l1_index(virtual_address)]
        ));

        if l1_entry & 1 == 0 {
            return None;
        }

        if l1_entry & 0b11 == 0b01 {
            return Some(
                (l1_entry & descriptors::L1_BLOCK_ADDRESS_MASK)
                    | (virtual_address & (L1_BLOCK_SIZE - 1)),
            );
        }

        let l2 = table_at(l1_entry & descriptors::OUTPUT_ADDRESS_MASK);
        let l2_entry = core::ptr::read_volatile(core::ptr::addr_of!(
            (*l2).entries[l2_index(virtual_address)]
        ));

        if l2_entry & 1 == 0 {
            return None;
        }

        if l2_entry & 0b11 == 0b01 {
            return Some(
                (l2_entry & descriptors::L2_BLOCK_ADDRESS_MASK)
                    | (virtual_address & (L2_BLOCK_SIZE - 1)),
            );
        }

        let l3 = table_at(l2_entry & descriptors::OUTPUT_ADDRESS_MASK);
        let l3_entry = core::ptr::read_volatile(core::ptr::addr_of!(
            (*l3).entries[l3_index(virtual_address)]
        ));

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

    // Permanent kernel mappings must never be removed by the dynamic mapping API.
    let layout = crate::memory::layout::current();
    let protected_start = layout.start & !(L2_BLOCK_SIZE - 1);

    let protected_end = match layout.end.checked_add(L2_BLOCK_SIZE - 1) {
        Some(address) => address & !(L2_BLOCK_SIZE - 1),
        None => return false,
    };

    if virtual_address >= protected_start && virtual_address < protected_end {
        return false;
    }

    let mut reclaim_l3 = None;
    let mut reclaim_l2 = None;

    unsafe {
        let root = core::ptr::addr_of_mut!(L1_TABLE);
        let l1_slot = core::ptr::addr_of_mut!((*root).entries[l1_index(virtual_address)]);
        let l1_entry = core::ptr::read_volatile(l1_slot);

        if l1_entry & 0b11 != 0b11 {
            return false;
        }

        let l2_address = l1_entry & descriptors::OUTPUT_ADDRESS_MASK;
        let l2 = table_at(l2_address);
        let l2_slot = core::ptr::addr_of_mut!((*l2).entries[l2_index(virtual_address)]);
        let l2_entry = core::ptr::read_volatile(l2_slot);

        if l2_entry & 0b11 != 0b11 {
            return false;
        }

        let l3_address = l2_entry & descriptors::OUTPUT_ADDRESS_MASK;
        let l3 = table_at(l3_address);
        let l3_slot = core::ptr::addr_of_mut!((*l3).entries[l3_index(virtual_address)]);

        if core::ptr::read_volatile(l3_slot) & 0b11 != 0b11 {
            return false;
        }

        core::ptr::write_volatile(l3_slot, 0);

        if table_is_empty(l3) {
            core::ptr::write_volatile(l2_slot, 0);
            reclaim_l3 = Some(l3_address);

            let permanent_l2 = core::ptr::addr_of!(L2_DEVICE_TABLE) as u64;
            let permanent_ram_l2 =
                core::ptr::read_volatile(core::ptr::addr_of!(RAM_L2_TABLE_ADDRESS));

            if l2_address != permanent_l2 && l2_address != permanent_ram_l2 && table_is_empty(l2) {
                core::ptr::write_volatile(l1_slot, 0);
                reclaim_l2 = Some(l2_address);
            }
        }
    }

    // Invalidate cached translations before returning table pages to the allocator.
    super::tlb::invalidate_all();

    unsafe {
        if let Some(address) = reclaim_l3 {
            if !release_table(address) {
                return false;
            }
        }

        if let Some(address) = reclaim_l2 {
            if !release_table(address) {
                return false;
            }
        }
    }

    true
}
