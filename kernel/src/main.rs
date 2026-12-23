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
mod drivers;
mod graphics;
mod memory;

use core::arch::global_asm;
use graphics::boot_screen::BootScreen;
use graphics::splash;

extern crate alloc;

/*
 *   This is the path to the boot assembly code for the
 *   kernel. If you are drunk, high or a masochist, you can change
 *   the path. But if you are sane, DO NOT TOUCH THIS.
 */

global_asm!(include_str!("../../boot/aarch64/boot.S"));

// UART base address and register offsets for PL011 UART
const UART_BASE: usize = 0x0900_0000;
const UART_DR: usize = 0x00;
const UART_FR: usize = 0x18;
const UART_IBRD: usize = 0x24;
const UART_FBRD: usize = 0x28;
const UART_LCR_H: usize = 0x2C;
const UART_CR: usize = 0x30;

// UART helper functions

unsafe fn uart_write(offset: usize, value: u32) {
    unsafe {
        core::ptr::write_volatile((UART_BASE + offset) as *mut u32, value);
    }
}

unsafe fn uart_read(offset: usize) -> u32 {
    unsafe { core::ptr::read_volatile((UART_BASE + offset) as *const u32) }
}

fn uart_init() {
    unsafe {
        uart_write(UART_CR, 0);
        uart_write(UART_IBRD, 13);
        uart_write(UART_FBRD, 1);
        uart_write(UART_LCR_H, (3 << 5) | (1 << 4));
        uart_write(UART_CR, (1 << 0) | (1 << 8) | (1 << 9));
    }
}

pub(crate) fn uart_putc(character: u8) {
    unsafe {
        while uart_read(UART_FR) & (1 << 5) != 0 {}
        uart_write(UART_DR, character as u32);
    }
}

pub(crate) fn uart_puts(message: &str) {
    for character in message.bytes() {
        if character == b'\n' {
            uart_putc(b'\r');
        }
        uart_putc(character);
    }
}

pub(crate) fn uart_put_hex(value: u64) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";

    uart_puts("0x");

    for shift in (0..16).rev() {
        uart_putc(HEX[((value >> (shift * 4)) & 0xF) as usize]);
    }
}

