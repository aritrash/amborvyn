/*
 * Filename: mod.rs
 * Purpose: Coordinates physical memory subsystem initialization.
 */

pub mod fdt;
pub mod map;
pub mod reservations;
pub mod layout;

pub fn initialize(fdt_address: usize) {
    crate::uart_puts("\n[MEMORY] Initializing physical memory discovery...\n");

    if !fdt::inspect(fdt_address) {
        crate::uart_puts("[MEMORY] Device tree parsing failed\n");
        loop {
            unsafe { core::arch::asm!("wfe", options(nomem, nostack)); }
        }
    }

    crate::uart_puts("[MEMORY] Device tree successfully discovered\n");

    let layout = layout::current();

    crate::uart_puts("[MEMORY] Kernel layout:\n");
    crate::uart_puts("  Kernel start: "); crate::uart_put_hex(layout.start); crate::uart_puts("\n");
    crate::uart_puts("  Kernel end: "); crate::uart_put_hex(layout.end); crate::uart_puts("\n");
    crate::uart_puts("  Vectors start: "); crate::uart_put_hex(layout.vectors_start); crate::uart_puts("\n");
    crate::uart_puts("  Vectors end: "); crate::uart_put_hex(layout.vectors_end); crate::uart_puts("\n");
    crate::uart_puts("  BSS start: "); crate::uart_put_hex(layout.bss_start); crate::uart_puts("\n");
    crate::uart_puts("  BSS end: "); crate::uart_put_hex(layout.bss_end); crate::uart_puts("\n");
    crate::uart_puts("  Stack bottom: "); crate::uart_put_hex(layout.stack_bottom); crate::uart_puts("\n");
    crate::uart_puts("  Stack top: "); crate::uart_put_hex(layout.stack_top); crate::uart_puts("\n");
}