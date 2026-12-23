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

#[repr(C, align(4096))]
pub struct FramebufferMemory {
    pub pixels: [u8; FRAMEBUFFER_SIZE],
}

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
    pub fn initialize() -> Self {
        let address = unsafe { core::ptr::addr_of_mut!(FRAMEBUFFER.pixels) as usize };

        Self {
            address,
            width: DISPLAY_WIDTH as u32,
            height: DISPLAY_HEIGHT as u32,
            stride: FRAMEBUFFER_STRIDE as u32,
            size: FRAMEBUFFER_SIZE as u32,
            format: PIXEL_FORMAT_B8G8R8X8_UNORM,
        }
    }

    pub fn clear(&self, red: u8, green: u8, blue: u8) {
        self.fill_rect(
            0,
            0,
            DISPLAY_WIDTH,
            DISPLAY_HEIGHT,
            super::color::Color::rgb(red, green, blue),
        );
    }

    pub fn put_pixel(&self, x: usize, y: usize, red: u8, green: u8, blue: u8) {
        if x >= DISPLAY_WIDTH || y >= DISPLAY_HEIGHT {
            return;
        }

        let offset = y * FRAMEBUFFER_STRIDE + x * BYTES_PER_PIXEL;

        unsafe {
            let pixel = (self.address + offset) as *mut u8;
            core::ptr::write_volatile(pixel, blue);
            core::ptr::write_volatile(pixel.add(1), green);
            core::ptr::write_volatile(pixel.add(2), red);
            core::ptr::write_volatile(pixel.add(3), 0xFF);
        }
    }

    pub fn draw_test_pattern(&self) {
        for y in 0..DISPLAY_HEIGHT {
            for x in 0..DISPLAY_WIDTH {
                let red = ((x * 255) / DISPLAY_WIDTH) as u8;
                let green = ((y * 255) / DISPLAY_HEIGHT) as u8;
                let blue = 0x80;
                self.put_pixel(x, y, red, green, blue);
            }
        }
    }

    pub fn draw_rgb888(&self, image: &[u8]) -> bool {
        if image.len() != DISPLAY_WIDTH * DISPLAY_HEIGHT * 3 {
            return false;
        }

        for index in 0..(DISPLAY_WIDTH * DISPLAY_HEIGHT) {
            let source = index * 3;
            let destination = index * BYTES_PER_PIXEL;

            unsafe {
                let pixel = (self.address + destination) as *mut u8;
                core::ptr::write_volatile(pixel, image[source + 2]);
                core::ptr::write_volatile(pixel.add(1), image[source + 1]);
                core::ptr::write_volatile(pixel.add(2), image[source]);
                core::ptr::write_volatile(pixel.add(3), 0xFF);
            }
        }

        true
    }
}
