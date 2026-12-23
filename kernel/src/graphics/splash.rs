/*
 * Filename: splash.rs
 * Purpose: Embeds and renders the .amborvyn boot branding asset.
 */

use super::framebuffer::Framebuffer;

pub const WIDTH: usize = 1080;
pub const HEIGHT: usize = 2400;
pub const BYTES_PER_PIXEL: usize = 3;
pub const DATA_SIZE: usize = WIDTH * HEIGHT * BYTES_PER_PIXEL;

#[used]
#[unsafe(link_section = ".rodata.splash")]
pub static IMAGE: [u8; DATA_SIZE] = *include_bytes!("../../../assets/generated/splash.rgb");

pub fn render(framebuffer: &Framebuffer) -> bool {
    framebuffer.draw_rgb888(&IMAGE)
}
