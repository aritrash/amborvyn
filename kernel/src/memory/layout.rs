/*
 * Filename: layout.rs
 * Purpose: Exposes linker-defined physical boundaries of the kernel image.
 */

unsafe extern "C" {
    static __kernel_start: u8;
    static __kernel_end: u8;
    static __vectors_start: u8;
    static __vectors_end: u8;
    static __bss_start: u8;
    static __bss_end: u8;
    static __stack_bottom: u8;
    static __stack_top: u8;
}

#[derive(Clone, Copy, Debug)]
pub struct KernelLayout {
    pub start: u64,
    pub end: u64,
    pub vectors_start: u64,
    pub vectors_end: u64,
    pub bss_start: u64,
    pub bss_end: u64,
    pub stack_bottom: u64,
    pub stack_top: u64,
}

pub fn current() -> KernelLayout {
    unsafe {
        KernelLayout {
            start: core::ptr::addr_of!(__kernel_start) as u64,
            end: core::ptr::addr_of!(__kernel_end) as u64,
            vectors_start: core::ptr::addr_of!(__vectors_start) as u64,
            vectors_end: core::ptr::addr_of!(__vectors_end) as u64,
            bss_start: core::ptr::addr_of!(__bss_start) as u64,
            bss_end: core::ptr::addr_of!(__bss_end) as u64,
            stack_bottom: core::ptr::addr_of!(__stack_bottom) as u64,
            stack_top: core::ptr::addr_of!(__stack_top) as u64,
        }
    }
}