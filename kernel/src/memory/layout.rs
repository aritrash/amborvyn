/*
 * Filename: layout.rs
 * Purpose: Exposes linker-defined physical boundaries of the kernel image, sections, and per-CPU stack regions.
 */

unsafe extern "C" {
    static __kernel_start: u8;
    static __kernel_end: u8;
    static __text_start: u8;
    static __text_end: u8;
    static __rodata_start: u8;
    static __rodata_end: u8;
    static __data_start: u8;
    static __data_end: u8;
    static __vectors_start: u8;
    static __vectors_end: u8;
    static __bss_start: u8;
    static __bss_end: u8;
    static __stacks_start: u8;
    static __stacks_end: u8;
    static __bootstrap_stacks_start: u8;
    static __bootstrap_stacks_end: u8;
    static __kernel_stacks_start: u8;
    static __kernel_stacks_end: u8;
    static __stack_bottom: u8;
    static __stack_top: u8;
    static __exception_stacks_start: u8;
    static __exception_stacks_end: u8;
}

#[derive(Clone, Copy, Debug)]
pub struct KernelLayout {
    pub start: u64,
    pub end: u64,
    pub text_start: u64,
    pub text_end: u64,
    pub rodata_start: u64,
    pub rodata_end: u64,
    pub data_start: u64,
    pub data_end: u64,
    pub vectors_start: u64,
    pub vectors_end: u64,
    pub bss_start: u64,
    pub bss_end: u64,
    pub stacks_start: u64,
    pub stacks_end: u64,
    pub bootstrap_stacks_start: u64,
    pub bootstrap_stacks_end: u64,
    pub kernel_stacks_start: u64,
    pub kernel_stacks_end: u64,
    pub stack_bottom: u64,
    pub stack_top: u64,
    pub exception_stacks_start: u64,
    pub exception_stacks_end: u64,
}

pub fn current() -> KernelLayout {
    unsafe {
        KernelLayout {
            start: core::ptr::addr_of!(__kernel_start) as u64,
            end: core::ptr::addr_of!(__kernel_end) as u64,
            text_start: core::ptr::addr_of!(__text_start) as u64,
            text_end: core::ptr::addr_of!(__text_end) as u64,
            rodata_start: core::ptr::addr_of!(__rodata_start) as u64,
            rodata_end: core::ptr::addr_of!(__rodata_end) as u64,
            data_start: core::ptr::addr_of!(__data_start) as u64,
            data_end: core::ptr::addr_of!(__data_end) as u64,
            vectors_start: core::ptr::addr_of!(__vectors_start) as u64,
            vectors_end: core::ptr::addr_of!(__vectors_end) as u64,
            bss_start: core::ptr::addr_of!(__bss_start) as u64,
            bss_end: core::ptr::addr_of!(__bss_end) as u64,
            stacks_start: core::ptr::addr_of!(__stacks_start) as u64,
            stacks_end: core::ptr::addr_of!(__stacks_end) as u64,
            bootstrap_stacks_start: core::ptr::addr_of!(__bootstrap_stacks_start) as u64,
            bootstrap_stacks_end: core::ptr::addr_of!(__bootstrap_stacks_end) as u64,
            kernel_stacks_start: core::ptr::addr_of!(__kernel_stacks_start) as u64,
            kernel_stacks_end: core::ptr::addr_of!(__kernel_stacks_end) as u64,
            stack_bottom: core::ptr::addr_of!(__stack_bottom) as u64,
            stack_top: core::ptr::addr_of!(__stack_top) as u64,
            exception_stacks_start: core::ptr::addr_of!(__exception_stacks_start) as u64,
            exception_stacks_end: core::ptr::addr_of!(__exception_stacks_end) as u64,
        }
    }
}

pub fn validate(layout: &KernelLayout) -> bool {
    let page_mask = 0xFFF;

    !(layout.start > layout.text_start
        || layout.text_start & page_mask != 0
        || layout.text_end & page_mask != 0
        || layout.rodata_start & page_mask != 0
        || layout.rodata_end & page_mask != 0
        || layout.data_start & page_mask != 0
        || layout.data_end & page_mask != 0
        || layout.bss_start & page_mask != 0
        || layout.bss_end & page_mask != 0
        || layout.stacks_start & page_mask != 0
        || layout.stacks_end & page_mask != 0
        || layout.bootstrap_stacks_start & page_mask != 0
        || layout.bootstrap_stacks_end & page_mask != 0
        || layout.kernel_stacks_start & page_mask != 0
        || layout.kernel_stacks_end & page_mask != 0
        || layout.stack_bottom & page_mask != 0
        || layout.stack_top & page_mask != 0
        || layout.text_start >= layout.text_end
        || layout.text_end != layout.rodata_start
        || layout.rodata_start >= layout.rodata_end
        || layout.rodata_end > layout.data_start
        || layout.data_start >= layout.data_end
        || layout.data_end != layout.bss_start
        || layout.bss_start >= layout.bss_end
        || layout.bss_end != layout.stacks_start
        || layout.stacks_start != layout.bootstrap_stacks_start
        || layout.bootstrap_stacks_start >= layout.bootstrap_stacks_end
        || layout.bootstrap_stacks_end != layout.kernel_stacks_start
        || layout.kernel_stacks_start >= layout.kernel_stacks_end
        || layout.kernel_stacks_end != layout.exception_stacks_start
        || layout.exception_stacks_start >= layout.exception_stacks_end
        || layout.exception_stacks_end != layout.stacks_end
        || layout.stacks_end != layout.end
        || layout.stack_bottom != layout.kernel_stacks_start
        || layout.stack_bottom >= layout.stack_top
        || layout.stack_top > layout.kernel_stacks_end
        || layout.vectors_start < layout.text_start
        || layout.vectors_end > layout.text_end
        || layout.vectors_start >= layout.vectors_end
        || layout.exception_stacks_start & page_mask != 0
        || layout.exception_stacks_end & page_mask != 0
    )
}