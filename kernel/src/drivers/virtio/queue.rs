/*
 * Filename: queue.rs
 * Purpose: Implements legacy VirtIO split queues with independent per-device
 *          storage, descriptor chains and synchronous completion polling.
 */

use super::mmio::{
    REG_GUEST_PAGE_SIZE, REG_QUEUE_ALIGN, REG_QUEUE_NOTIFY, REG_QUEUE_NUM, REG_QUEUE_NUM_MAX,
    REG_QUEUE_PFN, REG_QUEUE_SEL, VIRTIO_DEVICE_BLOCK, VIRTIO_DEVICE_GPU, VirtioMmioDevice,
};

const GUEST_PAGE_SIZE: usize = 4096;
const QUEUE_ALIGNMENT: usize = 4096;
const QUEUE_CAPACITY: usize = 64;
const QUEUE_MEMORY_SIZE: usize = 8192;
const CONTROL_QUEUE_INDEX: u32 = 0;
const DESC_NEXT: u16 = 1;
const DESC_WRITE: u16 = 2;

#[repr(C, align(4096))]
struct QueueMemory {
    bytes: [u8; QUEUE_MEMORY_SIZE],
}

static mut GPU_QUEUE_MEMORY: QueueMemory = QueueMemory {
    bytes: [0; QUEUE_MEMORY_SIZE],
};
static mut BLOCK_QUEUE_MEMORY: QueueMemory = QueueMemory {
    bytes: [0; QUEUE_MEMORY_SIZE],
};

#[repr(C)]
#[derive(Clone, Copy)]
struct Descriptor {
    address: u64,
    length: u32,
    flags: u16,
    next: u16,
}

#[derive(Clone, Copy)]
pub struct QueueDescriptor {
    pub address: usize,
    pub length: u32,
    pub device_writable: bool,
}

#[derive(Clone, Copy)]
pub enum QueueError {
    QueueUnavailable,
    QueueAlreadyInUse,
    InvalidQueueSize,
    QueueMemoryOutOfRange,
    DeviceTimeout,
    InvalidUsedDescriptor,
    InvalidDescriptorCount,
}

pub struct VirtQueue {
    pub index: u32,
    pub size: u16,
    base: usize,
    available_offset: usize,
    used_offset: usize,
    last_used_index: u16,
    device: VirtioMmioDevice,
}

fn align_up(value: usize, alignment: usize) -> usize {
    (value + alignment - 1) & !(alignment - 1)
}

fn floor_power_of_two(value: u32) -> u32 {
    if value == 0 {
        return 0;
    }
    1 << (31 - value.leading_zeros())
}

fn write_barrier() {
    unsafe {
        core::arch::asm!("dsb sy", options(nostack, preserves_flags));
    }
}

fn read_barrier() {
    unsafe {
        core::arch::asm!("dsb sy", options(nostack, preserves_flags));
    }
}

impl VirtQueue {
    pub fn submit(
        &mut self,
        request_address: usize,
        request_length: u32,
        response_address: usize,
        response_length: u32,
    ) -> Result<u32, QueueError> {
        let descriptors = [
            QueueDescriptor {
                address: request_address,
                length: request_length,
                device_writable: false,
            },
            QueueDescriptor {
                address: response_address,
                length: response_length,
                device_writable: true,
            },
        ];
        self.submit_chain(&descriptors)
    }

    pub fn submit_chain(&mut self, descriptors: &[QueueDescriptor]) -> Result<u32, QueueError> {
        if descriptors.len() < 2 || descriptors.len() > 3 {
            return Err(QueueError::InvalidDescriptorCount);
        }

        let descriptor_table = self.base as *mut Descriptor;
        let available_index = unsafe {
            core::ptr::read_volatile((self.base + self.available_offset + 2) as *const u16)
        };
        let available_slot = available_index % self.size;

        unsafe {
            for (index, descriptor) in descriptors.iter().enumerate() {
                let mut flags = if descriptor.device_writable {
                    DESC_WRITE
                } else {
                    0
                };
                if index + 1 < descriptors.len() {
                    flags |= DESC_NEXT;
                }

                core::ptr::write_volatile(
                    descriptor_table.add(index),
                    Descriptor {
                        address: descriptor.address as u64,
                        length: descriptor.length,
                        flags,
                        next: if index + 1 < descriptors.len() {
                            (index + 1) as u16
                        } else {
                            0
                        },
                    },
                );
            }

            let available_entry =
                (self.base + self.available_offset + 4 + available_slot as usize * 2) as *mut u16;
            core::ptr::write_volatile(available_entry, 0);
            write_barrier();
            core::ptr::write_volatile(
                (self.base + self.available_offset + 2) as *mut u16,
                available_index.wrapping_add(1),
            );
        }

        write_barrier();
        self.device.write(REG_QUEUE_NOTIFY, self.index);

        for _ in 0..10_000_000 {
            let used_index = unsafe {
                core::ptr::read_volatile((self.base + self.used_offset + 2) as *const u16)
            };

            if used_index != self.last_used_index {
                read_barrier();

                let used_slot = self.last_used_index % self.size;
                let used_element = self.base + self.used_offset + 4 + used_slot as usize * 8;
                let descriptor_id = unsafe { core::ptr::read_volatile(used_element as *const u32) };
                let response_length =
                    unsafe { core::ptr::read_volatile((used_element + 4) as *const u32) };

                if descriptor_id != 0 {
                    return Err(QueueError::InvalidUsedDescriptor);
                }

                self.last_used_index = self.last_used_index.wrapping_add(1);
                return Ok(response_length);
            }

            core::hint::spin_loop();
        }

        Err(QueueError::DeviceTimeout)
    }
}

