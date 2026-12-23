/*
 * Filename: primitives.rs
 * Purpose: Implements framebuffer drawing primitives including rectangles,
 *          lines, gradients and RGB888 image blitting.
 */

use super::color::Color;
use super::framebuffer::Framebuffer;

impl Framebuffer {
    pub fn fill_rect(&self, x: usize, y: usize, width: usize, height: usize, color: Color) {
        let display_width = self.width as usize;
        let display_height = self.height as usize;
        if x >= display_width || y >= display_height || width == 0 || height == 0 { return; }

        let right = x.saturating_add(width).min(display_width);
        let bottom = y.saturating_add(height).min(display_height);

        for row in y..bottom {
            for column in x..right {
                self.put_pixel(column, row, color.red, color.green, color.blue);
            }
        }
    }

    pub fn draw_rect(&self, x: usize, y: usize, width: usize, height: usize, color: Color) {
        if width == 0 || height == 0 {
            return;
        }

        self.fill_rect(x, y, width, 1, color);

        if height > 1 {
            self.fill_rect(x, y + height - 1, width, 1, color);
        }

        if height > 2 {
            self.fill_rect(x, y + 1, 1, height - 2, color);

            if width > 1 {
                self.fill_rect(x + width - 1, y + 1, 1, height - 2, color);
            }
        }
    }

    pub fn draw_line(&self, x0: i32, y0: i32, x1: i32, y1: i32, color: Color) {
        let mut x = x0 as i64;
        let mut y = y0 as i64;
        let target_x = x1 as i64;
        let target_y = y1 as i64;

        let dx = (target_x - x).abs();
        let dy = -(target_y - y).abs();
        let sx = if x < target_x { 1 } else { -1 };
        let sy = if y < target_y { 1 } else { -1 };
        let mut error = dx + dy;

        loop {
            if x >= 0 && y >= 0 {
                self.put_pixel(x as usize, y as usize, color.red, color.green, color.blue);
            }

            if x == target_x && y == target_y {
                break;
            }

            let doubled_error = 2 * error;

            if doubled_error >= dy {
                error += dy;
                x += sx;
            }

            if doubled_error <= dx {
                error += dx;
                y += sy;
            }
        }
    }

    pub fn draw_gradient(&self, start: Color, end: Color, horizontal: bool) {
        let display_width = self.width as usize;
        let display_height = self.height as usize;
        let length = if horizontal { display_width } else { display_height };

        for position in 0..length {
            let interpolate = |a: u8, b: u8| -> u8 {
                let difference = b as i32 - a as i32;
                (a as i32 + difference * position as i32 / (length - 1) as i32) as u8
            };

            let color = Color::rgb(
                interpolate(start.red, end.red),
                interpolate(start.green, end.green),
                interpolate(start.blue, end.blue),
            );

            if horizontal {
                self.fill_rect(position, 0, 1, display_height, color);
            } else {
                self.fill_rect(0, position, display_width, 1, color);
            }
        }
    }
}
