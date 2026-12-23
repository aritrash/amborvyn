/*
 * Filename: mod.rs
 * Purpose: Exposes graphics primitives and framebuffer functionality.
 */

pub mod boot_screen;
pub mod color;
pub mod framebuffer;
pub mod primitives;
pub mod splash;
pub mod text;

#[cfg(not(feature = "pi4"))]
pub mod boot;

#[cfg(feature = "pi4")]
pub mod pi4;
