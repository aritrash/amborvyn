/*
 * Filename: uart.rs
 * Purpose: Initializes the platform debug UART and provides low-level serial output helpers.
 */

#[cfg(not(feature = "pi4"))]
const UART_BASE: usize = 0x0900_0000;
#[cfg(not(feature = "pi4"))]
const UART_DR: usize = 0x00;
#[cfg(not(feature = "pi4"))]
const UART_FR: usize = 0x18;
#[cfg(not(feature = "pi4"))]
const UART_IBRD: usize = 0x24;
#[cfg(not(feature = "pi4"))]
const UART_FBRD: usize = 0x28;
#[cfg(not(feature = "pi4"))]
const UART_LCR_H: usize = 0x2C;
#[cfg(not(feature = "pi4"))]
const UART_CR: usize = 0x30;

#[cfg(feature = "pi4")]
const GPIO_BASE: usize = 0xFE20_0000;
#[cfg(feature = "pi4")]
const AUX_BASE: usize = 0xFE21_5000;
#[cfg(feature = "pi4")]
const AUX_ENABLES: usize = 0x04;
#[cfg(feature = "pi4")]
const AUX_MU_IO: usize = 0x40;
#[cfg(feature = "pi4")]
const AUX_MU_IER: usize = 0x44;
#[cfg(feature = "pi4")]
const AUX_MU_IIR: usize = 0x48;
#[cfg(feature = "pi4")]
const AUX_MU_LCR: usize = 0x4C;
#[cfg(feature = "pi4")]
const AUX_MU_MCR: usize = 0x50;
#[cfg(feature = "pi4")]
const AUX_MU_LSR: usize = 0x54;
#[cfg(feature = "pi4")]
const AUX_MU_CNTL: usize = 0x60;
#[cfg(feature = "pi4")]
const AUX_MU_BAUD: usize = 0x68;

#[cfg(not(feature = "pi4"))]
unsafe fn uart_write(offset: usize, value: u32) {
    unsafe { core::ptr::write_volatile((UART_BASE + offset) as *mut u32, value); }
}

#[cfg(not(feature = "pi4"))]
unsafe fn uart_read(offset: usize) -> u32 {
    unsafe { core::ptr::read_volatile((UART_BASE + offset) as *const u32) }
}

#[cfg(feature = "pi4")]
unsafe fn gpio_write(offset: usize, value: u32) {
    unsafe { core::ptr::write_volatile((GPIO_BASE + offset) as *mut u32, value); }
}

#[cfg(feature = "pi4")]
unsafe fn gpio_read(offset: usize) -> u32 {
    unsafe { core::ptr::read_volatile((GPIO_BASE + offset) as *const u32) }
}

#[cfg(feature = "pi4")]
unsafe fn aux_write(offset: usize, value: u32) {
    unsafe { core::ptr::write_volatile((AUX_BASE + offset) as *mut u32, value); }
}

#[cfg(feature = "pi4")]
unsafe fn aux_read(offset: usize) -> u32 {
    unsafe { core::ptr::read_volatile((AUX_BASE + offset) as *const u32) }
}

pub(crate) fn uart_init() {
    #[cfg(not(feature = "pi4"))]
    unsafe {
        uart_write(UART_CR, 0);
        uart_write(UART_IBRD, 13);
        uart_write(UART_FBRD, 1);
        uart_write(UART_LCR_H, (3 << 5) | (1 << 4));
        uart_write(UART_CR, (1 << 0) | (1 << 8) | (1 << 9));
    }

    #[cfg(feature = "pi4")]
    unsafe {
        // Route GPIO14/15 to ALT5 (mini-UART TXD1/RXD1).
        let mut function_select = gpio_read(0x04);
        function_select &= !((0b111 << 12) | (0b111 << 15));
        function_select |= (0b010 << 12) | (0b010 << 15);
        gpio_write(0x04, function_select);

        // Disable pulls on GPIO14/15 using BCM2711's GPPUPPDN registers.
        let mut pulls = gpio_read(0xE4);
        pulls &= !((0b11 << 28) | (0b11 << 30));
        gpio_write(0xE4, pulls);

        // core_freq=250 in config.txt fixes the mini-UART source clock at 250 MHz.
        core::ptr::write_volatile((AUX_BASE + AUX_ENABLES) as *mut u32, 1);
        aux_write(AUX_MU_CNTL, 0);
        aux_write(AUX_MU_IER, 0);
        aux_write(AUX_MU_IIR, 0xC6);
        aux_write(AUX_MU_LCR, 3);
        aux_write(AUX_MU_MCR, 0);
        aux_write(AUX_MU_BAUD, 270);
        aux_write(AUX_MU_CNTL, 3);
    }
}

pub(crate) fn raw_putc(character: u8) {
    #[cfg(not(feature = "pi4"))]
    unsafe {
        while uart_read(UART_FR) & (1 << 5) != 0 {}
        uart_write(UART_DR, character as u32);
    }

    #[cfg(feature = "pi4")]
    unsafe {
        while aux_read(AUX_MU_LSR) & (1 << 5) == 0 {}
        aux_write(AUX_MU_IO, character as u32);
    }
}

pub(crate) fn raw_puts(message: &str) {
    for character in message.bytes() {
        if character == b'\n' { raw_putc(b'\r'); }
        raw_putc(character);
    }
}
