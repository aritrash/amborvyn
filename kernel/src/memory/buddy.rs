/*
 * Filename: buddy.rs
 * Purpose: Initializes and manages Amborvyn's physical page allocator.
 */

use core::ptr::NonNull;
use the_buddy_system::{Buddy, Page};

use super::map::MemoryRegion;

pub const PAGE_SIZE: u64 = 4096;
pub const ARENA_BASE: u64 = crate::platform::RAM_BASE;
pub const ARENA_SIZE: u64 = 0x4000_0000;
pub const ARENA_PAGES: usize = (ARENA_SIZE / PAGE_SIZE) as usize;
pub const NR_PAGE_ORDERS: usize = 11;

static mut PAGE_DESCRIPTORS: [Page; ARENA_PAGES] = [Page::EMPTY; ARENA_PAGES];
static mut ALLOCATOR: Buddy<'static, u64, NR_PAGE_ORDERS> = Buddy::uninit();

pub fn initialize(available: &[Option<MemoryRegion>], count: usize) -> bool {
    crate::uart_puts("\n[BUDDY] Initializing physical page allocator...\n");

    if count > available.len() {
        crate::uart_puts("[BUDDY] Invalid free-range count\n");
        return false;
    }

    let expected_pages = match available[..count]
        .iter()
        .flatten()
        .try_fold(0u64, |total, region| {
            total.checked_add(region.size / PAGE_SIZE)
        }) {
        Some(pages) => pages,
        None => {
            crate::uart_puts("[BUDDY] Free-page accounting overflow\n");
            return false;
        }
    };

    let descriptor_bytes = core::mem::size_of::<Page>() * ARENA_PAGES;

    crate::uart_puts("[BUDDY] Descriptor size: ");
    crate::uart_put_hex(core::mem::size_of::<Page>() as u64);
    crate::uart_puts(" bytes\n[BUDDY] Descriptor storage: ");
    crate::uart_put_hex(descriptor_bytes as u64);
    crate::uart_puts(" bytes\n");

    let descriptors =
        unsafe { NonNull::new_unchecked(core::ptr::addr_of_mut!(PAGE_DESCRIPTORS).cast::<Page>()) };

    let allocator = unsafe { &mut *core::ptr::addr_of_mut!(ALLOCATOR) };

    if unsafe { allocator.init(descriptors, ARENA_PAGES, ARENA_BASE, PAGE_SIZE) }.is_err() {
        crate::uart_puts("[BUDDY] Descriptor initialization failed\n");
        return false;
    }

    crate::uart_puts("[BUDDY] Page descriptors initialized\n");

    let ranges = available[..count]
        .iter()
        .flatten()
        .filter_map(|region| region.end().map(|end| (region.base, end)));

    if allocator.free_ranges(ranges).is_err() {
        crate::uart_puts("[BUDDY] Failed to import free ranges\n");
        return false;
    }

    crate::uart_puts("[BUDDY] Free ranges imported\n");

    if allocator.validate().is_err() {
        crate::uart_puts("[BUDDY] Allocator validation failed\n");
        return false;
    }

    let free_before = allocator.nr_free();

    match allocator.alloc_pages(0) {
        Ok(address) => {
            crate::uart_puts("[BUDDY] Allocated physical page: ");
            crate::uart_put_hex(address);
            crate::uart_puts("\n");

            if allocator.nr_free() != free_before - 1 {
                crate::uart_puts("[BUDDY] Allocation accounting mismatch\n");
                return false;
            }

            if allocator.free_pages(address, 0).is_err() {
                crate::uart_puts("[BUDDY] Page deallocation failed\n");
                return false;
            }

            if allocator.nr_free() != free_before {
                crate::uart_puts("[BUDDY] Deallocation accounting mismatch\n");
                return false;
            }

            if allocator.validate().is_err() {
                crate::uart_puts("[BUDDY] Post-test validation failed\n");
                return false;
            }

            crate::uart_puts("[BUDDY] Allocation/deallocation test passed\n");
        }
        Err(_) => {
            crate::uart_puts("[BUDDY] Physical page allocation failed\n");
            return false;
        }
    }

    if allocator.nr_free() as u64 != expected_pages {
        crate::uart_puts("[BUDDY] Free-page accounting mismatch\n");
        crate::uart_puts("[BUDDY] Expected: ");
        crate::uart_put_hex(expected_pages);
        crate::uart_puts("\n[BUDDY] Actual: ");
        crate::uart_put_hex(allocator.nr_free() as u64);
        crate::uart_puts("\n");
        return false;
    }

    crate::uart_puts("[BUDDY] Physical memory accounting verified\n");

    crate::uart_puts("[BUDDY] Free pages: ");
    crate::uart_put_hex(allocator.nr_free() as u64);
    crate::uart_puts("\n[BUDDY] Managed pages: ");
    crate::uart_put_hex(allocator.managed_pages() as u64);
    crate::uart_puts("\n[BUDDY] Allocator validation successful\n");

    true
}

/*
 * Allocate one physical page.
 *
 * SAFETY:
 * The allocator must be initialized, and calls must be serialized.
 */
pub unsafe fn allocate_page() -> Option<u64> {
    let allocator = unsafe { &mut *core::ptr::addr_of_mut!(ALLOCATOR) };
    allocator.alloc_pages(0).ok()
}

/*
 * Return one previously allocated physical page.
 *
 * SAFETY:
 * The address must be a valid order-0 allocation returned by allocate_page(),
 * and calls must be serialized.
 */
pub unsafe fn free_page(address: u64) -> bool {
    let allocator = unsafe { &mut *core::ptr::addr_of_mut!(ALLOCATOR) };
    allocator.free_pages(address, 0).is_ok()
}

/*
 * Return the current number of free physical pages.
 *
 * SAFETY:
 * The allocator must be initialized, and calls must be serialized with
 * allocation and deallocation operations.
 */
pub unsafe fn free_pages() -> u64 {
    let allocator = unsafe { &*core::ptr::addr_of!(ALLOCATOR) };
    allocator.nr_free() as u64
}

/// Allocate a physically contiguous block of 2^order pages.
///
/// # Safety
/// The buddy allocator must be initialized, and all allocator access must be serialized.
pub unsafe fn allocate_pages(order: u8) -> Option<u64> {
    let allocator = unsafe { &mut *core::ptr::addr_of_mut!(ALLOCATOR) };
    allocator.alloc_pages(order).ok()
}

/// Free a physically contiguous block previously returned by allocate_pages.
///
/// # Safety
/// The address and order must match a live allocation, and all allocator access must be serialized.
pub unsafe fn free_pages_order(address: u64, order: u8) -> bool {
    let allocator = unsafe { &mut *core::ptr::addr_of_mut!(ALLOCATOR) };
    allocator.free_pages(address, order).is_ok()
}
