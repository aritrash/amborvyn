/*
 * Filename: percpu.rs
 * Purpose: Maintains unified per-CPU architectural state and initializes CPU-local execution context.
 */

use core::arch::asm;
use core::mem::offset_of;

use super::cpu::MAX_CPUS;

#[repr(C, align(64))]
pub struct PerCpu {
    pub(crate) hardware_id: u64,                 // Offset 0
    pub(crate) logical_id: u64,                  // Offset 8
    pub(crate) exception_stack_top: u64,         // Offset 16: exception.S ABI
    pub(crate) expected_fault_address: u64,      // Offset 24
    pub(crate) fault_armed: bool,                // Offset 32
    pub(crate) permission_fault_observed: bool,  // Offset 33
    pub(crate) expected_instruction_fault: bool, // Offset 34
    pub(crate) stack_verified: bool,             // Offset 35
}

impl PerCpu {
    const fn new() -> Self {
        Self {
            hardware_id: 0,
            logical_id: 0,
            exception_stack_top: 0,
            expected_fault_address: 0,
            fault_armed: false,
            permission_fault_observed: false,
            expected_instruction_fault: false,
            stack_verified: false,
        }
    }
}

const _: () = assert!(offset_of!(PerCpu, hardware_id) == 0);
const _: () = assert!(offset_of!(PerCpu, logical_id) == 8);
const _: () = assert!(offset_of!(PerCpu, exception_stack_top) == 16);
const _: () = assert!(offset_of!(PerCpu, expected_fault_address) == 24);
const _: () = assert!(offset_of!(PerCpu, stack_verified) == 35);
const _: () = assert!(core::mem::size_of::<PerCpu>() == 64);

static mut PER_CPU: [PerCpu; MAX_CPUS] = [const { PerCpu::new() }; MAX_CPUS];

unsafe extern "C" {
    static __exception_stacks_start: u8;
    static __exception_stack_size: u8;
}

pub fn current() -> *mut PerCpu {
    let state: *mut PerCpu;
    unsafe {
        asm!("mrs {}, tpidr_el1", out(reg) state, options(nostack, preserves_flags));
    }
    state
}

pub fn initialize(logical_id: usize, hardware_id: u64) -> bool {
    if logical_id >= MAX_CPUS {
        return false;
    }

    unsafe {
        let stack_size = core::ptr::addr_of!(__exception_stack_size) as u64;
        let stacks_start = core::ptr::addr_of!(__exception_stacks_start) as u64;
        let exception_stack_top = stacks_start + ((logical_id as u64 + 1) * stack_size);

        let state = core::ptr::addr_of_mut!(PER_CPU)
            .cast::<PerCpu>()
            .add(logical_id);

        core::ptr::write(
            state,
            PerCpu {
                hardware_id,
                logical_id: logical_id as u64,
                exception_stack_top,
                ..PerCpu::new()
            },
        );

        // Publish the completed CPU-local structure to architectural state.
        asm!("msr tpidr_el1, {}", in(reg) state, options(nostack, preserves_flags));
        asm!("isb", options(nostack, preserves_flags));
    }

    true
}

pub fn current_logical_id() -> Option<usize> {
    let state = current();
    if state.is_null() {
        return None;
    }

    Some(unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*state).logical_id)) as usize })
}

pub fn current_hardware_id() -> Option<u64> {
    let state = current();
    if state.is_null() {
        return None;
    }

    Some(unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*state).hardware_id)) })
}
