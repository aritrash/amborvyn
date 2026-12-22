/*
 * Filename: translation_test.rs
 * Purpose: Verifies general-purpose AArch64 virtual memory mapping, translation and failure handling.
 */

use crate::memory::buddy;
use super::PagePermissions;

const TEST_VIRTUAL_ADDRESS_1: u64 = 0x8000_0000;
const TEST_VIRTUAL_ADDRESS_2: u64 = 0x8000_1000;
const TEST_VIRTUAL_ADDRESS_3: u64 = 0x8020_0000;
const RAM_IDENTITY_ADDRESS: u64 = 0x4000_0000;

const TEST_PATTERN_1: u64 = 0xA6B0_2026_CAFE_BABE;
const TEST_PATTERN_2: u64 = 0xDEAD_BEEF_1234_5678;
const TEST_PATTERN_3: u64 = 0x1234_5678_9ABC_DEF0;

fn report(name: &str, passed: bool) {
    crate::uart_puts("[MMU] ");
    crate::uart_puts(name);
    crate::uart_puts(if passed { ": PASSED\n" } else { ": FAILED\n" });
}

pub fn run() -> bool {
    crate::uart_puts("\n[MMU] Starting general-purpose mapping tests...\n");

    let physical_1 = match unsafe { buddy::allocate_page() } {
        Some(address) => address,
        None => return false,
    };

    let physical_2 = match unsafe { buddy::allocate_page() } {
        Some(address) => address,
        None => {
            unsafe { buddy::free_page(physical_1); }
            return false;
        }
    };

    let physical_3 = match unsafe { buddy::allocate_page() } {
        Some(address) => address,
        None => {
            unsafe {
                buddy::free_page(physical_1);
                buddy::free_page(physical_2);
            }
            return false;
        }
    };

    let mut passed = true;

    crate::uart_puts("[MMU] Physical page 1: ");
    crate::uart_put_hex(physical_1);
    crate::uart_puts("\n[MMU] Physical page 2: ");
    crate::uart_put_hex(physical_2);
    crate::uart_puts("\n[MMU] Physical page 3: ");
    crate::uart_put_hex(physical_3);
    crate::uart_puts("\n");

    // Test 1: Multiple pages in the same L3 table.
    let mapped_1 = super::map_page(TEST_VIRTUAL_ADDRESS_1, physical_1, PagePermissions::KernelReadWrite);
    let mapped_2 = mapped_1 && super::map_page(TEST_VIRTUAL_ADDRESS_2, physical_2, PagePermissions::KernelReadWrite);

    // Test 2: A mapping requiring another L3 table.
    let mapped_3 = mapped_2 && super::map_page(TEST_VIRTUAL_ADDRESS_3, physical_3, PagePermissions::KernelReadWrite);

    let mapping_passed = mapped_1 && mapped_2 && mapped_3;
    report("Multiple page mapping", mapping_passed);
    passed &= mapping_passed;

    if mapping_passed {
        // Test 3: Verify all three physical translations.
        let translated_1 = super::translate_address(TEST_VIRTUAL_ADDRESS_1);
        let translated_2 = super::translate_address(TEST_VIRTUAL_ADDRESS_2);
        let translated_3 = super::translate_address(TEST_VIRTUAL_ADDRESS_3);

        let translation_passed = translated_1 == Some(physical_1) && translated_2 == Some(physical_2) && translated_3 == Some(physical_3);

        crate::uart_puts("[MMU] Translation 1: ");
        crate::uart_put_hex(translated_1.unwrap_or(0));
        crate::uart_puts("\n[MMU] Translation 2: ");
        crate::uart_put_hex(translated_2.unwrap_or(0));
        crate::uart_puts("\n[MMU] Translation 3: ");
        crate::uart_put_hex(translated_3.unwrap_or(0));
        crate::uart_puts("\n");

        report("Translation verification", translation_passed);
        passed &= translation_passed;

        // Test 4: Verify writes through virtual addresses.
        unsafe {
            core::ptr::write_volatile(TEST_VIRTUAL_ADDRESS_1 as *mut u64, TEST_PATTERN_1);
            core::ptr::write_volatile(TEST_VIRTUAL_ADDRESS_2 as *mut u64, TEST_PATTERN_2);
            core::ptr::write_volatile(TEST_VIRTUAL_ADDRESS_3 as *mut u64, TEST_PATTERN_3);
        }

        let actual_1 = unsafe { core::ptr::read_volatile(physical_1 as *const u64) };
        let actual_2 = unsafe { core::ptr::read_volatile(physical_2 as *const u64) };
        let actual_3 = unsafe { core::ptr::read_volatile(physical_3 as *const u64) };

        let access_passed = actual_1 == TEST_PATTERN_1 && actual_2 == TEST_PATTERN_2 && actual_3 == TEST_PATTERN_3;

        report("Virtual write / physical read", access_passed);
        passed &= access_passed;

        // Test 5: Duplicate virtual mapping must be rejected.
        let duplicate_rejected = !super::map_page(TEST_VIRTUAL_ADDRESS_1, physical_2, PagePermissions::KernelReadWrite);
        let original_preserved = super::translate_address(TEST_VIRTUAL_ADDRESS_1) == Some(physical_1);
        let duplicate_passed = duplicate_rejected && original_preserved;

        report("Duplicate mapping rejection", duplicate_passed);
        passed &= duplicate_passed;

        // Test 6: Translation must preserve the offset within a page.
        let offset_passed = super::translate_address(TEST_VIRTUAL_ADDRESS_1 + 8) == Some(physical_1 + 8);

        report("Page offset translation", offset_passed);
        passed &= offset_passed;

        // Test 7: A 4 KiB mapping must not overwrite an existing 1 GiB block.
        let block_rejected = !super::map_page(RAM_IDENTITY_ADDRESS, physical_1, PagePermissions::KernelReadWrite);
        let block_preserved = super::translate_address(RAM_IDENTITY_ADDRESS) == Some(RAM_IDENTITY_ADDRESS);
        let block_passed = block_rejected && block_preserved;

        report("Existing block mapping protection", block_passed);
        passed &= block_passed;

        // Test 8: Reject unaligned virtual addresses.
        let unaligned_virtual_rejected = !super::map_page(TEST_VIRTUAL_ADDRESS_1 + 1, physical_1, PagePermissions::KernelReadWrite);

        report("Unaligned virtual address rejection", unaligned_virtual_rejected);
        passed &= unaligned_virtual_rejected;

        // Test 9: Reject unaligned physical addresses.
        let unaligned_physical_rejected = !super::map_page(TEST_VIRTUAL_ADDRESS_1 + 0x2000, physical_1 + 1, PagePermissions::KernelReadWrite);

        report("Unaligned physical address rejection", unaligned_physical_rejected);
        passed &= unaligned_physical_rejected;

        // Test 10: Remove all mappings and verify their absence.
        let unmapped_1 = super::unmap_page(TEST_VIRTUAL_ADDRESS_1);
        let unmapped_2 = super::unmap_page(TEST_VIRTUAL_ADDRESS_2);
        let unmapped_3 = super::unmap_page(TEST_VIRTUAL_ADDRESS_3);

        let removal_passed = unmapped_1 && unmapped_2 && unmapped_3 && super::translate_address(TEST_VIRTUAL_ADDRESS_1).is_none() && super::translate_address(TEST_VIRTUAL_ADDRESS_2).is_none() && super::translate_address(TEST_VIRTUAL_ADDRESS_3).is_none();

        report("Unmapping and translation removal", removal_passed);
        passed &= removal_passed;
    } else {
        // Clean up any mappings installed before a partial setup failure.
        if mapped_1 { super::unmap_page(TEST_VIRTUAL_ADDRESS_1); }
        if mapped_2 { super::unmap_page(TEST_VIRTUAL_ADDRESS_2); }
        if mapped_3 { super::unmap_page(TEST_VIRTUAL_ADDRESS_3); }
    }

    unsafe {
        buddy::free_page(physical_1);
        buddy::free_page(physical_2);
        buddy::free_page(physical_3);
    }

    crate::uart_puts(if passed {
        "\n[MMU] All general-purpose mapping tests passed\n"
    } else {
        "\n[MMU] General-purpose mapping tests failed\n"
    });

    passed
}