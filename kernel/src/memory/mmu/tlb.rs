/*
 * Filename: tlb.rs
 * Purpose: Provides EL1 stage-1 translation lookaside buffer maintenance.
 */

pub fn invalidate_all() {
    unsafe {
        core::arch::asm!(
            "dsb ishst",
            "tlbi vmalle1is",
            "dsb ish",
            "isb",
            options(nostack, preserves_flags)
        );
    }
}
