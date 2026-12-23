/*
 * Filename: mod.rs
 * Purpose: Coordinates physical memory discovery and early memory reservation.
 */

pub mod buddy;
pub mod fdt;
pub mod heap;
pub mod layout;
pub mod map;
pub mod memblock;
pub mod mmu;
pub mod reservations;

pub fn initialize(fdt_address: usize) {
    use memblock::MemBlock;

    crate::uart_puts("\n[MEMORY] Initializing physical memory discovery...\n");

    let mut memory = MemBlock::new();

    let fdt_size = match fdt::inspect(fdt_address, &mut memory) {
        Some(size) => size,
        None => {
            crate::uart_puts("[MEMORY] Device tree parsing failed\n");
            loop {
                unsafe {
                    core::arch::asm!("wfe", options(nomem, nostack));
                }
            }
        }
    };

    crate::uart_puts("[MEMORY] Device tree successfully discovered\n");

    let layout = layout::current();

    crate::uart_puts("[MEMORY] Kernel layout:\n");
    crate::uart_puts("  Kernel start: ");
    crate::uart_put_hex(layout.start);
    crate::uart_puts("\n");
    crate::uart_puts("  Kernel end: ");
    crate::uart_put_hex(layout.end);
    crate::uart_puts("\n");
    crate::uart_puts("  Vectors start: ");
    crate::uart_put_hex(layout.vectors_start);
    crate::uart_puts("\n");
    crate::uart_puts("  Vectors end: ");
    crate::uart_put_hex(layout.vectors_end);
    crate::uart_puts("\n");
    crate::uart_puts("  BSS start: ");
    crate::uart_put_hex(layout.bss_start);
    crate::uart_puts("\n");
    crate::uart_puts("  BSS end: ");
    crate::uart_put_hex(layout.bss_end);
    crate::uart_puts("\n");
    crate::uart_puts("  Stack bottom: ");
    crate::uart_put_hex(layout.stack_bottom);
    crate::uart_puts("\n");
    crate::uart_puts("  Stack top: ");
    crate::uart_put_hex(layout.stack_top);
    crate::uart_puts("\n");

    crate::uart_puts("[MEMORY] Reserving FDT blob...\n");
    if !memory.reserve(fdt_address as u64, fdt_size) {
        crate::uart_puts("[MEMORY] ERROR: Failed to reserve FDT blob\n");
        loop {
            unsafe {
                core::arch::asm!("wfe", options(nomem, nostack));
            }
        }
    }

    crate::uart_puts("[MEMORY] Reserving kernel image...\n");
    if layout.end <= layout.start || !memory.reserve(layout.start, layout.end - layout.start) {
        crate::uart_puts("[MEMORY] ERROR: Invalid kernel image reservation\n");
        loop {
            unsafe {
                core::arch::asm!("wfe", options(nomem, nostack));
            }
        }
    }

    crate::uart_puts("[MEMORY] Physical memory regions: ");
    crate::uart_put_hex(memory.memory_count() as u64);
    crate::uart_puts("\n[MEMORY] Reserved regions: ");
    crate::uart_put_hex(memory.reserved_count() as u64);
    crate::uart_puts("\n");

    crate::uart_puts("[MEMORY] Registered reservations:\n");
    for region in memory.reserved_regions() {
        crate::uart_puts("  Base: ");
        crate::uart_put_hex(region.base);
        crate::uart_puts(" | End: ");
        crate::uart_put_hex(region.end().unwrap_or(0));
        crate::uart_puts(" | Size: ");
        crate::uart_put_hex(region.size);
        crate::uart_puts("\n");
    }

    if !memory.validate_reservations() {
        crate::uart_puts("[MEMORY] ERROR: Reservation validation failed\n");
        loop {
            unsafe {
                core::arch::asm!("wfe", options(nomem, nostack));
            }
        }
    }

    crate::uart_puts("[MEMORY] Reservation validation successful\n");

    let mut available = [None; memblock::MAX_AVAILABLE_REGIONS];
    let available_count = match memory.available_regions(&mut available) {
        Some(count) => count,
        None => {
            crate::uart_puts("[MEMORY] ERROR: Available-region capacity exceeded\n");
            loop {
                unsafe {
                    core::arch::asm!("wfe", options(nomem, nostack));
                }
            }
        }
    };

    crate::uart_puts("[MEMORY] Total reserved: ");
    crate::uart_put_hex(memory.total_reserved_memory().unwrap_or(0));
    crate::uart_puts(" bytes\n");

    let available_bytes = available[..available_count]
        .iter()
        .flatten()
        .try_fold(0u64, |total, region| total.checked_add(region.size));

    if !buddy::initialize(&available, available_count) {
        crate::uart_puts("[MEMORY] Buddy allocator initialization failed\n");
        loop {
            unsafe {
                core::arch::asm!("wfe", options(nomem, nostack));
            }
        }
    }

    crate::uart_puts("[MEMORY] Available physical regions:\n");
    for (index, region) in available[..available_count].iter().flatten().enumerate() {
        crate::uart_puts("  Region ");
        crate::uart_put_hex(index as u64);
        crate::uart_puts(" | Base: ");
        crate::uart_put_hex(region.base);
        crate::uart_puts(" | End: ");
        crate::uart_put_hex(region.end().unwrap_or(0));
        crate::uart_puts(" | Size: ");
        crate::uart_put_hex(region.size);
        crate::uart_puts("\n");
    }

    crate::uart_puts("[MEMORY] Total RAM: ");
    crate::uart_put_hex(memory.total_memory().unwrap_or(0));
    crate::uart_puts("\n[MEMORY] Available RAM: ");
    crate::uart_put_hex(available_bytes.unwrap_or(0));
    crate::uart_puts(" bytes\n");

    crate::uart_puts("  Text: ");
    crate::uart_put_hex(layout.text_start);
    crate::uart_puts(" - ");
    crate::uart_put_hex(layout.text_end);
    crate::uart_puts("\n");

    crate::uart_puts("  Read-only data: ");
    crate::uart_put_hex(layout.rodata_start);
    crate::uart_puts(" - ");
    crate::uart_put_hex(layout.rodata_end);
    crate::uart_puts("\n");

    crate::uart_puts("  Writable data: ");
    crate::uart_put_hex(layout.data_start);
    crate::uart_puts(" - ");
    crate::uart_put_hex(layout.data_end);
    crate::uart_puts("\n");

    if !layout::validate(&layout) {
        crate::uart_puts("[MEMORY] ERROR: Invalid kernel section layout\n");
        loop {
            unsafe {
                core::arch::asm!("wfe", options(nomem, nostack));
            }
        }
    }

    crate::uart_puts("[MEMORY] Early physical memory map initialized successfully\n");
}