pub fn initialize(device: &VirtioMmioDevice) -> Result<VirtQueue, QueueError> {
    let base = match device.device_id {
        VIRTIO_DEVICE_GPU => core::ptr::addr_of_mut!(GPU_QUEUE_MEMORY).cast::<u8>() as usize,
        VIRTIO_DEVICE_BLOCK => core::ptr::addr_of_mut!(BLOCK_QUEUE_MEMORY).cast::<u8>() as usize,
        _ => return Err(QueueError::QueueUnavailable),
    };

    crate::uart_puts("[VIRTIO] Configuring device queue at ");
    crate::uart_put_hex(base as u64);
    crate::uart_puts("\n");

    device.write(REG_GUEST_PAGE_SIZE, GUEST_PAGE_SIZE as u32);
    device.write(REG_QUEUE_SEL, CONTROL_QUEUE_INDEX);

    if device.read(REG_QUEUE_PFN) != 0 {
        return Err(QueueError::QueueAlreadyInUse);
    }

    let queue_max = device.read(REG_QUEUE_NUM_MAX);
    if queue_max == 0 {
        return Err(QueueError::QueueUnavailable);
    }

    let queue_size = floor_power_of_two(core::cmp::min(queue_max, QUEUE_CAPACITY as u32));
    if queue_size < 2 {
        return Err(QueueError::InvalidQueueSize);
    }

    let descriptor_size = queue_size as usize * 16;
    let available_offset = align_up(descriptor_size, 2);
    let available_size = 4 + queue_size as usize * 2;
    let used_offset = align_up(available_offset + available_size, QUEUE_ALIGNMENT);
    let used_size = 4 + queue_size as usize * 8;

    if used_offset + used_size > QUEUE_MEMORY_SIZE || base % QUEUE_ALIGNMENT != 0 {
        return Err(QueueError::InvalidQueueSize);
    }

    let queue_pfn = base / GUEST_PAGE_SIZE;
    if queue_pfn == 0 || queue_pfn > u32::MAX as usize {
        return Err(QueueError::QueueMemoryOutOfRange);
    }

    unsafe {
        core::ptr::write_bytes(base as *mut u8, 0, QUEUE_MEMORY_SIZE);
    }

    crate::uart_puts("[VIRTIO] Queue maximum: ");
    crate::uart_put_hex(queue_max as u64);
    crate::uart_puts("\n[VIRTIO] Selected queue size: ");
    crate::uart_put_hex(queue_size as u64);
    crate::uart_puts("\n[VIRTIO] Queue memory: ");
    crate::uart_put_hex(base as u64);
    crate::uart_puts("\n[VIRTIO] Used ring offset: ");
    crate::uart_put_hex(used_offset as u64);
    crate::uart_puts("\n");

    device.write(REG_QUEUE_NUM, queue_size);
    device.write(REG_QUEUE_ALIGN, QUEUE_ALIGNMENT as u32);
    device.write(REG_QUEUE_PFN, queue_pfn as u32);

    if device.read(REG_QUEUE_PFN) != queue_pfn as u32 {
        return Err(QueueError::QueueUnavailable);
    }

    device
        .mark_driver_ready()
        .map_err(|_| QueueError::QueueUnavailable)?;
    crate::uart_puts("[VIRTIO] DRIVER_OK confirmed\n");

    Ok(VirtQueue {
        index: CONTROL_QUEUE_INDEX,
        size: queue_size as u16,
        base,
        available_offset,
        used_offset,
        last_used_index: 0,
        device: *device,
    })
}
