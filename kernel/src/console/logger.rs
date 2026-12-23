/*
 * Filename: logger.rs
 * Purpose: Fans the kernel's single formatted byte stream out to UART and an optional framebuffer terminal.
 */

use spin::Mutex;

use crate::graphics::framebuffer::Framebuffer;
use crate::drivers::virtio::{gpu, queue::VirtQueue};

const EARLY_LOG_CAPACITY: usize = 32 * 1024;

enum DisplayBackend {
    Virtio(VirtQueue),
    Direct,
}

struct DisplayTerminal {
    framebuffer: Framebuffer,
    backend: DisplayBackend,
    cursor_x: usize,
    cursor_y: usize,
    scale: usize,
}

impl DisplayTerminal {
    fn new(framebuffer: Framebuffer, backend: DisplayBackend, scale: usize) -> Self {
        framebuffer.clear(0, 0, 0);
        Self { framebuffer, backend, cursor_x: 0, cursor_y: 0, scale: scale.max(1) }
    }

    fn columns(&self) -> usize { self.framebuffer.width as usize / (8 * self.scale) }
    fn rows(&self) -> usize { self.framebuffer.height as usize / (8 * self.scale) }

    fn newline(&mut self) {
        self.cursor_x = 0;
        self.cursor_y += 1;
        if self.cursor_y >= self.rows() {
            self.framebuffer.scroll_text_rows(8 * self.scale);
            self.cursor_y = self.rows().saturating_sub(1);
        }
    }

    fn write_byte(&mut self, byte: u8) -> bool {
        match byte {
            b'\r' => self.cursor_x = 0,
            b'\n' => { self.newline(); return true; }
            b'\t' => self.cursor_x = (self.cursor_x + 4) & !3,
            0x08 | 0x7f => self.cursor_x = self.cursor_x.saturating_sub(1),
            0x20..=0x7e => {
                if self.cursor_x >= self.columns() { self.newline(); }
                let renderer = crate::graphics::text::TextRenderer::new(&self.framebuffer, self.scale);
                renderer.draw_char(self.cursor_x * 8 * self.scale, self.cursor_y * 8 * self.scale, byte as char, crate::graphics::color::Color::WHITE, crate::graphics::color::Color::BLACK);
                self.cursor_x += 1;
            }
            _ => {}
        }
        false
    }

    fn present(&mut self) {
        match &mut self.backend {
            DisplayBackend::Virtio(queue) => { let _ = gpu::refresh_display(queue, &self.framebuffer); }
            DisplayBackend::Direct => {
                let start = self.framebuffer.address & !63;
                let end = self.framebuffer.address.saturating_add(self.framebuffer.size as usize);
                let mut address = start;
                while address < end {
                    unsafe { core::arch::asm!("dc cvac, {}", in(reg) address, options(nostack, preserves_flags)); }
                    address = address.saturating_add(64);
                }
                unsafe { core::arch::asm!("dsb sy", options(nostack, preserves_flags)); }
            }
        }
    }
}

struct LoggerState {
    early: [u8; EARLY_LOG_CAPACITY],
    early_len: usize,
    display: Option<DisplayTerminal>,
}

impl LoggerState {
    const fn new() -> Self { Self { early: [0; EARLY_LOG_CAPACITY], early_len: 0, display: None } }

    fn remember(&mut self, byte: u8) {
        if self.early_len < EARLY_LOG_CAPACITY {
            self.early[self.early_len] = byte;
            self.early_len += 1;
        } else {
            self.early.copy_within(1.., 0);
            self.early[EARLY_LOG_CAPACITY - 1] = byte;
        }
    }
}

static LOGGER: Mutex<LoggerState> = Mutex::new(LoggerState::new());

pub(crate) fn write_byte(byte: u8) {
    crate::console::uart::raw_putc(byte);
    let mut state = LOGGER.lock();
    if state.display.is_none() { state.remember(byte); }
    if let Some(display) = state.display.as_mut() {
        let should_present = display.write_byte(byte);
        if should_present { display.present(); }
    }
}

pub(crate) fn write_str(message: &str) {
    for byte in message.bytes() {
        if byte == b'\n' { crate::console::uart::raw_putc(b'\r'); }
        write_byte(byte);
    }
}

pub(crate) fn write_hex(value: u64) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    write_str("0x");
    for shift in (0..16).rev() { write_byte(HEX[((value >> (shift * 4)) & 0xF) as usize]); }
}

pub(crate) fn write_dec(mut value: u64) {
    if value == 0 { write_byte(b'0'); return; }
    let mut digits = [0u8; 20];
    let mut length = 0;
    while value > 0 { digits[length] = b'0' + (value % 10) as u8; value /= 10; length += 1; }
    while length > 0 { length -= 1; write_byte(digits[length]); }
}

pub(crate) fn attach_display(framebuffer: Framebuffer, queue: VirtQueue) {
    if !cfg!(feature = "desktop") { return; }
    let mut state = LOGGER.lock();
    let mut display = DisplayTerminal::new(framebuffer, DisplayBackend::Virtio(queue), 2);
    for index in 0..state.early_len { display.write_byte(state.early[index]); }
    display.present();
    state.display = Some(display);
}

#[cfg(feature = "pi4")]
pub(crate) fn attach_direct_framebuffer(framebuffer: Framebuffer) {
    if !cfg!(feature = "desktop") { return; }
    let mut state = LOGGER.lock();
    let mut display = DisplayTerminal::new(framebuffer, DisplayBackend::Direct, 2);
    for index in 0..state.early_len { display.write_byte(state.early[index]); }
    display.present();
    state.display = Some(display);
}
