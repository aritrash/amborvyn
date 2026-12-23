/*
 * Filename: renderer.rs
 * Purpose: Rasterises native bitmap font glyphs onto the Amborvyn framebuffer.
 */

use super::font::{BitmapFont, FONT_HEIGHT, FONT_WIDTH};
use crate::graphics::color::Color;
use crate::graphics::framebuffer::Framebuffer;

pub struct TextRenderer<'a> {
    framebuffer: &'a Framebuffer,
    font: BitmapFont,
    scale: usize,
}

impl<'a> TextRenderer<'a> {
    pub fn new(framebuffer: &'a Framebuffer, scale: usize) -> Self {
        Self {
            framebuffer,
            font: BitmapFont::new(),
            scale: scale.max(1),
        }
    }

    pub fn cell_width(&self) -> usize {
        FONT_WIDTH * self.scale
    }

    pub fn cell_height(&self) -> usize {
        FONT_HEIGHT * self.scale
    }

    pub fn draw_char(
        &self,
        x: usize,
        y: usize,
        character: char,
        foreground: Color,
        background: Color,
    ) {
        let glyph = self.font.glyph_or_fallback(character);

        for (row, bits) in glyph.iter().enumerate() {
            for column in 0..FONT_WIDTH {
                let color = if bits & (1 << column) != 0 {
                    foreground
                } else {
                    background
                };
                let px = x.saturating_add(column * self.scale);
                let py = y.saturating_add(row * self.scale);

                for dy in 0..self.scale {
                    for dx in 0..self.scale {
                        self.framebuffer.put_pixel(
                            px.saturating_add(dx),
                            py.saturating_add(dy),
                            color.red,
                            color.green,
                            color.blue,
                        );
                    }
                }
            }
        }
    }

    pub fn draw_string(
        &self,
        x: usize,
        y: usize,
        text: &str,
        foreground: Color,
        background: Color,
    ) {
        let mut cursor_x = x;
        let mut cursor_y = y;

        for character in text.chars() {
            match character {
                '\n' => {
                    cursor_x = x;
                    cursor_y = cursor_y.saturating_add(self.cell_height());
                }
                '\r' => cursor_x = x,
                _ => {
                    self.draw_char(cursor_x, cursor_y, character, foreground, background);
                    cursor_x = cursor_x.saturating_add(self.cell_width());
                }
            }
        }
    }
}
