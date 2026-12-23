/*
 * Filename: exception.rs
 * Purpose: Handles AArch64 exceptions using CPU-local exception stacks and controlled MMU permission-fault recovery.
 */

use core::arch::{asm, global_asm};

global_asm!(include_str!("exception.S"));

const MAX_CPUS: usize = 8;

#[repr(C, align(64))]
struct ExceptionState {
    expected_fault_address: u64,
    fault_armed: bool,
    permission_fault_observed: bool,
    expected_instruction_fault: bool,
    exception_stack_top: u64,
    stack_verified: bool,
}

impl ExceptionState {
    const fn new() -> Self {
        Self {
            expected_fault_address: 0,
            fault_armed: false,
            permission_fault_observed: false,
            expected_instruction_fault: false,
            exception_stack_top: 0,
            stack_verified: false,
        }
    }
}

static mut EXCEPTION_STATES: [ExceptionState; MAX_CPUS] = [const { ExceptionState::new() }; MAX_CPUS];

unsafe extern "C" {
    static __exception_stacks_start: u8;
    static __exception_stack_size: u8;
    fn mmu_faulting_store(address: u64, value: u64);
    static mmu_faulting_store_recovery: u8;
    fn mmu_faulting_execute(address: u64);
    static mmu_faulting_execute_recovery: u8;
}

fn current_state() -> *mut ExceptionState {
    let state: *mut ExceptionState;
    unsafe {
        asm!("mrs {}, tpidr_el1", out(reg) state, options(nostack, preserves_flags));
    }
    state
}

pub fn initialize_current_cpu(cpu_slot: usize) -> bool {
    if cpu_slot >= MAX_CPUS {
        return false;
    }

    unsafe {
        let stack_size = core::ptr::addr_of!(__exception_stack_size) as u64;
        let stacks_start = core::ptr::addr_of!(__exception_stacks_start) as u64;
        let exception_stack_top = stacks_start + ((cpu_slot as u64 + 1) * stack_size);

        let state = core::ptr::addr_of_mut!(EXCEPTION_STATES).cast::<ExceptionState>().add(cpu_slot);

        core::ptr::write_volatile(core::ptr::addr_of_mut!((*state).exception_stack_top), exception_stack_top);

        asm!("msr tpidr_el1, {}", in(reg) state, options(nostack, preserves_flags));
    }

    true
}

fn uart_hex(value: u64) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    crate::uart_puts("0x");

    for shift in (0..16).rev() {
        crate::uart_putc(HEX[((value >> (shift * 4)) & 0xF) as usize]);
    }
}

fn verify_exception_stack(state: *mut ExceptionState) -> bool {
    if state.is_null() {
        return false;
    }

    let observed_sp: u64;
    unsafe {
        asm!("mov {}, sp", out(reg) observed_sp, options(nomem, nostack, preserves_flags));
    }

    let stack_top = unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!((*state).exception_stack_top))
    };

    let stack_size = unsafe {
        core::ptr::addr_of!(__exception_stack_size) as u64
    };

    let stack_bottom = stack_top - stack_size;
    let valid = observed_sp >= stack_bottom && observed_sp < stack_top;

    let already_verified = unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!((*state).stack_verified))
    };

    if !already_verified {
        crate::uart_puts("[EXCEPTION] CPU-local exception stack verification\n");
        crate::uart_puts("[EXCEPTION] Expected range: ");
        uart_hex(stack_bottom);
        crate::uart_puts(" - ");
        uart_hex(stack_top);
        crate::uart_puts("\n[EXCEPTION] Observed SP:    ");
        uart_hex(observed_sp);
        crate::uart_puts("\n[EXCEPTION] Stack switch:   ");

        if valid {
            crate::uart_puts("PASSED\n");
            unsafe {
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*state).stack_verified), true);
            }
        } else {
            crate::uart_puts("FAILED\n");
        }
    }

    valid
}

pub fn write_expect_permission_fault(address: u64, value: u64) -> bool {
    let state = current_state();

    if state.is_null() {
        return false;
    }

    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*state).expected_fault_address), address);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*state).permission_fault_observed), false);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*state).expected_instruction_fault), false);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*state).fault_armed), true);

        mmu_faulting_store(address, value);

        core::ptr::write_volatile(core::ptr::addr_of_mut!((*state).fault_armed), false);
        core::ptr::read_volatile(core::ptr::addr_of!((*state).permission_fault_observed))
    }
}

