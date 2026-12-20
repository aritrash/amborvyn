#![no_std]
#![no_main]

mod arch;
mod graphics;

use core::arch::global_asm;

global_asm!(include_str!("../../boot/aarch64/boot.S"));

const UART_BASE: usize = 0x0900_0000;
const UART_DR: usize = 0x00;
const UART_FR: usize = 0x18;
const UART_IBRD: usize = 0x24;
const UART_FBRD: usize = 0x28;
const UART_LCR_H: usize = 0x2C;
const UART_CR: usize = 0x30;

unsafe fn uart_write(offset: usize, value: u32) {
    unsafe { core::ptr::write_volatile((UART_BASE + offset) as *mut u32, value); }
}

unsafe fn uart_read(offset: usize) -> u32 {
    unsafe { core::ptr::read_volatile((UART_BASE + offset) as *const u32) }
}

fn uart_init() {
    unsafe {
        uart_write(UART_CR, 0);
        uart_write(UART_IBRD, 13);
        uart_write(UART_FBRD, 1);
        uart_write(UART_LCR_H, (3 << 5) | (1 << 4));
        uart_write(UART_CR, (1 << 0) | (1 << 8) | (1 << 9));
    }
}

pub(crate) fn uart_putc(character: u8) {
    unsafe {
        while uart_read(UART_FR) & (1 << 5) != 0 {}
        uart_write(UART_DR, character as u32);
    }
}

pub(crate) fn uart_puts(message: &str) {
    for character in message.bytes() {
        if character == b'\n' {
            uart_putc(b'\r');
        }
        uart_putc(character);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_main() -> ! {
    uart_init();

    uart_puts("\n");
    uart_puts("====================================\n");
    uart_puts("             .amborvyn\n");
    uart_puts("====================================\n");
    uart_puts("ARM64 Kernel Initialization\n");
    uart_puts("------------------------------------\n");
    uart_puts("[ OK ] Rust kernel entry reached\n");
    uart_puts("[ OK ] PL011 UART initialized\n");
    uart_puts("[ OK ] Bootstrap stack established\n");
    uart_puts("------------------------------------\n");
    uart_puts("KERNEL STATUS: RUNNING\n");
    uart_puts("Welcome to .amborvyn.\n");

    //unsafe { core::arch::asm!("brk #0", options(nomem, nostack)); }

    loop {
        unsafe {
            core::arch::asm!("wfe", options(nomem, nostack));
        }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    uart_puts("\n[KERNEL PANIC]\n");

    loop {
        unsafe {
            core::arch::asm!("wfe", options(nomem, nostack));
        }
    }
}