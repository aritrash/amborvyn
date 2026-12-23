/*
 * Filename: boot.rs
 * Purpose: Discovers and initializes VirtIO block storage, tests it, discovers the GPT data partition, and mounts FAT32.
 */

use crate::drivers::virtio::{block::BlockDevice, mmio, queue};
use crate::uart_puts;

use super::{diagnostics, filesystem::MountedFilesystem, partition, reader::SectorReader};

pub fn initialize() -> Option<MountedFilesystem> {
    let Some(block_device) = mmio::probe_device(mmio::VIRTIO_DEVICE_BLOCK) else {
        uart_puts("[VIRTIO-BLK] No block device detected\n");
        return None;
    };

    uart_puts("[VIRTIO-BLK] Initializing block transport...\n");
    if block_device.initialize(0).is_err() {
        uart_puts("[VIRTIO-BLK] Transport initialization failed\n");
        return None;
    }
    uart_puts("[VIRTIO-BLK] Transport initialized\n");

    let queue = match queue::initialize(&block_device) {
        Ok(queue) => queue,
        Err(_) => {
            uart_puts("[VIRTIO-BLK] Queue initialization failed\n");
            return None;
        }
    };
    uart_puts("[VIRTIO-BLK] Request queue initialized\n");

    let mut storage = match BlockDevice::initialize(&block_device, queue) {
        Ok(storage) => storage,
        Err(_) => {
            uart_puts("[VIRTIO-BLK] Block device initialization failed\n");
            return None;
        }
    };

    diagnostics::test_block_device(&mut storage);
    diagnostics::inspect_sector_zero(&mut storage);

    uart_puts("[STORAGE] Creating disk reader...\n");
    let mut disk = match SectorReader::whole_disk(storage) {
        Ok(disk) => disk,
        Err(_) => {
            uart_puts("[STORAGE] Disk reader initialization failed\n");
            return None;
        }
    };

    diagnostics::test_sector_reader(&mut disk);
    uart_puts("[GPT] Reading partition table...\n");

    let (partition, info) = match partition::discover_data_partition(disk) {
        Ok(result) => result,
        Err(_) => {
            uart_puts("[GPT] Data partition discovery failed\n");
            return None;
        }
    };

    uart_puts("[GPT] Data partition found\n[GPT] Start LBA: ");
    crate::uart_put_hex(info.start_sector);
    uart_puts("\n[GPT] Sector count: ");
    crate::uart_put_hex(info.sector_count);
    uart_puts("\n[FAT] Mounting filesystem...\n");

    let filesystem = match MountedFilesystem::mount(partition) {
        Ok(filesystem) => filesystem,
        Err(_) => {
            uart_puts("[FAT] Mount failed\n");
            return None;
        }
    };

    uart_puts("[FAT] Filesystem mounted successfully\n");
    diagnostics::inspect_filesystem(&filesystem);
    uart_puts("[STORAGE] Read-only mount retained\n");
    Some(filesystem)
}
