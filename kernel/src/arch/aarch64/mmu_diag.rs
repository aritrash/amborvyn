/*
 * Filename: mmu_diag.rs
 * Purpose: Inspects AArch64 translation registers before MMU initialization.
 */

pub fn inspect() {
    let (current_el, sctlr, tcr, mair, ttbr0, ttbr1, mmfr0) = unsafe {
        let (current_el, sctlr, tcr, mair, ttbr0, ttbr1, mmfr0): (
            u64,
            u64,
            u64,
            u64,
            u64,
            u64,
            u64,
        );
        core::arch::asm!(
            "mrs {0}, CurrentEL",
            "mrs {1}, SCTLR_EL1",
            "mrs {2}, TCR_EL1",
            "mrs {3}, MAIR_EL1",
            "mrs {4}, TTBR0_EL1",
            "mrs {5}, TTBR1_EL1",
            "mrs {6}, ID_AA64MMFR0_EL1",
            out(reg) current_el,
            out(reg) sctlr,
            out(reg) tcr,
            out(reg) mair,
            out(reg) ttbr0,
            out(reg) ttbr1,
            out(reg) mmfr0,
            options(nomem, nostack, preserves_flags)
        );
        (current_el, sctlr, tcr, mair, ttbr0, ttbr1, mmfr0)
    };

    crate::uart_puts("\n[MMU] Pre-initialization register inspection\n");

    crate::uart_puts("[MMU] CurrentEL: ");
    crate::uart_put_hex(current_el);
    crate::uart_puts("\n[MMU] SCTLR_EL1: ");
    crate::uart_put_hex(sctlr);
    crate::uart_puts("\n[MMU] TCR_EL1: ");
    crate::uart_put_hex(tcr);
    crate::uart_puts("\n[MMU] MAIR_EL1: ");
    crate::uart_put_hex(mair);
    crate::uart_puts("\n[MMU] TTBR0_EL1: ");
    crate::uart_put_hex(ttbr0);
    crate::uart_puts("\n[MMU] TTBR1_EL1: ");
    crate::uart_put_hex(ttbr1);
    crate::uart_puts("\n[MMU] ID_AA64MMFR0_EL1: ");
    crate::uart_put_hex(mmfr0);

    crate::uart_puts("\n[MMU] MMU enabled: ");
    crate::uart_puts(if sctlr & 1 != 0 { "YES\n" } else { "NO\n" });

    crate::uart_puts("[MMU] Physical address range encoding: ");
    crate::uart_put_hex(mmfr0 & 0xF);
    crate::uart_puts("\n");
}

pub fn inspect_active() -> bool {
    let (sctlr, tcr, mair, ttbr0) = unsafe {
        let (sctlr, tcr, mair, ttbr0): (u64, u64, u64, u64);
        core::arch::asm!(
            "mrs {0}, SCTLR_EL1",
            "mrs {1}, TCR_EL1",
            "mrs {2}, MAIR_EL1",
            "mrs {3}, TTBR0_EL1",
            out(reg) sctlr,
            out(reg) tcr,
            out(reg) mair,
            out(reg) ttbr0,
            options(nomem, nostack, preserves_flags)
        );
        (sctlr, tcr, mair, ttbr0)
    };

    crate::uart_puts("\n[MMU] Active translation register inspection\n");
    crate::uart_puts("[MMU] SCTLR_EL1: ");
    crate::uart_put_hex(sctlr);
    crate::uart_puts("\n[MMU] TCR_EL1: ");
    crate::uart_put_hex(tcr);
    crate::uart_puts("\n[MMU] MAIR_EL1: ");
    crate::uart_put_hex(mair);
    crate::uart_puts("\n[MMU] TTBR0_EL1: ");
    crate::uart_put_hex(ttbr0);
    crate::uart_puts("\n");

    let enabled = sctlr & 1 != 0;

    if enabled {
        crate::uart_puts("[MMU] Translation enable: VERIFIED\n");
    } else {
        crate::uart_puts("[MMU] ERROR: Translation disabled\n");
    }

    enabled
}
