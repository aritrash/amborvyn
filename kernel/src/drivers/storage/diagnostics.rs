/*
 * Filename: diagnostics.rs
 * Purpose: Runs storage-device, byte-stream, and mounted-filesystem diagnostics with UART reporting.
 */

use crate::{uart_put_dec, uart_put_hex, uart_puts};

use super::filesystem::MountedFilesystem;
use super::reader::SectorReader;
use crate::drivers::virtio::block::BlockDevice;

pub fn test_block_device(storage: &mut BlockDevice) {
    uart_puts("[VIRTIO-BLK] Running isolated write test...\n");
    match storage.self_test() {
        Ok(()) => uart_puts("[STORAGE] Block write self-test PASSED\n"),
        Err(_) => uart_puts("[STORAGE] Block write self-test FAILED\n"),
    }
}

pub fn inspect_sector_zero(storage: &mut BlockDevice) {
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
}

pub fn test_sector_reader(disk: &mut SectorReader) {
    uart_puts("[STORAGE] Running byte-stream write test...\n");
    match disk.self_test() {
        Ok(()) => uart_puts("[STORAGE] Byte-stream write test PASSED\n"),
        Err(_) => uart_puts("[STORAGE] Byte-stream write test FAILED\n"),
    }
}

pub fn inspect_filesystem(filesystem: &MountedFilesystem) {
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

    uart_puts("[FAT] Opening README.TXT...\n");
    let mut file_buffer = [0u8; 256];
    match filesystem.read_root_file("README.TXT", &mut file_buffer) {
        Ok(count) => {
            uart_puts("[FAT] File read successfully: ");
            uart_put_dec(count as u64);
            uart_puts(" bytes\n[FAT] File contents begin:\n");
            match core::str::from_utf8(&file_buffer[..count]) {
                Ok(contents) => uart_puts(contents),
                Err(_) => uart_puts("[FAT] File contains invalid UTF-8\n"),
            }
            uart_puts("\n[FAT] File contents end\n");
        }
        Err(_) => uart_puts("[FAT] File read failed\n"),
    }

    uart_puts("[FSOPS] Listing root directory...\n");
    match super::fsops::list(filesystem, "/") {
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
    match super::fsops::open(filesystem, "/SYSTEM/INFO.TXT") {
        Ok(handle) => {
            uart_puts("[FSOPS] File opened successfully\n");
            let mut buffer = [0u8; 256];
            match super::fsops::read(filesystem, &handle, &mut buffer) {
                Ok(count) => {
                    uart_puts("[FSOPS] File read successfully: ");
                    uart_put_dec(count as u64);
                    uart_puts(" bytes\n[FSOPS] File contents:\n");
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
}
