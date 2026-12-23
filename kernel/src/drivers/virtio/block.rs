/*
 * Filename: block.rs
 * Purpose: Implements synchronous sector reads from a legacy VirtIO block device.
 */

use super::mmio::{REG_CONFIG, VirtioMmioDevice};
use super::queue::{QueueDescriptor, VirtQueue};
use core::mem::size_of;

const VIRTIO_BLK_T_IN: u32 = 0;
const VIRTIO_BLK_SECTOR_SIZE: usize = 512;
const VIRTIO_BLK_S_OK: u8 = 0;
const VIRTIO_BLK_S_IOERR: u8 = 1;
const VIRTIO_BLK_S_UNSUPP: u8 = 2;

#[repr(C)]
struct BlockRequest {
    request_type: u32,
    reserved: u32,
    sector: u64,
}

static mut REQUEST: BlockRequest = BlockRequest {
    request_type: VIRTIO_BLK_T_IN,
    reserved: 0,
    sector: 0,
};
static mut DATA: [u8; VIRTIO_BLK_SECTOR_SIZE] = [0; VIRTIO_BLK_SECTOR_SIZE];
static mut STATUS: u8 = 0xFF;

#[derive(Clone, Copy)]
pub enum BlockError {
    InvalidCapacity,
    QueueFailure,
    DeviceIoError,
    UnsupportedRequest,
    InvalidResponse,
}

pub struct BlockDevice {
    pub capacity_sectors: u64,
    pub sector_size: usize,
    queue: VirtQueue,
}

impl BlockDevice {
    pub fn initialize(device: &VirtioMmioDevice, queue: VirtQueue) -> Result<Self, BlockError> {
        let capacity_low = device.read(REG_CONFIG);
        let capacity_high = device.read(REG_CONFIG + 4);
        let capacity_sectors = ((capacity_high as u64) << 32) | capacity_low as u64;

        if capacity_sectors == 0 {
            return Err(BlockError::InvalidCapacity);
        }

        crate::uart_puts("[VIRTIO-BLK] Capacity: ");
        crate::uart_put_hex(capacity_sectors);
        crate::uart_puts(" sectors\n");

        Ok(Self {
            capacity_sectors,
            sector_size: VIRTIO_BLK_SECTOR_SIZE,
            queue,
        })
    }

    pub fn read_sector(
        &mut self,
        sector: u64,
        output: &mut [u8; VIRTIO_BLK_SECTOR_SIZE],
    ) -> Result<(), BlockError> {
        if sector >= self.capacity_sectors {
            return Err(BlockError::InvalidCapacity);
        }

        unsafe {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!(REQUEST),
                BlockRequest {
                    request_type: VIRTIO_BLK_T_IN,
                    reserved: 0,
                    sector,
                },
            );
            core::ptr::write_volatile(core::ptr::addr_of_mut!(STATUS), 0xFF);
        }

        let request_address = core::ptr::addr_of!(REQUEST) as usize;
        let data_address = core::ptr::addr_of_mut!(DATA) as usize;
        let status_address = core::ptr::addr_of_mut!(STATUS) as usize;

        let descriptors = [
            QueueDescriptor {
                address: request_address,
                length: size_of::<BlockRequest>() as u32,
                device_writable: false,
            },
            QueueDescriptor {
                address: data_address,
                length: VIRTIO_BLK_SECTOR_SIZE as u32,
                device_writable: true,
            },
            QueueDescriptor {
                address: status_address,
                length: 1,
                device_writable: true,
            },
        ];

        self.queue
            .submit_chain(&descriptors)
            .map_err(|_| BlockError::QueueFailure)?;

        let status = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(STATUS)) };

        match status {
            VIRTIO_BLK_S_OK => {}
            VIRTIO_BLK_S_IOERR => return Err(BlockError::DeviceIoError),
            VIRTIO_BLK_S_UNSUPP => return Err(BlockError::UnsupportedRequest),
            _ => return Err(BlockError::InvalidResponse),
        }

        unsafe {
            core::ptr::copy_nonoverlapping(
                core::ptr::addr_of!(DATA).cast::<u8>(),
                output.as_mut_ptr(),
                VIRTIO_BLK_SECTOR_SIZE,
            );
        }

        Ok(())
    }
}
