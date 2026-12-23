/*
 *   Welcome, fellow unfortunate dev. If you're reading this, it
 *   probably means that you have either been hired to maintain
 *   this kernel, or you are trying to understand it for your own
 *   amusement. If its the former, good luck. If you're the latter,
 *   better stop here, and maybe go back to having a life, or see a
 *   therapist. Or if that doesn't work, look for the Linux kernel
 *   source code - its free.
 *
 *   I am Aritrash, and I am that masochist that spent his time writing
 *   this kernel, instead of having a life. This is a mobile OS that I am
 *   trying to write, not for fun but just because I want to get away
 *   from some of the things that have happened in my personal life, and
 *   it seems better to be busy in something than have twisted thoughts
 *   in the head.
 *
 *   I am not an expert in Rust, aarch64 assembly or anything used in
 *   this codebase. Though I do have some experience in programming and
 *   kernels, I do not claim to be an expert and my codebase is bug free.
 *
 *   I just think that its better to write an operating system than to
 *   think I'd feel better dead.
 */

// Freestanding attributes - DO NOT TOUCH
#![no_std]
#![no_main]

/*
 *   Modules inside kernel/src which are necessary for the
 *   kernel to function properly. Rust being the mindfuc*k and
 *   a half it is, omitting even one of these will print a mile
 *   and a half long error list.
 */

mod arch;
mod boot;
mod console;
mod drivers;
mod graphics;
mod memory;
mod platform;

use core::arch::global_asm;
pub(crate) use console::uart::uart_init;
use console::logger::{write_byte as uart_putc, write_dec as uart_put_dec, write_hex as uart_put_hex, write_str as uart_puts};

extern crate alloc;

/*
 *   This is the path to the boot assembly code for the
 *   kernel. If you are drunk, high or a masochist, you can change
 *   the path. But if you are sane, DO NOT TOUCH THIS.
 */

#[cfg(not(feature = "pi4"))]
global_asm!(include_str!("../../boot/aarch64/boot.S"));

#[cfg(feature = "pi4")]
global_asm!(include_str!("../../boot/aarch64/boot-pi4.S"));

#[unsafe(no_mangle)]
pub extern "C" fn rust_main(fdt_address: usize) -> ! {
    /*
     *   This is the entry point for the Rust kernel. It is called
     *   from the assembly boot code after the CPU has been
     *   initialized and the stack has been set up.
     */

    // Initialize the boot progress tracker
    let mut boot_progress = boot::progress::BootProgress::new();

    // Initialize the UART for serial output
    uart_init();

    // Bring up the Pi HDMI console before the shared boot sequence so early
    // CPU, FDT, memory and MMU diagnostics are mirrored from the beginning.
    #[cfg(all(feature = "pi4", feature = "desktop"))]
    {
        uart_puts("[PI4] Initializing BCM2711 HDMI framebuffer...\n");
        match graphics::pi4::initialize() {
            Some(framebuffer) => {
                console::logger::attach_direct_framebuffer(framebuffer);
                uart_puts("[PI4] HDMI console attached; UART output is mirrored\n");
            }
            None => uart_puts("[PI4] HDMI framebuffer unavailable; continuing on mini-UART\n"),
        }
    }

    #[cfg(all(feature = "pi4", not(feature = "desktop")))]
    uart_puts("[PI4] HDMI boot log console disabled by the selected mobile profile\n");

    boot::sequence::initialize(fdt_address, &mut boot_progress);

    /*
     *   This is a breakpoint to trigger an exception for debugging
     *   purposes. Keep this commented out, unless you want an exception
     *   to constantly stop the kernel from booting, and you keep on
     *   searching the entire codebase for the entire day.
     */

    // unsafe { core::arch::asm!("brk #0", options(nomem, nostack)); }

    /*
     *   Probes for devices on the system. This is where we would initialize
     *   drivers for devices such as VirtIO, PCI, USB, etc.
     */

    #[cfg(not(feature = "pi4"))]
    {
        // Initialize persistent storage independently of the GPU.
        let _mounted_filesystem = drivers::storage::boot::initialize();
        graphics::boot::initialize(&mut boot_progress);
    }

    // Wait for events (wfe) infinite loop to keep the kernel running
    loop {
        unsafe {
            core::arch::asm!("wfe", options(nomem, nostack));
        }
    }
}

/*
 *   This is the panic handler for the kernel. It is called when a panic occurs
 *   in the kernel, and then enters an infinite loop, effectively halting the kernel.
 */

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    uart_puts("\n[KERNEL PANIC]\n");

    // Wait for events (wfe) infinite loop to keep the kernel running
    loop {
        unsafe {
            core::arch::asm!("wfe", options(nomem, nostack));
        }
    }
}

/*
 *   The kernel code is intentionally small, and I have tried to comment as much
 *   bullsh*t as possible. The codebase is divided into modules to help
 *   organize and maintain the code, so the number of people cussing me out
 *   can be minimized.
 *
 *   If you feel like you have some queries regarding this mess, feel free to
 *   access AI tools like ChatGPT, Gemini or Claude. If you still have issues,
 *   mail me at aritrashsarkarofficial@gmail.com - though if the AI tools couldn't
 *   clear your doubts, chances of me being able to do so are slim.
 */
