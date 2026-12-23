/*
 * Filename: translation_test.rs
 * Purpose: Verifies general-purpose AArch64 virtual memory mapping, translation and failure handling.
 */

use super::PagePermissions;
use crate::memory::buddy;

const TEST_VIRTUAL_ADDRESS_1: u64 = 0x8000_0000;
const TEST_VIRTUAL_ADDRESS_2: u64 = 0x8000_1000;
const TEST_VIRTUAL_ADDRESS_3: u64 = 0x8020_0000;
#[cfg(not(feature = "pi4"))]
const RAM_IDENTITY_ADDRESS: u64 = 0x4000_0000;
#[cfg(feature = "pi4")]
const RAM_IDENTITY_ADDRESS: u64 = 0x0000_0000;

const TEST_PATTERN_1: u64 = 0xA6B0_2026_CAFE_BABE;
const TEST_PATTERN_2: u64 = 0xDEAD_BEEF_1234_5678;
const TEST_PATTERN_3: u64 = 0x1234_5678_9ABC_DEF0;

fn report(name: &str, passed: bool) {
    crate::uart_puts("[MMU] ");
    crate::uart_puts(name);
    crate::uart_puts(if passed { ": PASSED\n" } else { ": FAILED\n" });
}

fn verify_transactional_allocation(physical_address: u64) -> bool {
    crate::uart_puts("\n[MMU] Testing buddy-backed page-table allocation...\n");

    const BASE: u64 = 0x8000_0000;
    #[cfg(not(feature = "pi4"))]
    const SECOND_L1_ADDRESS: u64 = 0xC000_0000;
    #[cfg(feature = "pi4")]
    const SECOND_L1_ADDRESS: u64 = 0x1_0000_0000;
    const MAPPINGS: usize = 30;
    const L2_STRIDE: u64 = 0x20_0000;

    let free_before = unsafe { buddy::free_pages() };
    let mut mapped = 0;

    for index in 0..MAPPINGS {
        let address = BASE + index as u64 * L2_STRIDE;

        if !super::map_page(address, physical_address, PagePermissions::KernelReadWrite) {
            break;
        }

        mapped += 1;
    }

    let mappings_passed = mapped == MAPPINGS;
    report("Multiple dynamically allocated L3 tables", mappings_passed);

    let second_l1_mapped = mappings_passed
        && super::map_page(
            SECOND_L1_ADDRESS,
            physical_address,
            PagePermissions::KernelReadWrite,
        );
    report("Dynamic L2 allocation", second_l1_mapped);

    let allocation_passed = mappings_passed && second_l1_mapped;
    let allocated_pages = free_before.checked_sub(unsafe { buddy::free_pages() });
    let accounting_passed = allocation_passed && allocated_pages == Some((MAPPINGS + 3) as u64);
    report("Buddy allocation accounting", accounting_passed);

    let mut cleanup_passed = true;

    if second_l1_mapped {
        cleanup_passed &= super::unmap_page(SECOND_L1_ADDRESS);
    }

    for index in 0..mapped {
        cleanup_passed &= super::unmap_page(BASE + index as u64 * L2_STRIDE);
    }

    let free_after = unsafe { buddy::free_pages() };
    let reclamation_passed = cleanup_passed && free_after == free_before;
    report(
        "Page-table reclamation restores physical pages",
        reclamation_passed,
    );

    let mappings_removed = super::translate_address(SECOND_L1_ADDRESS).is_none()
        && super::translate_address(BASE).is_none()
        && super::translate_address(BASE + (MAPPINGS - 1) as u64 * L2_STRIDE).is_none();
    report("Dynamic mapping cleanup", mappings_removed);

    allocation_passed && accounting_passed && reclamation_passed && mappings_removed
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
            unsafe {
                buddy::free_page(physical_1);
            }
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
    let mapped_1 = super::map_page(
        TEST_VIRTUAL_ADDRESS_1,
        physical_1,
        PagePermissions::KernelReadWrite,
    );
    let mapped_2 = mapped_1
        && super::map_page(
            TEST_VIRTUAL_ADDRESS_2,
            physical_2,
            PagePermissions::KernelReadWrite,
        );

    // Test 2: A mapping requiring another L3 table.
    let mapped_3 = mapped_2
        && super::map_page(
            TEST_VIRTUAL_ADDRESS_3,
            physical_3,
            PagePermissions::KernelReadWrite,
        );

    let mapping_passed = mapped_1 && mapped_2 && mapped_3;
    report("Multiple page mapping", mapping_passed);
    passed &= mapping_passed;

    if mapping_passed {
        // Test 3: Verify all three physical translations.
        let translated_1 = super::translate_address(TEST_VIRTUAL_ADDRESS_1);
        let translated_2 = super::translate_address(TEST_VIRTUAL_ADDRESS_2);
        let translated_3 = super::translate_address(TEST_VIRTUAL_ADDRESS_3);

        let translation_passed = translated_1 == Some(physical_1)
            && translated_2 == Some(physical_2)
            && translated_3 == Some(physical_3);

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

        let access_passed =
            actual_1 == TEST_PATTERN_1 && actual_2 == TEST_PATTERN_2 && actual_3 == TEST_PATTERN_3;

        report("Virtual write / physical read", access_passed);
        passed &= access_passed;

        // Test 5: Duplicate virtual mapping must be rejected.
        let duplicate_rejected = !super::map_page(
            TEST_VIRTUAL_ADDRESS_1,
            physical_2,
            PagePermissions::KernelReadWrite,
        );
        let original_preserved =
            super::translate_address(TEST_VIRTUAL_ADDRESS_1) == Some(physical_1);
        let duplicate_passed = duplicate_rejected && original_preserved;

        report("Duplicate mapping rejection", duplicate_passed);
        passed &= duplicate_passed;

        // Test 6: Translation must preserve the offset within a page.
        let offset_passed =
            super::translate_address(TEST_VIRTUAL_ADDRESS_1 + 8) == Some(physical_1 + 8);

        report("Page offset translation", offset_passed);
        passed &= offset_passed;

        // Test 7: A 4 KiB mapping must not overwrite an existing 1 GiB block.
        let block_rejected = !super::map_page(
            RAM_IDENTITY_ADDRESS,
            physical_1,
            PagePermissions::KernelReadWrite,
        );
        let block_preserved =
            super::translate_address(RAM_IDENTITY_ADDRESS) == Some(RAM_IDENTITY_ADDRESS);
        let block_passed = block_rejected && block_preserved;

        report("Existing block mapping protection", block_passed);
        passed &= block_passed;

        // Test 8: Reject unaligned virtual addresses.
        let unaligned_virtual_rejected = !super::map_page(
            TEST_VIRTUAL_ADDRESS_1 + 1,
            physical_1,
            PagePermissions::KernelReadWrite,
        );

        report(
            "Unaligned virtual address rejection",
            unaligned_virtual_rejected,
        );
        passed &= unaligned_virtual_rejected;

        // Test 9: Reject unaligned physical addresses.
        let unaligned_physical_rejected = !super::map_page(
            TEST_VIRTUAL_ADDRESS_1 + 0x2000,
            physical_1 + 1,
            PagePermissions::KernelReadWrite,
        );

        report(
            "Unaligned physical address rejection",
            unaligned_physical_rejected,
        );
        passed &= unaligned_physical_rejected;

        // Test 10: Remove all mappings and verify their absence.
        let unmapped_1 = super::unmap_page(TEST_VIRTUAL_ADDRESS_1);
        let unmapped_2 = super::unmap_page(TEST_VIRTUAL_ADDRESS_2);
        let unmapped_3 = super::unmap_page(TEST_VIRTUAL_ADDRESS_3);

        let removal_passed = unmapped_1
            && unmapped_2
            && unmapped_3
            && super::translate_address(TEST_VIRTUAL_ADDRESS_1).is_none()
            && super::translate_address(TEST_VIRTUAL_ADDRESS_2).is_none()
            && super::translate_address(TEST_VIRTUAL_ADDRESS_3).is_none();

        report("Unmapping and translation removal", removal_passed);
        passed &= removal_passed;
    } else {
        // Clean up any mappings installed before a partial setup failure.
        if mapped_1 {
            super::unmap_page(TEST_VIRTUAL_ADDRESS_1);
        }
        if mapped_2 {
            super::unmap_page(TEST_VIRTUAL_ADDRESS_2);
        }
        if mapped_3 {
            super::unmap_page(TEST_VIRTUAL_ADDRESS_3);
        }
    }

    let reuse_virtual_1 = 0x8040_0000;
    let reuse_virtual_2 = 0x8040_1000;

    let reuse_mapped_1 = super::map_page(
        reuse_virtual_1,
        physical_1,
        PagePermissions::KernelReadWrite,
    );
    let reuse_mapped_2 = reuse_mapped_1
        && super::map_page(
            reuse_virtual_2,
            physical_2,
            PagePermissions::KernelReadWrite,
        );

    let reuse_unmapped_1 = reuse_mapped_1 && super::unmap_page(reuse_virtual_1);
    let reuse_unmapped_2 = reuse_mapped_2 && super::unmap_page(reuse_virtual_2);

    let reuse_passed = reuse_mapped_1 && reuse_mapped_2 && reuse_unmapped_1 && reuse_unmapped_2;

    report("Intermediate table reclamation and reuse", reuse_passed);
    passed &= reuse_passed;

    let transactional_passed = verify_transactional_allocation(physical_1);
    passed &= transactional_passed;

    let permissions_passed = verify_read_only_permissions(physical_1);
    passed &= permissions_passed;

    let execute_never_passed = verify_execute_never(physical_1);
    passed &= execute_never_passed;

    let text_protection_passed = verify_kernel_text_protection();
    passed &= text_protection_passed;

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

fn verify_read_only_permissions(physical_address: u64) -> bool {
    const VIRTUAL_ADDRESS: u64 = 0x8400_0000;
    const ORIGINAL_VALUE: u64 = 0xA6B0_2026_CAFE_BABE;
    const ATTEMPTED_VALUE: u64 = 0xDEAD_BEEF_DEAD_BEEF;

    crate::uart_puts("\n[MMU] Testing hardware-enforced page permissions...\n");

    unsafe {
        core::ptr::write_volatile(physical_address as *mut u64, ORIGINAL_VALUE);
    }

    let mapped = super::map_page(
        VIRTUAL_ADDRESS,
        physical_address,
        PagePermissions::KernelReadOnly,
    );
    report("Kernel read-only page mapping", mapped);

    if !mapped {
        return false;
    }

    let read_value = unsafe { core::ptr::read_volatile(VIRTUAL_ADDRESS as *const u64) };

    let read_passed = read_value == ORIGINAL_VALUE;
    report("Kernel read-only page read", read_passed);

    let fault_recovered = crate::arch::aarch64::exception::write_expect_permission_fault(
        VIRTUAL_ADDRESS,
        ATTEMPTED_VALUE,
    );
    report(
        "Hardware write-permission fault and recovery",
        fault_recovered,
    );

    let physical_value = unsafe { core::ptr::read_volatile(physical_address as *const u64) };

    let write_blocked = physical_value == ORIGINAL_VALUE;
    report("Rejected write preserved physical contents", write_blocked);

    let unmapped = super::unmap_page(VIRTUAL_ADDRESS);
    report("Read-only page unmapping", unmapped);

    let removal_passed = unmapped && super::translate_address(VIRTUAL_ADDRESS).is_none();
    report("Read-only mapping removal", removal_passed);

    read_passed && fault_recovered && write_blocked && removal_passed
}

fn verify_execute_never(physical_address: u64) -> bool {
    const VIRTUAL_ADDRESS: u64 = 0x8500_0000;
    const ARM64_RET: u32 = 0xD65F03C0;

    crate::uart_puts("\n[MMU] Testing hardware-enforced execute-never permissions...\n");

    unsafe {
        core::ptr::write_volatile(physical_address as *mut u32, ARM64_RET);
        core::arch::asm!(
            "dsb ish",
            "ic iallu",
            "dsb ish",
            "isb",
            options(nostack, preserves_flags)
        );
    }

    let mapped = super::map_page(
        VIRTUAL_ADDRESS,
        physical_address,
        PagePermissions::KernelReadWrite,
    );
    report("Non-executable kernel page mapping", mapped);

    if !mapped {
        return false;
    }

    let read_passed =
        unsafe { core::ptr::read_volatile(VIRTUAL_ADDRESS as *const u32) == ARM64_RET };

    report("Non-executable page remains readable", read_passed);

    let fault_recovered =
        crate::arch::aarch64::exception::execute_expect_permission_fault(VIRTUAL_ADDRESS);
    report(
        "Hardware instruction-permission fault and recovery",
        fault_recovered,
    );

    let unmapped = super::unmap_page(VIRTUAL_ADDRESS);
    report("Execute-never page unmapping", unmapped);

    let removal_passed = unmapped && super::translate_address(VIRTUAL_ADDRESS).is_none();
    report("Execute-never mapping removal", removal_passed);

    read_passed && fault_recovered && unmapped && removal_passed
}

fn verify_kernel_text_protection() -> bool {
    let layout = crate::memory::layout::current();
    let text_address = layout.text_start;

    crate::uart_puts("\n[MMU] Testing kernel text write protection...\n");

    let mapping_valid = super::translate_address(text_address) == Some(text_address);
    report("Kernel text identity mapping", mapping_valid);

    if !mapping_valid {
        return false;
    }

    let fault_recovered = crate::arch::aarch64::exception::write_expect_permission_fault(
        text_address,
        0xDEAD_BEEF_DEAD_BEEF,
    );
    report(
        "Hardware kernel text write-protection fault",
        fault_recovered,
    );

    fault_recovered
}
