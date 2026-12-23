/*
 * Filename: terminal.rs
 * Purpose: Terminal policy and control-sequence parsing for framebuffer console output.
 * Note: The initial logger implements CR, LF, TAB and backspace; ANSI parsing is a later increment.
 */

pub const SUPPORTED_CONTROLS: &[&str] = &["CR", "LF", "TAB", "BACKSPACE"];
