/*
 * Filename: framebuffer.rs
 * Purpose: Defines the 1080x2400 graphics framebuffer, its pixel format,
 *          memory layout and basic pixel-writing operations.
 */

pub const DISPLAY_WIDTH: usize = 1080;
pub const DISPLAY_HEIGHT: usize = 2400;
pub const BYTES_PER_PIXEL: usize = 4;
pub const FRAMEBUFFER_STRIDE: usize = DISPLAY_WIDTH * BYTES_PER_PIXEL;
pub const FRAMEBUFFER_SIZE: usize = FRAMEBUFFER_STRIDE * DISPLAY_HEIGHT;

pub const PIXEL_FORMAT_B8G8R8X8_UNORM: u32 = 2;

#[cfg(not(feature = "pi4"))]
#[repr(C, align(4096))]
pub struct FramebufferMemory {
    pub pixels: [u8; FRAMEBUFFER_SIZE],
}

#[cfg(not(feature = "pi4"))]
static mut FRAMEBUFFER: FramebufferMemory = FramebufferMemory {
    pixels: [0; FRAMEBUFFER_SIZE],
};

#[derive(Clone, Copy)]
pub struct Framebuffer {
    pub address: usize,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub size: u32,
    pub format: u32,
}

impl Framebuffer {
    #[cfg(not(feature = "pi4"))]
    pub fn initialize() -> Self {
        let address = unsafe { core::ptr::addr_of_mut!(FRAMEBUFFER.pixels) as usize };
        Self { address, width: DISPLAY_WIDTH as u32, height: DISPLAY_HEIGHT as u32, stride: FRAMEBUFFER_STRIDE as u32, size: FRAMEBUFFER_SIZE as u32, format: PIXEL_FORMAT_B8G8R8X8_UNORM }
    }

    pub fn from_external(address: usize, width: u32, height: u32, stride: u32, size: u32) -> Option<Self> {
        let required = (stride as u64).checked_mul(height as u64)?;
        if address == 0 || width == 0 || height == 0 || stride < width.checked_mul(BYTES_PER_PIXEL as u32)? || required > size as u64 { return None; }
        Some(Self { address, width, height, stride, size, format: PIXEL_FORMAT_B8G8R8X8_UNORM })
    }

    pub fn clear(&self, red: u8, green: u8, blue: u8) {
        self.fill_rect(
            0,
            0,
            self.width as usize,
            self.height as usize,
            super::color::Color::rgb(red, green, blue),
        );
    }

    pub fn put_pixel(&self, x: usize, y: usize, red: u8, green: u8, blue: u8) {
        if x >= self.width as usize || y >= self.height as usize {
            return;
        }

        let offset = y * self.stride as usize + x * BYTES_PER_PIXEL;

        unsafe {
            let pixel = (self.address + offset) as *mut u8;
            core::ptr::write_volatile(pixel, blue);
            core::ptr::write_volatile(pixel.add(1), green);
            core::ptr::write_volatile(pixel.add(2), red);
            core::ptr::write_volatile(pixel.add(3), 0xFF);
        }
    }

    pub fn scroll_text_rows(&self, pixel_rows: usize) {
        let width = self.width as usize;
        let height = self.height as usize;
        let stride = self.stride as usize;
        let pixel_rows = pixel_rows.min(height);
        let bytes_to_move = (height - pixel_rows) * stride;
        unsafe {
            core::ptr::copy((self.address + pixel_rows * stride) as *const u8, self.address as *mut u8, bytes_to_move);
        }
        self.fill_rect(0, height - pixel_rows, width, pixel_rows, super::color::Color::BLACK);
    }

    pub fn draw_test_pattern(&self) {
        let width = self.width as usize;
        let height = self.height as usize;
        for y in 0..height {
            for x in 0..width {
                let red = ((x * 255) / width) as u8;
                let green = ((y * 255) / height) as u8;
                let blue = 0x80;
                self.put_pixel(x, y, red, green, blue);
            }
        }
    }

    pub fn draw_rgb888(&self, image: &[u8]) -> bool {
        let width = self.width as usize;
        let height = self.height as usize;
        if image.len() != width * height * 3 { return false; }

        for y in 0..height {
            for x in 0..width {
                let index = y * width + x;
                let source = index * 3;
                let destination = y * self.stride as usize + x * BYTES_PER_PIXEL;

            unsafe {
                let pixel = (self.address + destination) as *mut u8;
                core::ptr::write_volatile(pixel, image[source + 2]);
                core::ptr::write_volatile(pixel.add(1), image[source + 1]);
                core::ptr::write_volatile(pixel.add(2), image[source]);
                core::ptr::write_volatile(pixel.add(3), 0xFF);
                }
            }
        }

        true
    }
}
