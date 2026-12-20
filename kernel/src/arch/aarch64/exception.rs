use core::arch::global_asm;

global_asm!(include_str!("exception.S"));

fn uart_hex(value: u64) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";

    crate::uart_puts("0x");

    for shift in (0..16).rev() {
        let digit = ((value >> (shift * 4)) & 0xF) as usize;
        crate::uart_putc(HEX[digit]);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_exception_handler(esr: u64, elr: u64, far: u64, spsr: u64) -> ! {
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
            core::arch::asm!("wfe", options(nomem, nostack));
        }
    }
}