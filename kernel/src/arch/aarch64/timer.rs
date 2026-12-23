/*
 * Filename: timer.rs
 * Purpose: Provides access to the ARM generic physical counter and delays.
 */

pub fn counter_frequency() -> u64 {
    let frequency: u64;
    unsafe {
        core::arch::asm!("mrs {}, cntfrq_el0", out(reg) frequency, options(nomem, nostack, preserves_flags));
    }
    frequency
}

pub fn counter_value() -> u64 {
    let counter: u64;
    unsafe {
        core::arch::asm!("mrs {}, cntpct_el0", out(reg) counter, options(nomem, nostack, preserves_flags));
    }
    counter
}

pub fn delay_ms(milliseconds: u64) {
    let frequency = counter_frequency();
    let ticks = frequency.saturating_mul(milliseconds) / 1000;
    let start = counter_value();

    while counter_value().wrapping_sub(start) < ticks {
        core::hint::spin_loop();
    }
}
