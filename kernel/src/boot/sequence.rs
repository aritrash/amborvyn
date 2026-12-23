/*
 * Filename: sequence.rs
 * Purpose: Performs early CPU, exception, memory, MMU, heap and kernel-banner initialization.
 */

use crate::{memory, uart_puts};
use super::progress::{BootProgress, BootStage};

pub fn initialize(fdt_address: usize, boot_progress: &mut BootProgress) {
    // Discover the processor topology before memory initialization.
    let boot_cpu_id = match crate::memory::fdt::discover_cpus(fdt_address) {
        Some(id) => id,
        None => {
            uart_puts("[KERNEL] CPU topology discovery failed. Halting.\n");
            loop {
                core::hint::spin_loop();
            }
        }
    };

    // Validate the primary CPU's logical identity.
    if boot_cpu_id != 0 {
        uart_puts("[KERNEL] Primary CPU is not logical CPU 0. Halting.\n");
        loop {
            core::hint::spin_loop();
        }
    }

    // Initialize CPU-local exception state.
    if !crate::arch::aarch64::exception::initialize_current_cpu(boot_cpu_id) {
        uart_puts("[KERNEL] CPU-local exception initialization failed.\n");
        loop {
            core::hint::spin_loop();
        }
    }

    // Discover and validate physical memory before continuing kernel initialization.
    memory::initialize(fdt_address);

    // Track boot process
    boot_progress.complete(BootStage::KernelEntry);
    boot_progress.complete(BootStage::ExceptionSubsystem);
    boot_progress.complete(BootStage::UartInitialization);

    crate::arch::aarch64::mmu_diag::inspect();

    // Prepare the MMU for activation
    if !crate::memory::mmu::prepare() {
        crate::uart_puts("[KERNEL] MMU preparation failed. Halting.\n");
        loop {
            core::hint::spin_loop();
        }
    }

    // Activate the MMU for virtual address translation
    if !crate::memory::mmu::activate() {
        crate::uart_puts("[KERNEL] MMU activation failed. Halting.\n");
        loop {
            core::hint::spin_loop();
        }
    }

    crate::uart_puts("[KERNEL] UART operational after MMU activation.\n");

    // Verify MMU functionality and memory access permissions
    if !crate::arch::aarch64::mmu_diag::inspect_active() {
        crate::uart_puts("[KERNEL] Active MMU verification failed.\n");
        loop {
            core::hint::spin_loop();
        }
    }

    // Verify that the MMU is correctly enforcing access permissions
    // and non-identity mappings
    if !crate::memory::mmu::verify_accesses() {
        crate::uart_puts("[KERNEL] MMU memory access verification failed. Halting.\n");
        loop {
            core::hint::spin_loop();
        }
    }

    // Verify that the MMU is correctly enforcing non-identity mappings
    if !crate::memory::mmu::verify_non_identity_mapping() {
        crate::uart_puts("[KERNEL] Non-identity translation verification failed. Halting.\n");
        loop {
            core::hint::spin_loop();
        }
    }

    // Initialize the global heap after the MMU is active and verified.
    if !memory::heap::initialize() {
        uart_puts("[KERNEL] Heap initialization failed. Halting.\n");
        loop {
            core::hint::spin_loop();
        }
    }

    // Verify dynamic allocation and deallocation.
    if !memory::heap::self_test() {
        uart_puts("[KERNEL] Heap self-test failed. Halting.\n");
        loop {
            core::hint::spin_loop();
        }
    }

    // Kernel banner and status messages
    uart_puts("\n");
    uart_puts("====================================\n");
    uart_puts("             .amborvyn\n");
    uart_puts("====================================\n");
    uart_puts("ARM64 Kernel Initialization\n");
    uart_puts("------------------------------------\n");
    uart_puts("[ OK ] Rust kernel entry reached\n");
    #[cfg(not(feature = "pi4"))]
    uart_puts("[ OK ] PL011 UART initialized\n");
    #[cfg(feature = "pi4")]
    uart_puts("[ OK ] BCM2711 mini-UART initialized\n");
    uart_puts("[ OK ] Bootstrap stack established\n");
    uart_puts("------------------------------------\n");
    uart_puts("KERNEL STATUS: RUNNING\n");
    uart_puts("Welcome to .amborvyn.\n");

 }
