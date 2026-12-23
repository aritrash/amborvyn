/*
 * Filename: font.rs
 * Purpose: Provides the native bitmap font abstraction and ASCII glyph lookup.
 */

#[path = "font_data.rs"]
mod font_data;

pub const FONT_WIDTH: usize = 8;
pub const FONT_HEIGHT: usize = 8;
pub const FIRST_GLYPH: u8 = 32;
pub const LAST_GLYPH: u8 = 126;

pub struct BitmapFont;

impl BitmapFont {
    pub const fn new() -> Self {
        Self
    }

    pub fn glyph(&self, character: char) -> Option<&'static [u8; FONT_HEIGHT]> {
        let code = character as u32;
        if !(FIRST_GLYPH as u32..=LAST_GLYPH as u32).contains(&code) {
            return None;
        }
        Some(&font_data::GLYPHS[(code - FIRST_GLYPH as u32) as usize])
    }

    pub fn glyph_or_fallback(&self, character: char) -> &'static [u8; FONT_HEIGHT] {
        self.glyph(character)
            .unwrap_or(&font_data::GLYPHS[(b'?' - FIRST_GLYPH) as usize])
    }
}
