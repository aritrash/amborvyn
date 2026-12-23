/*
 * Filename: mod.rs
 * Purpose: Coordinates initial AArch64 translation-table construction and configuration.
 */

mod attributes;
mod descriptors;
mod registers;
mod tables;
mod tests;
mod tlb;
mod translation_test;

pub use descriptors::PagePermissions;

pub fn prepare() -> bool {
    crate::uart_puts("\n[MMU] Preparing initial translation tables...\n");

    if !tables::initialize() || !tables::validate() {
        crate::uart_puts("[MMU] Translation-table validation failed\n");
        return false;
    }

    crate::uart_puts("[MMU] Translation tables validated\n");

    let root = tables::root_address();

    crate::uart_puts("[MMU] Configuring translation registers...\n");

    if !registers::configure(root) {
        crate::uart_puts("[MMU] Translation register verification failed\n");
        return false;
    }

    tlb::invalidate_all();

    crate::uart_puts("[MMU] MAIR configuration verified\n");
    crate::uart_puts("[MMU] TCR configuration verified\n");
    crate::uart_puts("[MMU] TTBR0 configuration verified\n");
    crate::uart_puts("[MMU] TLB invalidation completed\n");
    crate::uart_puts("[MMU] MMU remains disabled\n");

    true
}

pub fn activate() -> bool {
    crate::uart_puts("\n[MMU] Beginning MMU activation...\n");

    if !registers::enable_translation() {
        crate::uart_puts("[MMU] ERROR: MMU activation failed\n");
        return false;
    }

    crate::uart_puts("[MMU] SCTLR_EL1.M verified: ENABLED\n");
    crate::uart_puts("[MMU] Virtual address translation is active\n");

    true
}

pub fn verify_accesses() -> bool {
    tests::verify_accesses()
}

pub fn verify_non_identity_mapping() -> bool {
    translation_test::run()
}

pub fn map_page(virtual_address: u64, physical_address: u64, permissions: PagePermissions) -> bool {
    tables::map_page(virtual_address, physical_address, permissions)
}

pub fn unmap_page(virtual_address: u64) -> bool {
    tables::unmap_page(virtual_address)
}

pub fn translate_address(virtual_address: u64) -> Option<u64> {
    tables::translate_address(virtual_address)
}
