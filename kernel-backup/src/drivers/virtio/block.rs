/*
 * Filename: block.rs
 * Purpose: Implements synchronous sector reads and writes through a VirtIO block device.
 */

use super::mmio::{REG_CONFIG, VirtioMmioDevice};
use super::queue::{QueueDescriptor, VirtQueue};
use core::mem::size_of;

const VIRTIO_BLK_T_IN: u32 = 0;
const VIRTIO_BLK_T_OUT: u32 = 1;
const VIRTIO_BLK_SECTOR_SIZE: usize = 512;
const VIRTIO_BLK_S_OK: u8 = 0;
const VIRTIO_BLK_S_IOERR: u8 = 1;
const VIRTIO_BLK_S_UNSUPP: u8 = 2;
const VIRTIO_BLK_T_FLUSH: u32 = 4;
pub const VIRTIO_BLK_F_FLUSH: u32 = 1 << 9;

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
    negotiated_features: u32,
    queue: VirtQueue,
}

impl BlockDevice {
    pub fn initialize(device: &VirtioMmioDevice, queue: VirtQueue, negotiated_features: u32) -> Result<Self, BlockError> {
        let capacity_low = device.read(REG_CONFIG);
        let capacity_high = device.read(REG_CONFIG + 4);
        let capacity_sectors = ((capacity_high as u64) << 32) | capacity_low as u64;

        if capacity_sectors == 0 { return Err(BlockError::InvalidCapacity); }

        crate::uart_puts("[VIRTIO-BLK] Capacity: ");
        crate::uart_put_hex(capacity_sectors);
        crate::uart_puts(" sectors\n");

        Ok(Self { capacity_sectors, sector_size: VIRTIO_BLK_SECTOR_SIZE, negotiated_features, queue })
    }

    fn submit_request(&mut self, request_type: u32, sector: u64, device_reads_data: bool) -> Result<(), BlockError> {
        if sector >= self.capacity_sectors {
            return Err(BlockError::InvalidCapacity);
        }

        unsafe {
            core::ptr::write_volatile(core::ptr::addr_of_mut!(REQUEST), BlockRequest { request_type, reserved: 0, sector });
            core::ptr::write_volatile(core::ptr::addr_of_mut!(STATUS), 0xFF);
        }

        let request_address = core::ptr::addr_of!(REQUEST) as usize;
        let data_address = core::ptr::addr_of_mut!(DATA) as usize;
        let status_address = core::ptr::addr_of_mut!(STATUS) as usize;

        let descriptors = [
            QueueDescriptor { address: request_address, length: size_of::<BlockRequest>() as u32, device_writable: false },
            QueueDescriptor { address: data_address, length: VIRTIO_BLK_SECTOR_SIZE as u32, device_writable: !device_reads_data },
            QueueDescriptor { address: status_address, length: 1, device_writable: true },
        ];

        self.queue.submit_chain(&descriptors).map_err(|_| BlockError::QueueFailure)?;

        let status = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(STATUS)) };

        match status {
            VIRTIO_BLK_S_OK => Ok(()),
            VIRTIO_BLK_S_IOERR => Err(BlockError::DeviceIoError),
            VIRTIO_BLK_S_UNSUPP => Err(BlockError::UnsupportedRequest),
            _ => Err(BlockError::InvalidResponse),
        }
    }

    pub fn read_sector(&mut self, sector: u64, output: &mut [u8; VIRTIO_BLK_SECTOR_SIZE]) -> Result<(), BlockError> {
        self.submit_request(VIRTIO_BLK_T_IN, sector, false)?;

        unsafe {
            core::ptr::copy_nonoverlapping(core::ptr::addr_of!(DATA).cast::<u8>(), output.as_mut_ptr(), VIRTIO_BLK_SECTOR_SIZE);
        }

        Ok(())
    }

    pub fn write_sector(&mut self, sector: u64, input: &[u8; VIRTIO_BLK_SECTOR_SIZE]) -> Result<(), BlockError> {
        unsafe {
            core::ptr::copy_nonoverlapping(input.as_ptr(), core::ptr::addr_of_mut!(DATA).cast::<u8>(), VIRTIO_BLK_SECTOR_SIZE);
        }

        self.submit_request(VIRTIO_BLK_T_OUT, sector, true)
    }

    pub fn self_test(&mut self) -> Result<(), BlockError> {
        const TEST_SECTOR: u64 = 1000;

        crate::uart_puts("[VIRTIO-BLK] Starting isolated write test\n");

        let mut original = [0u8; VIRTIO_BLK_SECTOR_SIZE];
        let mut pattern = [0u8; VIRTIO_BLK_SECTOR_SIZE];
        let mut readback = [0u8; VIRTIO_BLK_SECTOR_SIZE];

        self.read_sector(TEST_SECTOR, &mut original)?;

        for (index, byte) in pattern.iter_mut().enumerate() {
            *byte = (index as u8).wrapping_mul(37).wrapping_add(0x5A);
        }

        crate::uart_puts("[VIRTIO-BLK] Writing test pattern to LBA 1000\n");

        let write_result = self.write_sector(TEST_SECTOR, &pattern);

        if let Err(error) = write_result {
            let _ = self.write_sector(TEST_SECTOR, &original);
            return Err(error);
        }

        let verification = match self.read_sector(TEST_SECTOR, &mut readback) {
            Ok(()) if readback == pattern => {
                crate::uart_puts("[VIRTIO-BLK] Write verification successful\n");
                Ok(())
            }
            Ok(()) => {
                crate::uart_puts("[VIRTIO-BLK] Write verification FAILED\n");
                Err(BlockError::InvalidResponse)
            }
            Err(error) => {
                crate::uart_puts("[VIRTIO-BLK] Readback FAILED\n");
                Err(error)
            }
        };

        crate::uart_puts("[VIRTIO-BLK] Restoring original sector\n");
        self.write_sector(TEST_SECTOR, &original)?;

        crate::uart_puts("[VIRTIO-BLK] Original sector restored\n");

        verification
    }

    pub fn flush(&mut self) -> Result<(), BlockError> {
        if self.negotiated_features & VIRTIO_BLK_F_FLUSH == 0 {
            return Err(BlockError::UnsupportedRequest);
        }

        unsafe {
            core::ptr::write_volatile(core::ptr::addr_of_mut!(REQUEST), BlockRequest { request_type: VIRTIO_BLK_T_FLUSH, reserved: 0, sector: 0 });
            core::ptr::write_volatile(core::ptr::addr_of_mut!(STATUS), 0xFF);
        }

        let request_address = core::ptr::addr_of!(REQUEST) as usize;
        let status_address = core::ptr::addr_of_mut!(STATUS) as usize;

        let descriptors = [
            QueueDescriptor { address: request_address, length: size_of::<BlockRequest>() as u32, device_writable: false },
            QueueDescriptor { address: status_address, length: 1, device_writable: true },
        ];

        self.queue.submit_chain(&descriptors).map_err(|_| BlockError::QueueFailure)?;

        let status = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(STATUS)) };

        match status {
            VIRTIO_BLK_S_OK => Ok(()),
            VIRTIO_BLK_S_IOERR => Err(BlockError::DeviceIoError),
            VIRTIO_BLK_S_UNSUPP => Err(BlockError::UnsupportedRequest),
            _ => Err(BlockError::InvalidResponse),
        }
    }
}