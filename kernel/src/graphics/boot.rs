/*
 * Filename: boot.rs
 * Purpose: Initializes the VirtIO GPU, framebuffer, boot progress display and Amborvyn splash screen.
 */

use crate::{
    arch, 
    boot::progress::{BootProgress, BootStage}, 
    drivers, 
    graphics::{framebuffer::Framebuffer, boot_screen::BootScreen, splash}, 
    uart_put_hex, 
    uart_puts
};

pub fn initialize(boot_progress: &mut BootProgress) {
    let gpu_device = drivers::virtio::mmio::probe();
    boot_progress.complete(BootStage::DeviceDiscovery);

    if let Some(device) = gpu_device {
        uart_puts("[GPU] Initializing VirtIO transport...\n");

        match device.initialize(0) {
            Ok(()) => {
                uart_puts("[GPU] Transport initialized; FEATURES_OK confirmed\n");
                boot_progress.complete(BootStage::VirtioTransport);

                match drivers::virtio::queue::initialize(&device) {
                    Ok(mut queue) => {
                        uart_puts("[GPU] Control queue ready: ");
                        uart_put_hex(queue.size as u64);
                        uart_puts(" descriptors\n");
                        boot_progress.complete(BootStage::ControlQueue);

                        match drivers::virtio::gpu::query_display_info(&mut queue) {
                            Ok(()) => {
                                uart_puts("[GPU] Display discovery successful\n");
                                boot_progress.complete(BootStage::DisplayDiscovery);

                                /*
                                 * Initialize the logical framebuffer.
                                 * The target display resolution is 1080 x 2400.
                                 */
                                let framebuffer = Framebuffer::initialize();
                                boot_progress
                                    .complete(BootStage::FramebufferInitialization);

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
                                    .complete(BootStage::GraphicsInitialization);
                                boot_progress
                                    .complete(BootStage::BitmapFontInitialization);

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
                                            BootStage::BootSequenceComplete,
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
                                                crate::console::logger::attach_display(framebuffer, queue);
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

 }
