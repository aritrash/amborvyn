/*
 * Filename: boot_screen.rs
 * Purpose: Renders the minimal Amborvyn boot progress interface.
 */

use crate::graphics::color::Color;
use crate::graphics::framebuffer::Framebuffer;

const BAR_WIDTH: usize = 720;
const BAR_HEIGHT: usize = 12;

pub struct BootScreen<'a> {
    framebuffer: &'a Framebuffer,
}

impl<'a> BootScreen<'a> {
    pub fn new(framebuffer: &'a Framebuffer) -> Self {
        Self { framebuffer }
    }

    pub fn initialize(&self) {
        self.framebuffer.clear(0, 0, 0);
        self.framebuffer.put_pixel(540, 1200, 255, 255, 255);
    }

    pub fn render_progress(&self, percentage: u8) {
        let percentage = percentage.min(100) as usize;
        let screen_width = self.framebuffer.width as usize;
        let screen_height = self.framebuffer.height as usize;
        let bar_width = BAR_WIDTH.min(screen_width);
        let bar_height = BAR_HEIGHT.min(screen_height);
        let start_x = (screen_width - bar_width) / 2;
        let start_y = (screen_height - bar_height) / 2;
        let filled_width = (bar_width * percentage) / 100;

        // Clear the previous progress bar.
        for y in start_y..start_y + bar_height {
            for x in start_x..start_x + bar_width {
                self.framebuffer.put_pixel(x, y, 0, 0, 0);
            }
        }

        // Render the completed portion in white.
        for y in start_y..start_y + bar_height {
            for x in start_x..start_x + filled_width {
                self.framebuffer.put_pixel(x, y, 255, 255, 255);
            }
        }
    }
}
