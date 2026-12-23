/*
 * Filename: gpu.rs
 * Purpose: Implements VirtIO GPU control commands, display discovery,
 *          resource creation, framebuffer attachment and scanout management.
 */

use super::queue::{QueueError, VirtQueue};
use crate::graphics::framebuffer::Framebuffer;
use core::mem::size_of;

const GPU_CMD_GET_DISPLAY_INFO: u32 = 0x0100;
const GPU_CMD_RESOURCE_CREATE_2D: u32 = 0x0101;
const GPU_CMD_SET_SCANOUT: u32 = 0x0103;
const GPU_CMD_RESOURCE_FLUSH: u32 = 0x0104;
const GPU_CMD_TRANSFER_TO_HOST_2D: u32 = 0x0105;
const GPU_CMD_RESOURCE_ATTACH_BACKING: u32 = 0x0106;

const GPU_RESP_OK_NODATA: u32 = 0x1100;
const GPU_RESP_OK_DISPLAY_INFO: u32 = 0x1101;

const GPU_MAX_SCANOUTS: usize = 16;
const GPU_RESOURCE_ID: u32 = 1;
const GPU_SCANOUT_ID: u32 = 0;

#[repr(C)]
#[derive(Clone, Copy)]
struct GpuControlHeader {
    command_type: u32,
    flags: u32,
    fence_id: u64,
    context_id: u32,
    ring_index: u8,
    padding: [u8; 3],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GpuRectangle {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GpuDisplayOne {
    rectangle: GpuRectangle,
    enabled: u32,
    flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GpuDisplayInfoResponse {
    header: GpuControlHeader,
    scanouts: [GpuDisplayOne; GPU_MAX_SCANOUTS],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GpuResourceCreate2D {
    header: GpuControlHeader,
    resource_id: u32,
    format: u32,
    width: u32,
    height: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GpuMemoryEntry {
    address: u64,
    length: u32,
    padding: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GpuResourceAttachBacking {
    header: GpuControlHeader,
    resource_id: u32,
    entries: u32,
    memory: GpuMemoryEntry,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GpuSetScanout {
    header: GpuControlHeader,
    rectangle: GpuRectangle,
    scanout_id: u32,
    resource_id: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GpuTransferToHost2D {
    header: GpuControlHeader,
    rectangle: GpuRectangle,
    offset: u64,
    resource_id: u32,
    padding: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GpuResourceFlush {
    header: GpuControlHeader,
    rectangle: GpuRectangle,
    resource_id: u32,
    padding: u32,
}

#[repr(C, align(16))]
struct GpuRequest {
    header: GpuControlHeader,
}

#[repr(C, align(16))]
struct GpuResponse {
    response: GpuDisplayInfoResponse,
}

#[repr(C, align(16))]
struct GpuCommandResponse {
    header: GpuControlHeader,
}

static mut GPU_REQUEST: GpuRequest = GpuRequest {
    header: GpuControlHeader {
        command_type: GPU_CMD_GET_DISPLAY_INFO,
        flags: 0,
        fence_id: 0,
        context_id: 0,
        ring_index: 0,
        padding: [0; 3],
    },
};

static mut GPU_RESPONSE: GpuResponse = GpuResponse {
    response: GpuDisplayInfoResponse {
        header: GpuControlHeader {
            command_type: 0,
            flags: 0,
            fence_id: 0,
            context_id: 0,
            ring_index: 0,
            padding: [0; 3],
        },
        scanouts: [GpuDisplayOne {
            rectangle: GpuRectangle {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            },
            enabled: 0,
            flags: 0,
        }; GPU_MAX_SCANOUTS],
    },
};

static mut GPU_CREATE_REQUEST: GpuResourceCreate2D = GpuResourceCreate2D {
    header: GpuControlHeader {
        command_type: GPU_CMD_RESOURCE_CREATE_2D,
        flags: 0,
        fence_id: 0,
        context_id: 0,
        ring_index: 0,
        padding: [0; 3],
    },
    resource_id: GPU_RESOURCE_ID,
    format: 2,
    width: 0,
    height: 0,
};

static mut GPU_ATTACH_REQUEST: GpuResourceAttachBacking = GpuResourceAttachBacking {
    header: GpuControlHeader {
        command_type: GPU_CMD_RESOURCE_ATTACH_BACKING,
        flags: 0,
        fence_id: 0,
        context_id: 0,
        ring_index: 0,
        padding: [0; 3],
    },
    resource_id: GPU_RESOURCE_ID,
    entries: 1,
    memory: GpuMemoryEntry {
        address: 0,
        length: 0,
        padding: 0,
    },
};

static mut GPU_SCANOUT_REQUEST: GpuSetScanout = GpuSetScanout {
    header: GpuControlHeader {
        command_type: GPU_CMD_SET_SCANOUT,
        flags: 0,
        fence_id: 0,
        context_id: 0,
        ring_index: 0,
        padding: [0; 3],
    },
    rectangle: GpuRectangle {
        x: 0,
        y: 0,
        width: 0,
        height: 0,
    },
    scanout_id: GPU_SCANOUT_ID,
    resource_id: GPU_RESOURCE_ID,
};

static mut GPU_TRANSFER_REQUEST: GpuTransferToHost2D = GpuTransferToHost2D {
    header: GpuControlHeader {
        command_type: GPU_CMD_TRANSFER_TO_HOST_2D,
        flags: 0,
        fence_id: 0,
        context_id: 0,
        ring_index: 0,
        padding: [0; 3],
    },
    rectangle: GpuRectangle {
        x: 0,
        y: 0,
        width: 0,
        height: 0,
    },
    offset: 0,
    resource_id: GPU_RESOURCE_ID,
    padding: 0,
};

static mut GPU_FLUSH_REQUEST: GpuResourceFlush = GpuResourceFlush {
    header: GpuControlHeader {
        command_type: GPU_CMD_RESOURCE_FLUSH,
        flags: 0,
        fence_id: 0,
        context_id: 0,
        ring_index: 0,
        padding: [0; 3],
    },
    rectangle: GpuRectangle {
        x: 0,
        y: 0,
        width: 0,
        height: 0,
    },
    resource_id: GPU_RESOURCE_ID,
    padding: 0,
};

static mut GPU_COMMAND_RESPONSE: GpuCommandResponse = GpuCommandResponse {
    header: GpuControlHeader {
        command_type: 0,
        flags: 0,
        fence_id: 0,
        context_id: 0,
        ring_index: 0,
        padding: [0; 3],
    },
};

#[derive(Clone, Copy)]
pub enum GpuError {
    Queue(QueueError),
    ShortResponse,
    UnexpectedResponse(u32),
}

fn header(command_type: u32) -> GpuControlHeader {
    GpuControlHeader {
        command_type,
        flags: 0,
        fence_id: 0,
        context_id: 0,
        ring_index: 0,
        padding: [0; 3],
    }
}

fn submit_nodata(
    queue: &mut VirtQueue,
    request_address: usize,
    request_size: usize,
) -> Result<(), GpuError> {
    let response_address = unsafe { core::ptr::addr_of_mut!(GPU_COMMAND_RESPONSE) as usize };

    unsafe {
        core::ptr::write_bytes(
            response_address as *mut u8,
            0,
            size_of::<GpuCommandResponse>(),
        );
    }

    let response_length = queue
        .submit(
            request_address,
            request_size as u32,
            response_address,
            size_of::<GpuCommandResponse>() as u32,
        )
        .map_err(GpuError::Queue)?;

    if response_length < size_of::<GpuControlHeader>() as u32 {
        return Err(GpuError::ShortResponse);
    }

    let response_type = unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!(
            GPU_COMMAND_RESPONSE.header.command_type
        ))
    };

    let response_type = u32::from_le(response_type);

    if response_type != GPU_RESP_OK_NODATA {
        return Err(GpuError::UnexpectedResponse(response_type));
    }

    Ok(())
}

pub fn query_display_info(queue: &mut VirtQueue) -> Result<(), GpuError> {
    crate::uart_puts("\n[GPU] Submitting GET_DISPLAY_INFO...\n");

    let request_address = core::ptr::addr_of!(GPU_REQUEST) as usize;
    let response_address = core::ptr::addr_of_mut!(GPU_RESPONSE) as usize;

    unsafe {
        core::ptr::write_bytes(response_address as *mut u8, 0, size_of::<GpuResponse>());
    }

    let response_length = queue
        .submit(
            request_address,
            size_of::<GpuRequest>() as u32,
            response_address,
            size_of::<GpuResponse>() as u32,
        )
        .map_err(GpuError::Queue)?;

    crate::uart_puts("[GPU] Command completed; response length: ");
    crate::uart_put_hex(response_length as u64);
    crate::uart_puts("\n");

    if response_length < size_of::<GpuDisplayInfoResponse>() as u32 {
        return Err(GpuError::ShortResponse);
    }

    let response = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(GPU_RESPONSE.response)) };

    let response_type = u32::from_le(response.header.command_type);

    if response_type != GPU_RESP_OK_DISPLAY_INFO {
        return Err(GpuError::UnexpectedResponse(response_type));
    }

    crate::uart_puts("[GPU] Response: OK_DISPLAY_INFO\n");

    let mut enabled_count = 0;

    for (index, scanout) in response.scanouts.iter().enumerate() {
        if u32::from_le(scanout.enabled) == 0 {
            continue;
        }

        let width = u32::from_le(scanout.rectangle.width);
        let height = u32::from_le(scanout.rectangle.height);
        let x = u32::from_le(scanout.rectangle.x);
        let y = u32::from_le(scanout.rectangle.y);

        crate::uart_puts("[GPU] Scanout ");
        crate::uart_put_hex(index as u64);
        crate::uart_puts(" enabled\n      Position: ");
        crate::uart_put_hex(x as u64);
        crate::uart_puts(", ");
        crate::uart_put_hex(y as u64);
        crate::uart_puts("\n      Resolution: ");
        crate::uart_put_hex(width as u64);
        crate::uart_puts(" x ");
        crate::uart_put_hex(height as u64);
        crate::uart_puts("\n");

        enabled_count += 1;
    }

    if enabled_count == 0 {
        crate::uart_puts("[GPU] No enabled scanouts reported\n");
    }

    Ok(())
}

pub fn initialize_display(
    queue: &mut VirtQueue,
    framebuffer: &Framebuffer,
) -> Result<(), GpuError> {
    let width = framebuffer.width;
    let height = framebuffer.height;

    crate::uart_puts("\n[GPU] Creating 2D display resource...\n");

    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(GPU_CREATE_REQUEST),
            GpuResourceCreate2D {
                header: header(GPU_CMD_RESOURCE_CREATE_2D),
                resource_id: GPU_RESOURCE_ID,
                format: framebuffer.format,
                width,
                height,
            },
        );
    }

    submit_nodata(
        queue,
        core::ptr::addr_of!(GPU_CREATE_REQUEST) as usize,
        size_of::<GpuResourceCreate2D>(),
    )?;
    crate::uart_puts("[GPU] 2D resource created\n");

    crate::uart_puts("[GPU] Attaching framebuffer backing memory...\n");

    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(GPU_ATTACH_REQUEST),
            GpuResourceAttachBacking {
                header: header(GPU_CMD_RESOURCE_ATTACH_BACKING),
                resource_id: GPU_RESOURCE_ID,
                entries: 1,
                memory: GpuMemoryEntry {
                    address: framebuffer.address as u64,
                    length: framebuffer.size,
                    padding: 0,
                },
            },
        );
    }

    submit_nodata(
        queue,
        core::ptr::addr_of!(GPU_ATTACH_REQUEST) as usize,
        size_of::<GpuResourceAttachBacking>(),
    )?;
    crate::uart_puts("[GPU] Framebuffer backing attached\n");

    crate::uart_puts("[GPU] Binding resource to scanout 0...\n");

    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(GPU_SCANOUT_REQUEST),
            GpuSetScanout {
                header: header(GPU_CMD_SET_SCANOUT),
                rectangle: GpuRectangle {
                    x: 0,
                    y: 0,
                    width,
                    height,
                },
                scanout_id: GPU_SCANOUT_ID,
                resource_id: GPU_RESOURCE_ID,
            },
        );
    }

    submit_nodata(
        queue,
        core::ptr::addr_of!(GPU_SCANOUT_REQUEST) as usize,
        size_of::<GpuSetScanout>(),
    )?;
    crate::uart_puts("[GPU] Resource bound to scanout\n");

    crate::uart_puts("[GPU] Transferring framebuffer to host...\n");

    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(GPU_TRANSFER_REQUEST),
            GpuTransferToHost2D {
                header: header(GPU_CMD_TRANSFER_TO_HOST_2D),
                rectangle: GpuRectangle {
                    x: 0,
                    y: 0,
                    width,
                    height,
                },
                offset: 0,
                resource_id: GPU_RESOURCE_ID,
                padding: 0,
            },
        );
    }

    submit_nodata(
        queue,
        core::ptr::addr_of!(GPU_TRANSFER_REQUEST) as usize,
        size_of::<GpuTransferToHost2D>(),
    )?;
    crate::uart_puts("[GPU] Framebuffer transfer completed\n");

    crate::uart_puts("[GPU] Flushing display resource...\n");

    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(GPU_FLUSH_REQUEST),
            GpuResourceFlush {
                header: header(GPU_CMD_RESOURCE_FLUSH),
                rectangle: GpuRectangle {
                    x: 0,
                    y: 0,
                    width,
                    height,
                },
                resource_id: GPU_RESOURCE_ID,
                padding: 0,
            },
        );
    }

    submit_nodata(
        queue,
        core::ptr::addr_of!(GPU_FLUSH_REQUEST) as usize,
        size_of::<GpuResourceFlush>(),
    )?;
    crate::uart_puts("[GPU] Display flush completed\n");

    Ok(())
}

