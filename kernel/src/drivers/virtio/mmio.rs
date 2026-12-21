/*
 * Filename: mmio.rs
 * Purpose: Implements VirtIO-MMIO v1 device discovery, transport validation,
 *          reset and feature negotiation.
 */

const VIRTIO_MMIO_BASE: usize = 0x0A00_0000;
const VIRTIO_MMIO_STRIDE: usize = 0x200;
const VIRTIO_MMIO_SLOTS: usize = 32;

pub const REG_MAGIC: usize = 0x000;
pub const REG_VERSION: usize = 0x004;
pub const REG_DEVICE_ID: usize = 0x008;
pub const REG_VENDOR_ID: usize = 0x00C;
pub const REG_DEVICE_FEATURES: usize = 0x010;
pub const REG_DRIVER_FEATURES: usize = 0x020;
pub const REG_GUEST_PAGE_SIZE: usize = 0x028;
pub const REG_QUEUE_SEL: usize = 0x030;
pub const REG_QUEUE_NUM_MAX: usize = 0x034;
pub const REG_QUEUE_NUM: usize = 0x038;
pub const REG_QUEUE_ALIGN: usize = 0x03C;
pub const REG_QUEUE_PFN: usize = 0x040;
pub const REG_QUEUE_NOTIFY: usize = 0x050;
pub const REG_INTERRUPT_STATUS: usize = 0x060;
pub const REG_INTERRUPT_ACK: usize = 0x064;
pub const REG_STATUS: usize = 0x070;
pub const REG_CONFIG: usize = 0x100;

pub const VIRTIO_MAGIC: u32 = 0x74726976;
pub const VIRTIO_VERSION_LEGACY: u32 = 1;
pub const VIRTIO_DEVICE_GPU: u32 = 16;

pub const STATUS_ACKNOWLEDGE: u32 = 1;
pub const STATUS_DRIVER: u32 = 2;
pub const STATUS_DRIVER_OK: u32 = 4;
pub const STATUS_FEATURES_OK: u32 = 8;
pub const STATUS_FAILED: u32 = 128;

#[derive(Clone, Copy)]
pub struct VirtioMmioDevice {
    pub slot: usize,
    pub base: usize,
    pub version: u32,
    pub device_id: u32,
    pub vendor_id: u32,
}

#[derive(Clone, Copy)]
pub enum VirtioError {
    UnsupportedVersion,
    ResetTimeout,
    InvalidDevice,
    UnsupportedFeatures,
    FeatureNegotiationFailed,
    DriverNotReady,
}

impl VirtioMmioDevice {
    pub fn read(&self, offset: usize) -> u32 {
        unsafe { core::ptr::read_volatile((self.base + offset) as *const u32) }
    }

    pub fn write(&self, offset: usize, value: u32) {
        unsafe { core::ptr::write_volatile((self.base + offset) as *mut u32, value) }
        unsafe { core::arch::asm!("dsb sy", options(nostack, preserves_flags)) }
    }

    fn update_status(&self, flags: u32) {
        self.write(REG_STATUS, self.read(REG_STATUS) | flags);
    }

    pub fn initialize(&self, driver_features: u32) -> Result<(), VirtioError> {
        if self.version != VIRTIO_VERSION_LEGACY {
            return Err(VirtioError::UnsupportedVersion);
        }

        if self.read(REG_MAGIC) != VIRTIO_MAGIC || self.read(REG_DEVICE_ID) != self.device_id {
            return Err(VirtioError::InvalidDevice);
        }

        crate::uart_puts("[VIRTIO] Resetting device...\n");
        self.write(REG_STATUS, 0);

        let mut reset_complete = false;

        for _ in 0..100_000 {
            if self.read(REG_STATUS) == 0 {
                reset_complete = true;
                break;
            }
        }

        if !reset_complete {
            return Err(VirtioError::ResetTimeout);
        }

        self.update_status(STATUS_ACKNOWLEDGE);
        self.update_status(STATUS_DRIVER);

        crate::uart_puts("[VIRTIO] Reading device features...\n");
        let device_features = self.read(REG_DEVICE_FEATURES);

        crate::uart_puts("[VIRTIO] Device features: ");
        crate::uart_put_hex(device_features as u64);
        crate::uart_puts("\n[VIRTIO] Driver features: ");
        crate::uart_put_hex(driver_features as u64);
        crate::uart_puts("\n");

        if driver_features & !device_features != 0 {
            self.update_status(STATUS_FAILED);
            return Err(VirtioError::UnsupportedFeatures);
        }

        self.write(REG_DRIVER_FEATURES, driver_features);
        self.update_status(STATUS_FEATURES_OK);

        if self.read(REG_STATUS) & STATUS_FEATURES_OK == 0 {
            self.update_status(STATUS_FAILED);
            return Err(VirtioError::FeatureNegotiationFailed);
        }

        crate::uart_puts("[VIRTIO] Feature negotiation accepted\n");
        Ok(())
    }

    pub fn mark_driver_ready(&self) -> Result<(), VirtioError> {
        let status = self.read(REG_STATUS);

        if status & STATUS_FEATURES_OK == 0 || status & STATUS_FAILED != 0 {
            return Err(VirtioError::DriverNotReady);
        }

        self.write(REG_STATUS, status | STATUS_DRIVER_OK);

        let final_status = self.read(REG_STATUS);

        if final_status & STATUS_DRIVER_OK == 0 {
            return Err(VirtioError::DriverNotReady);
        }

        Ok(())
    }
}

fn read_device(slot: usize) -> Option<VirtioMmioDevice> {
    let base = VIRTIO_MMIO_BASE + slot * VIRTIO_MMIO_STRIDE;
    let read = |offset: usize| unsafe { core::ptr::read_volatile((base + offset) as *const u32) };

    if read(REG_MAGIC) != VIRTIO_MAGIC {
        return None;
    }

    let device_id = read(REG_DEVICE_ID);

    if device_id == 0 {
        return None;
    }

    Some(VirtioMmioDevice {
        slot,
        base,
        version: read(REG_VERSION),
        device_id,
        vendor_id: read(REG_VENDOR_ID),
    })
}

pub fn probe() -> Option<VirtioMmioDevice> {
    crate::uart_puts("\n[VIRTIO] Scanning MMIO transports...\n");

    let mut gpu = None;

    for slot in 0..VIRTIO_MMIO_SLOTS {
        let Some(device) = read_device(slot) else {
            continue;
        };

        crate::uart_puts("[VIRTIO] Device detected: slot ");
        crate::uart_put_hex(device.slot as u64);
        crate::uart_puts(" ID=");
        crate::uart_put_hex(device.device_id as u64);
        crate::uart_puts(" VERSION=");
        crate::uart_put_hex(device.version as u64);
        crate::uart_puts("\n");

        if device.version != VIRTIO_VERSION_LEGACY {
            crate::uart_puts("[VIRTIO] Unsupported transport version\n");
            continue;
        }

        if device.device_id == VIRTIO_DEVICE_GPU {
            crate::uart_puts("[VIRTIO] GPU detected\n");
            gpu = Some(device);
        }
    }

    if gpu.is_none() {
        crate::uart_puts("[VIRTIO] No supported GPU found\n");
    }

    gpu
}