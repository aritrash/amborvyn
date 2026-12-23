/*
 * Filename: tests.rs
 * Purpose: Verifies RAM and MMIO accesses through active stage-1 translation.
 */

use crate::memory::buddy;

const RAM_TEST_PATTERN: u64 = 0xA6B0_2026_DEAD_BEEF;
const VIRTIO_MMIO_BASE: u64 = 0x0A00_3E00;
const VIRTIO_DEVICE_ID_OFFSET: u64 = 0x008;

pub fn verify_ram() -> bool {
    let address = match unsafe { buddy::allocate_page() } {
        Some(address) => address,
        None => {
            crate::uart_puts("[MMU] RAM test allocation failed\n");
            return false;
        }
    };

    crate::uart_puts("[MMU] Allocated RAM test page: ");
    crate::uart_put_hex(address);
    crate::uart_puts("\n");

    let pointer = address as *mut u64;

    unsafe {
        core::ptr::write_volatile(pointer, RAM_TEST_PATTERN);
    }

    let actual = unsafe { core::ptr::read_volatile(pointer) };

    crate::uart_puts("[MMU] RAM expected: ");
    crate::uart_put_hex(RAM_TEST_PATTERN);
    crate::uart_puts("\n[MMU] RAM actual: ");
    crate::uart_put_hex(actual);
    crate::uart_puts("\n");

    let passed = actual == RAM_TEST_PATTERN;

    if !unsafe { buddy::free_page(address) } {
        crate::uart_puts("[MMU] RAM test page deallocation failed\n");
        return false;
    }

    crate::uart_puts(if passed {
        "[MMU] RAM translation test passed\n"
    } else {
        "[MMU] RAM translation test failed\n"
    });

    passed
}

pub fn verify_virtio() -> bool {
    let address = (VIRTIO_MMIO_BASE + VIRTIO_DEVICE_ID_OFFSET) as *const u32;
    let device_id = unsafe { core::ptr::read_volatile(address) };

    crate::uart_puts("[MMU] VirtIO device ID: ");
    crate::uart_put_hex(device_id as u64);
    crate::uart_puts("\n");

    if device_id != 0x02 && device_id != 0x10 {
        crate::uart_puts("[MMU] VirtIO MMIO translation test failed\n");
        return false;
    }

    crate::uart_puts("[MMU] VirtIO MMIO translation test passed\n");
    true
}

pub fn verify_accesses() -> bool {
    crate::uart_puts("\n[MMU] Running virtual memory access tests...\n");

    if !verify_ram() {
        return false;
    }

    #[cfg(not(feature = "pi4"))]
    if !verify_virtio() {
        return false;
    }

    crate::uart_puts("[MMU] All memory access tests passed\n");
    true
}