pub fn refresh_display(queue: &mut VirtQueue, framebuffer: &Framebuffer) -> Result<(), GpuError> {
    let width = framebuffer.width;
    let height = framebuffer.height;

    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(GPU_TRANSFER_REQUEST),
            GpuTransferToHost2D {
                header: header(GPU_CMD_TRANSFER_TO_HOST_2D),
                rectangle: GpuRectangle {
                    x: 0,
                    y: 0,
                    width,
                    height,
                },
                offset: 0,
                resource_id: GPU_RESOURCE_ID,
                padding: 0,
            },
        );
    }

    submit_nodata(
        queue,
        core::ptr::addr_of!(GPU_TRANSFER_REQUEST) as usize,
        size_of::<GpuTransferToHost2D>(),
    )?;

    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(GPU_FLUSH_REQUEST),
            GpuResourceFlush {
                header: header(GPU_CMD_RESOURCE_FLUSH),
                rectangle: GpuRectangle {
                    x: 0,
                    y: 0,
                    width,
                    height,
                },
                resource_id: GPU_RESOURCE_ID,
                padding: 0,
            },
        );
    }

    submit_nodata(
        queue,
        core::ptr::addr_of!(GPU_FLUSH_REQUEST) as usize,
        size_of::<GpuResourceFlush>(),
    )?;

    Ok(())
}