pub fn execute_expect_permission_fault(address: u64) -> bool {
    let state = current_state();

    if state.is_null() {
        return false;
    }

    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*state).expected_fault_address), address);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*state).permission_fault_observed), false);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*state).expected_instruction_fault), true);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*state).fault_armed), true);

        mmu_faulting_execute(address);

        core::ptr::write_volatile(core::ptr::addr_of_mut!((*state).fault_armed), false);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*state).expected_instruction_fault), false);
        core::ptr::read_volatile(core::ptr::addr_of!((*state).permission_fault_observed))
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_exception_handler(esr: u64, elr: u64, far: u64, spsr: u64) -> bool {
    let state = current_state();

    if !state.is_null() && !verify_exception_stack(state) {
        crate::uart_puts("[EXCEPTION] FATAL: CPU-local exception stack is invalid\n");
        loop {
            unsafe { asm!("wfe", options(nomem, nostack)); }
        }
    }

    let exception_class = (esr >> 26) & 0x3F;
    let fault_status = esr & 0x3F;
    let is_write = esr & (1 << 6) != 0;

    if !state.is_null() {
        let expected_address = unsafe {
            core::ptr::read_volatile(core::ptr::addr_of!((*state).expected_fault_address))
        };

        let armed = unsafe {
            core::ptr::read_volatile(core::ptr::addr_of!((*state).fault_armed))
        };

        let expected_instruction_fault = unsafe {
            core::ptr::read_volatile(core::ptr::addr_of!((*state).expected_instruction_fault))
        };

        let faulting_instruction = mmu_faulting_store as usize as u64;

        let recovery_address = unsafe {
            if expected_instruction_fault {
                core::ptr::addr_of!(mmu_faulting_execute_recovery) as u64
            } else {
                core::ptr::addr_of!(mmu_faulting_store_recovery) as u64
            }
        };

        // EC 0x21: Instruction Abort from the current exception level.
        // EC 0x25: Data Abort from the current exception level.
        // FSC 0x0F: Level 3 permission fault.
        let expected_fault = if expected_instruction_fault {
            armed && exception_class == 0x21 && fault_status == 0x0F && far == expected_address && elr == expected_address
        } else {
            armed && exception_class == 0x25 && fault_status == 0x0F && is_write && far == expected_address && elr == faulting_instruction
        };

        if expected_fault {
            unsafe {
                asm!("msr elr_el1, {}", in(reg) recovery_address, options(nostack, preserves_flags));
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*state).permission_fault_observed), true);
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*state).fault_armed), false);
            }

            crate::uart_puts(if expected_instruction_fault {
                "[EXCEPTION] Expected instruction-permission fault recovered at FAR: "
            } else {
                "[EXCEPTION] Expected write-permission fault recovered at FAR: "
            });

            uart_hex(far);
            crate::uart_puts("\n");

            return true;
        }
    }

    crate::uart_puts("\n\n====================================\n");
    crate::uart_puts("       .amborvyn EXCEPTION\n");
    crate::uart_puts("====================================\n");

    crate::uart_puts("ESR_EL1  : ");
    uart_hex(esr);
    crate::uart_puts("\nELR_EL1  : ");
    uart_hex(elr);
    crate::uart_puts("\nFAR_EL1  : ");
    uart_hex(far);
    crate::uart_puts("\nSPSR_EL1 : ");
    uart_hex(spsr);

    crate::uart_puts("\n------------------------------------\n");
    crate::uart_puts("KERNEL HALTED: FATAL EXCEPTION\n");

    loop {
        unsafe {
            asm!("wfe", options(nomem, nostack));
        }
    }
}

/*
 * Secondary CPU entry.
 * Initializes CPU-local exception state after the primary CPU has completed BSS initialization.
 */

#[unsafe(no_mangle)]
pub extern "C" fn rust_secondary_main(logical_id: usize) -> ! {
    if !initialize_current_cpu(logical_id) {
        loop {
            unsafe { asm!("wfe", options(nomem, nostack)); }
        }
    }

    // Secondary CPUs remain parked until the CPU lifecycle subsystem activates them.
    loop {
        unsafe { asm!("wfe", options(nomem, nostack)); }
    }
}