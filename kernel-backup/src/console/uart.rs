/*
 * Filename: uart.rs
 * Purpose: Initializes the PL011 UART and provides low-level serial output helpers.
 */

// UART base address and register offsets for PL011 UART
const UART_BASE: usize = 0x0900_0000;
const UART_DR: usize = 0x00;
const UART_FR: usize = 0x18;
const UART_IBRD: usize = 0x24;
const UART_FBRD: usize = 0x28;
const UART_LCR_H: usize = 0x2C;
const UART_CR: usize = 0x30;

// UART helper functions

unsafe fn uart_write(offset: usize, value: u32) {
    unsafe {
        core::ptr::write_volatile((UART_BASE + offset) as *mut u32, value);
    }
}

unsafe fn uart_read(offset: usize) -> u32 {
    unsafe { core::ptr::read_volatile((UART_BASE + offset) as *const u32) }
}

pub(crate) fn uart_init() {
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

pub(crate) fn uart_put_hex(value: u64) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";

    uart_puts("0x");

    for shift in (0..16).rev() {
        uart_putc(HEX[((value >> (shift * 4)) & 0xF) as usize]);
    }
}

pub(crate) fn uart_put_dec(mut value: u64) {
    if value == 0 {
        uart_putc(b'0');
        return;
    }

    let mut digits = [0u8; 20];
    let mut length = 0;

    while value > 0 {
        digits[length] = b'0' + (value % 10) as u8;
        value /= 10;
        length += 1;
    }

    while length > 0 {
        length -= 1;
        uart_putc(digits[length]);
    }
}

