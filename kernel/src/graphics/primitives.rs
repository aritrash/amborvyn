/*
 * Filename: primitives.rs
 * Purpose: Implements framebuffer drawing primitives including rectangles,
 *          lines, gradients and RGB888 image blitting.
 */

use super::color::Color;
use super::framebuffer::{DISPLAY_HEIGHT, DISPLAY_WIDTH, Framebuffer};

impl Framebuffer {
    pub fn fill_rect(&self, x: usize, y: usize, width: usize, height: usize, color: Color) {
        if x >= DISPLAY_WIDTH || y >= DISPLAY_HEIGHT || width == 0 || height == 0 {
            return;
        }

        let right = x.saturating_add(width).min(DISPLAY_WIDTH);
        let bottom = y.saturating_add(height).min(DISPLAY_HEIGHT);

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
        let length = if horizontal {
            DISPLAY_WIDTH
        } else {
            DISPLAY_HEIGHT
        };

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
                self.fill_rect(position, 0, 1, DISPLAY_HEIGHT, color);
            } else {
                self.fill_rect(0, position, DISPLAY_WIDTH, 1, color);
            }
        }
    }
}
