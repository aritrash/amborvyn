/*
 * Filename: registers.rs
 * Purpose: Configures and verifies AArch64 EL1 translation-control registers.
 */

use super::attributes::MAIR_VALUE;

const TCR_T0SZ: u64 = 25;
const TCR_IRGN0_WBWA: u64 = 0b01 << 8;
const TCR_ORGN0_WBWA: u64 = 0b01 << 10;
const TCR_SH0_INNER: u64 = 0b11 << 12;
const TCR_EPD1: u64 = 1 << 23;
const TCR_IPS_44BIT: u64 = 0b100 << 32;

pub const TCR_VALUE: u64 =
    TCR_T0SZ | TCR_IRGN0_WBWA | TCR_ORGN0_WBWA | TCR_SH0_INNER | TCR_EPD1 | TCR_IPS_44BIT;

pub fn configure(root_table: u64) -> bool {
    if root_table & 0xFFF != 0 || root_table >= (1 << 44) {
        crate::uart_puts("[MMU] Invalid root translation-table address\n");
        return false;
    }

    unsafe {
        core::arch::asm!(
            "msr mair_el1, {mair}",
            "msr tcr_el1, {tcr}",
            "msr ttbr0_el1, {ttbr}",
            "dsb sy",
            "isb",
            mair = in(reg) MAIR_VALUE,
            tcr = in(reg) TCR_VALUE,
            ttbr = in(reg) root_table,
            options(nostack, preserves_flags)
        );
    }

    let (mair, tcr, ttbr0) = unsafe {
        let (mair, tcr, ttbr0): (u64, u64, u64);
        core::arch::asm!(
            "mrs {0}, mair_el1",
            "mrs {1}, tcr_el1",
            "mrs {2}, ttbr0_el1",
            out(reg) mair,
            out(reg) tcr,
            out(reg) ttbr0,
            options(nomem, nostack, preserves_flags)
        );
        (mair, tcr, ttbr0)
    };

    crate::uart_puts("[MMU] MAIR_EL1: ");
    crate::uart_put_hex(mair);
    crate::uart_puts("\n[MMU] TCR_EL1: ");
    crate::uart_put_hex(tcr);
    crate::uart_puts("\n[MMU] TTBR0_EL1: ");
    crate::uart_put_hex(ttbr0);
    crate::uart_puts("\n");

    mair == MAIR_VALUE && tcr == TCR_VALUE && (ttbr0 & 0x0000_FFFF_FFFF_F000) == root_table
}

pub fn enable_translation() -> bool {
    let sctlr = unsafe {
        let value: u64;
        core::arch::asm!("mrs {}, SCTLR_EL1", out(reg) value, options(nomem, nostack, preserves_flags));
        value
    };

    if sctlr & 1 != 0 {
        crate::uart_puts("[MMU] ERROR: Translation is already enabled\n");
        return false;
    }

    unsafe {
        core::arch::asm!(
            "dsb sy",
            "isb",
            "msr sctlr_el1, {value}",
            "isb",
            value = in(reg) (sctlr | 1),
            options(nostack, preserves_flags)
        );
    }

    let enabled = unsafe {
        let value: u64;
        core::arch::asm!("mrs {}, SCTLR_EL1", out(reg) value, options(nomem, nostack, preserves_flags));
        value & 1 != 0
    };

    enabled
}