pub(crate) fn uart_put_dec(mut value: u64) {
    if value == 0 {
        uart_putc(b'0');
        return;
    }

    let mut digits = [0u8; 20];
    let mut length = 0;

    while value > 0 {
        digits[length] = b'0' + (value % 10) as u8;
        value /= 10;
        length += 1;
    }

    while length > 0 {
        length -= 1;
        uart_putc(digits[length]);
    }
}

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

    // Discover the processor topology before memory initialization.
    let boot_cpu_id = match crate::memory::fdt::discover_cpus(fdt_address) {
        Some(id) => id,
        None => {
            uart_puts("[KERNEL] CPU topology discovery failed. Halting.\n");
            loop {
                core::hint::spin_loop();
            }
        }
    };

    // Validate the primary CPU's logical identity.
    if boot_cpu_id != 0 {
        uart_puts("[KERNEL] Primary CPU is not logical CPU 0. Halting.\n");
        loop {
            core::hint::spin_loop();
        }
    }

    // Initialize CPU-local exception state.
    if !crate::arch::aarch64::exception::initialize_current_cpu(boot_cpu_id) {
        uart_puts("[KERNEL] CPU-local exception initialization failed.\n");
        loop {
            core::hint::spin_loop();
        }
    }

    // Discover and validate physical memory before continuing kernel initialization.
    memory::initialize(fdt_address);

    // Track boot process
    boot_progress.complete(boot::progress::BootStage::KernelEntry);
    boot_progress.complete(boot::progress::BootStage::ExceptionSubsystem);
    boot_progress.complete(boot::progress::BootStage::UartInitialization);

    crate::arch::aarch64::mmu_diag::inspect();

    // Prepare the MMU for activation
    if !crate::memory::mmu::prepare() {
        crate::uart_puts("[KERNEL] MMU preparation failed. Halting.\n");
        loop {
            core::hint::spin_loop();
        }
    }

    // Activate the MMU for virtual address translation
    if !crate::memory::mmu::activate() {
        crate::uart_puts("[KERNEL] MMU activation failed. Halting.\n");
        loop {
            core::hint::spin_loop();
        }
    }

    crate::uart_puts("[KERNEL] UART operational after MMU activation.\n");

    // Verify MMU functionality and memory access permissions
    if !crate::arch::aarch64::mmu_diag::inspect_active() {
        crate::uart_puts("[KERNEL] Active MMU verification failed.\n");
        loop {
            core::hint::spin_loop();
        }
    }

    // Verify that the MMU is correctly enforcing access permissions
    // and non-identity mappings
    if !crate::memory::mmu::verify_accesses() {
        crate::uart_puts("[KERNEL] MMU memory access verification failed. Halting.\n");
        loop {
            core::hint::spin_loop();
        }
    }

    // Verify that the MMU is correctly enforcing non-identity mappings
    if !crate::memory::mmu::verify_non_identity_mapping() {
        crate::uart_puts("[KERNEL] Non-identity translation verification failed. Halting.\n");
        loop {
            core::hint::spin_loop();
        }
    }

    // Initialize the global heap after the MMU is active and verified.
    if !memory::heap::initialize() {
        uart_puts("[KERNEL] Heap initialization failed. Halting.\n");
        loop {
            core::hint::spin_loop();
        }
    }

    // Verify dynamic allocation and deallocation.
    if !memory::heap::self_test() {
        uart_puts("[KERNEL] Heap self-test failed. Halting.\n");
        loop {
            core::hint::spin_loop();
        }
    }

    // Kernel banner and status messages
    uart_puts("\n");
    uart_puts("====================================\n");
    uart_puts("             .amborvyn\n");
    uart_puts("====================================\n");
    uart_puts("ARM64 Kernel Initialization\n");
    uart_puts("------------------------------------\n");
    uart_puts("[ OK ] Rust kernel entry reached\n");
    uart_puts("[ OK ] PL011 UART initialized\n");
    uart_puts("[ OK ] Bootstrap stack established\n");
    uart_puts("------------------------------------\n");
    uart_puts("KERNEL STATUS: RUNNING\n");
    uart_puts("Welcome to .amborvyn.\n");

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

    let mut _mounted_filesystem = None;

    // Initialize persistent storage independently of the GPU.
    if let Some(block_device) =
        drivers::virtio::mmio::probe_device(drivers::virtio::mmio::VIRTIO_DEVICE_BLOCK)
    {
        uart_puts("[VIRTIO-BLK] Initializing block transport...\n");

        match block_device.initialize(0) {
            Ok(()) => {
                uart_puts("[VIRTIO-BLK] Transport initialized\n");

                match drivers::virtio::queue::initialize(&block_device) {
                    Ok(queue) => {
                        uart_puts("[VIRTIO-BLK] Request queue initialized\n");

                        match drivers::virtio::block::BlockDevice::initialize(&block_device, queue)
                        {
                            Ok(mut storage) => {
                                let mut sector = [0u8; 512];

                                uart_puts("[VIRTIO-BLK] Reading sector zero...\n");

                                match storage.read_sector(0, &mut sector) {
                                    Ok(()) => {
                                        uart_puts("[VIRTIO-BLK] Sector zero read successfully\n");
                                        uart_puts("[VIRTIO-BLK] MBR signature bytes: ");
                                        uart_put_hex(sector[510] as u64);
                                        uart_puts(" ");
                                        uart_put_hex(sector[511] as u64);
                                        uart_puts("\n");
                                    }
                                    Err(_) => uart_puts("[VIRTIO-BLK] Sector read failed\n"),
                                }

                                uart_puts("[STORAGE] Creating disk reader...\n");

                                match drivers::storage::reader::SectorReader::whole_disk(storage) {
                                    Ok(disk) => {
                                        uart_puts("[GPT] Reading partition table...\n");

                                        match drivers::storage::partition::discover_data_partition(disk) {
                                            Ok((partition, info)) => {
                                                uart_puts("[GPT] Data partition found\n");
                                                uart_puts("[GPT] Start LBA: ");
                                                uart_put_hex(info.start_sector);
                                                uart_puts("\n[GPT] Sector count: ");
                                                uart_put_hex(info.sector_count);
                                                uart_puts("\n");

                                                uart_puts("[FAT] Mounting filesystem...\n");

                                                match drivers::storage::filesystem::MountedFilesystem::mount(partition) {
                                                    Ok(filesystem) => {
                                                        uart_puts("[FAT] Filesystem mounted successfully\n");

                                                        // Enumerate the root directory.
                                                        uart_puts("[FAT] Root directory:\n");

                                                        match filesystem.list_root() {
                                                            Ok(entries) => {
                                                                for entry in &entries {
                                                                    uart_puts("  ");
                                                                    uart_puts(entry.name.as_str());
                                                                    uart_puts("  ");

                                                                    if entry.is_directory {
                                                                        uart_puts("<DIR>\n");
                                                                    } else {
                                                                        uart_puts("FILE  ");
                                                                        uart_put_dec(entry.size);
                                                                        uart_puts(" bytes\n");
                                                                    }
                                                                }

                                                                uart_puts("[FAT] Directory enumeration complete\n");
                                                            }
                                                            Err(_) => uart_puts("[FAT] Directory enumeration failed\n"),
                                                        }

                                                        // Read README.TXT from the root directory.
                                                        uart_puts("[FAT] Opening README.TXT...\n");

                                                        let mut file_buffer = [0u8; 256];

                                                        match filesystem.read_root_file("README.TXT", &mut file_buffer) {
                                                            Ok(count) => {
                                                                uart_puts("[FAT] File read successfully: ");
                                                                uart_put_dec(count as u64);
                                                                uart_puts(" bytes\n");
                                                                uart_puts("[FAT] File contents begin:\n");

                                                                match core::str::from_utf8(&file_buffer[..count]) {
                                                                    Ok(contents) => uart_puts(contents),
                                                                    Err(_) => uart_puts("[FAT] File contains invalid UTF-8\n"),
                                                                }

                                                                uart_puts("\n[FAT] File contents end\n");
                                                            }
                                                            Err(_) => uart_puts("[FAT] File read failed\n"),
                                                        }

                                                        // Exercise the kernel-facing filesystem operations API.
                                                        let filesystem_ref = &filesystem;

                                                        uart_puts("[FSOPS] Listing root directory...\n");

                                                        match drivers::storage::fsops::list(filesystem_ref, "/") {
                                                            Ok(entries) => {
                                                                for entry in entries.iter() {
                                                                    uart_puts("  ");
                                                                    uart_puts(&entry.name);
                                                                    uart_puts(if entry.is_directory { " <DIR>\n" } else { " FILE\n" });
                                                                }
                                                            }
                                                            Err(_) => uart_puts("[FSOPS] Directory listing failed\n"),
                                                        }

                                                        uart_puts("[FSOPS] Opening /SYSTEM/INFO.TXT...\n");

                                                        match drivers::storage::fsops::open(filesystem_ref, "/SYSTEM/INFO.TXT") {
                                                            Ok(handle) => {
                                                                uart_puts("[FSOPS] File opened successfully\n");

                                                                let mut buffer = [0u8; 256];

                                                                match drivers::storage::fsops::read(filesystem_ref, &handle, &mut buffer) {
                                                                    Ok(count) => {
                                                                        uart_puts("[FSOPS] File read successfully: ");
                                                                        uart_put_dec(count as u64);
                                                                        uart_puts(" bytes\n");
                                                                        uart_puts("[FSOPS] File contents:\n");

                                                                        match core::str::from_utf8(&buffer[..count]) {
                                                                            Ok(contents) => uart_puts(contents),
                                                                            Err(_) => uart_puts("[FSOPS] Invalid UTF-8 content\n"),
                                                                        }

                                                                        uart_puts("\n");
                                                                    }
                                                                    Err(_) => uart_puts("[FSOPS] Read failed\n"),
                                                                }
                                                            }
                                                            Err(_) => uart_puts("[FSOPS] Open failed\n"),
                                                        }

                                                        // Retain ownership of the mounted filesystem exactly once.
                                                        _mounted_filesystem = Some(filesystem);
                                                        uart_puts("[STORAGE] Read-only mount retained\n");
                                                    }
                                                    Err(_) => uart_puts("[FAT] Mount failed\n"),
                                                }
                                            }
                                            Err(_) => uart_puts("[GPT] Data partition discovery failed\n"),
                                        }
                                    }
                                    Err(_) => uart_puts("[STORAGE] Disk reader initialization failed\n"),
                                }
                            }
                            Err(_) => uart_puts("[VIRTIO-BLK] Block device initialization failed\n"),
                        }
                    }
                    Err(_) => uart_puts("[VIRTIO-BLK] Queue initialization failed\n"),
                }
            }
            Err(_) => uart_puts("[VIRTIO-BLK] Transport initialization failed\n"),
        }
    } else {
        uart_puts("[VIRTIO-BLK] No block device detected\n");
    }

    let gpu_device = drivers::virtio::mmio::probe();
    boot_progress.complete(boot::progress::BootStage::DeviceDiscovery);

    if let Some(device) = gpu_device {
        uart_puts("[GPU] Initializing VirtIO transport...\n");

        match device.initialize(0) {
            Ok(()) => {
                uart_puts("[GPU] Transport initialized; FEATURES_OK confirmed\n");
                boot_progress.complete(boot::progress::BootStage::VirtioTransport);

                match drivers::virtio::queue::initialize(&device) {
                    Ok(mut queue) => {
                        uart_puts("[GPU] Control queue ready: ");
                        uart_put_hex(queue.size as u64);
                        uart_puts(" descriptors\n");
                        boot_progress.complete(boot::progress::BootStage::ControlQueue);

                        match drivers::virtio::gpu::query_display_info(&mut queue) {
                            Ok(()) => {
                                uart_puts("[GPU] Display discovery successful\n");
                                boot_progress.complete(boot::progress::BootStage::DisplayDiscovery);

                                /*
                                 * Initialize the logical framebuffer.
                                 * The target display resolution is 1080 x 2400.
                                 */
                                let framebuffer = graphics::framebuffer::Framebuffer::initialize();
                                boot_progress
                                    .complete(boot::progress::BootStage::FramebufferInitialization);

                                uart_puts("[GRAPHICS] Framebuffer allocated\n");
                                uart_puts("[GRAPHICS] Resolution: ");
                                uart_put_hex(framebuffer.width as u64);
                                uart_puts(" x ");
                                uart_put_hex(framebuffer.height as u64);
                                uart_puts("\n");

                                uart_puts("[GRAPHICS] Framebuffer address: ");
                                uart_put_hex(framebuffer.address as u64);
                                uart_puts("\n");

                                uart_puts("[GRAPHICS] Framebuffer size: ");
                                uart_put_hex(framebuffer.size as u64);
                                uart_puts(" bytes\n");

                                boot_progress
                                    .complete(boot::progress::BootStage::GraphicsInitialization);
                                boot_progress
                                    .complete(boot::progress::BootStage::BitmapFontInitialization);

                                // Initialize the black boot progress screen.
                                let boot_screen = BootScreen::new(&framebuffer);
                                boot_screen.initialize();
                                boot_screen.render_progress(boot_progress.percent());

                                // =====================================================
                                // GPU FRAMEBUFFER PRESENTATION
                                // Transfer the rendered framebuffer to the GPU.
                                // =====================================================

                                uart_puts("[GRAPHICS] Initializing display resource...\n");

                                match drivers::virtio::gpu::initialize_display(
                                    &mut queue,
                                    &framebuffer,
                                ) {
                                    Ok(()) => {
                                        uart_puts("[GRAPHICS] Display initialized successfully\n");
                                        uart_puts("[BOOT] Progress interface active\n");

                                        uart_puts("[BOOT] Progress: ");
                                        uart_put_hex(boot_progress.percent() as u64);
                                        uart_puts("%\n");

                                        // Complete the currently implemented boot sequence.
                                        boot_progress.complete(
                                            boot::progress::BootStage::BootSequenceComplete,
                                        );

                                        // Render the final 100% progress state.
                                        boot_screen.render_progress(boot_progress.percent());

                                        match drivers::virtio::gpu::refresh_display(
                                            &mut queue,
                                            &framebuffer,
                                        ) {
                                            Ok(()) => {
                                                uart_puts("[BOOT] Progress reached 100%\n");
                                                uart_puts(
                                                    "[BOOT] Holding completed progress screen for 1 second...\n",
                                                );

                                                // Allow the user to see the completed progress bar.
                                                arch::aarch64::timer::delay_ms(1000);

                                                // Replace the progress screen with Amborvyn branding.
                                                uart_puts("[SPLASH] Rendering Amborvyn logo...\n");

                                                if splash::render(&framebuffer) {
                                                    match drivers::virtio::gpu::refresh_display(
                                                        &mut queue,
                                                        &framebuffer,
                                                    ) {
                                                        Ok(()) => uart_puts(
                                                            "[SPLASH] Amborvyn logo displayed successfully\n",
                                                        ),
                                                        Err(_) => uart_puts(
                                                            "[SPLASH] Logo presentation failed\n",
                                                        ),
                                                    }
                                                } else {
                                                    uart_puts("[SPLASH] Logo rendering failed\n");
                                                }
                                            }
                                            Err(_) => uart_puts(
                                                "[BOOT] Final progress presentation failed\n",
                                            ),
                                        }
                                    }
                                    Err(error) => {
                                        uart_puts("[GRAPHICS] Display initialization failed: ");

                                        match error {
                                            drivers::virtio::gpu::GpuError::Queue(_) => {
                                                uart_puts("VirtIO queue error\n")
                                            }
                                            drivers::virtio::gpu::GpuError::ShortResponse => {
                                                uart_puts("short GPU response\n")
                                            }
                                            drivers::virtio::gpu::GpuError::UnexpectedResponse(
                                                code,
                                            ) => {
                                                uart_puts("unexpected GPU response: ");
                                                uart_put_hex(code as u64);
                                                uart_puts("\n");
                                            }
                                        }
                                    }
                                }
                            }

                            Err(error) => {
                                uart_puts("[GPU] Display discovery failed: ");

                                match error {
                                    drivers::virtio::gpu::GpuError::ShortResponse => {
                                        uart_puts("short response\n")
                                    }
                                    drivers::virtio::gpu::GpuError::UnexpectedResponse(code) => {
                                        uart_puts("unexpected response ");
                                        uart_put_hex(code as u64);
                                        uart_puts("\n");
                                    }
                                    drivers::virtio::gpu::GpuError::Queue(queue_error) => {
                                        uart_puts("queue error: ");

                                        match queue_error {
                                            drivers::virtio::queue::QueueError::InvalidDescriptorCount => uart_puts("invalid descriptor count\n"),
                                            drivers::virtio::queue::QueueError::QueueUnavailable => uart_puts("unavailable\n"),
                                            drivers::virtio::queue::QueueError::QueueAlreadyInUse => uart_puts("already in use\n"),
                                            drivers::virtio::queue::QueueError::InvalidQueueSize => uart_puts("invalid size\n"),
                                            drivers::virtio::queue::QueueError::QueueMemoryOutOfRange => uart_puts("memory out of range\n"),
                                            drivers::virtio::queue::QueueError::DeviceTimeout => uart_puts("device timeout\n"),
                                            drivers::virtio::queue::QueueError::InvalidUsedDescriptor => uart_puts("invalid used descriptor\n"),
                                        }
                                    }
                                }
                            }
                        }
                    }

                    /*
                     * If control queue initialization fails, print the error
                     * and the reason for the failure.
                     */
                    Err(error) => {
                        uart_puts("[GPU] Control queue initialization failed: ");

                        match error {
                            drivers::virtio::queue::QueueError::InvalidDescriptorCount => {
                                uart_puts("invalid descriptor count\n")
                            }
                            drivers::virtio::queue::QueueError::QueueUnavailable => {
                                uart_puts("queue unavailable\n")
                            }
                            drivers::virtio::queue::QueueError::QueueAlreadyInUse => {
                                uart_puts("queue already in use\n")
                            }
                            drivers::virtio::queue::QueueError::InvalidQueueSize => {
                                uart_puts("invalid queue size\n")
                            }
                            drivers::virtio::queue::QueueError::QueueMemoryOutOfRange => {
                                uart_puts("memory out of range\n")
                            }
                            drivers::virtio::queue::QueueError::DeviceTimeout => {
                                uart_puts("device timeout\n")
                            }
                            drivers::virtio::queue::QueueError::InvalidUsedDescriptor => {
                                uart_puts("invalid used descriptor\n")
                            }
                        }
                    }
                }
            }

            /*
             * If GPU transport initialization fails, print the error
             * and the reason for the failure.
             */
            Err(error) => {
                uart_puts("[GPU] Transport initialization failed: ");

                match error {
                    drivers::virtio::mmio::VirtioError::UnsupportedVersion => {
                        uart_puts("unsupported version\n")
                    }
                    drivers::virtio::mmio::VirtioError::ResetTimeout => {
                        uart_puts("reset timeout\n")
                    }
                    drivers::virtio::mmio::VirtioError::InvalidDevice => {
                        uart_puts("invalid device\n")
                    }
                    drivers::virtio::mmio::VirtioError::UnsupportedFeatures => {
                        uart_puts("unsupported features\n")
                    }
                    drivers::virtio::mmio::VirtioError::FeatureNegotiationFailed => {
                        uart_puts("feature negotiation rejected\n")
                    }
                    drivers::virtio::mmio::VirtioError::DriverNotReady => {
                        uart_puts("driver not ready\n")
                    }
                }
            }
        }
    } else {
        // No GPU device found.
        uart_puts("[GPU] Graphics device unavailable\n");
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
