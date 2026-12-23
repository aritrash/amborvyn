/*
 * Filename: pi4.rs
 * Purpose: Requests a firmware-owned HDMI framebuffer on BCM2711 and exposes it to the console.
 */

use super::framebuffer::Framebuffer;

pub fn initialize() -> Option<Framebuffer> {
    const WIDTH: u32 = 1280;
    const HEIGHT: u32 = 720;
    crate::uart_puts("[PI4-GPU] Requesting 1280x720x32 firmware framebuffer...\n");
    let (address, actual_width, actual_height, pitch, size) = crate::platform::bcm2711::mailbox::allocate_framebuffer(WIDTH, HEIGHT)?;
    let framebuffer = Framebuffer::from_external(address, actual_width, actual_height, pitch, size)?;
    crate::uart_puts("[PI4-GPU] Framebuffer physical address: ");
    crate::uart_put_hex(address as u64);
    crate::uart_puts(" | Pitch: ");
    crate::uart_put_hex(pitch as u64);
    crate::uart_puts(" | Size: ");
    crate::uart_put_hex(size as u64);
    crate::uart_puts("\n");
    Some(framebuffer)
}
