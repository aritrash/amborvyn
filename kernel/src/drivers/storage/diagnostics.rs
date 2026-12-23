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

pub fn test_fat_write(filesystem: &MountedFilesystem) {
    const TEST_PATH: &str = "/WRITE.TXT";
    const TEST_DATA: &[u8] = b"Amborvyn FAT32 write test\r\nStorage subsystem operational.\r\n";

    uart_puts("\n[FAT-WRITE] Starting filesystem write test...\n");

    uart_puts("[FAT-WRITE] Creating/writing WRITE.TXT...\n");
    match super::fsops::write(filesystem, TEST_PATH, TEST_DATA) {
        Ok(count) if count == TEST_DATA.len() => {
            uart_puts("[FAT-WRITE] Write successful: ");
            uart_put_dec(count as u64);
            uart_puts(" bytes\n");
        }
        Ok(_) => {
            uart_puts("[FAT-WRITE] Incomplete write\n");
            return;
        }
        Err(_) => {
            uart_puts("[FAT-WRITE] Write FAILED\n");
            return;
        }
    }

    uart_puts("[FAT-WRITE] Checking file metadata...\n");
    match filesystem.metadata(TEST_PATH) {
        Ok(metadata) if metadata.size == TEST_DATA.len() as u64 && !metadata.is_directory => {
            uart_puts("[FAT-WRITE] Metadata verification PASSED\n");
        }
        _ => {
            uart_puts("[FAT-WRITE] Metadata verification FAILED\n");
            return;
        }
    }

    uart_puts("[FAT-WRITE] Reopening file...\n");
    let handle = match super::fsops::open(filesystem, TEST_PATH) {
        Ok(handle) => handle,
        Err(_) => {
            uart_puts("[FAT-WRITE] File reopen FAILED\n");
            return;
        }
    };

    let mut readback = [0u8; 128];

    uart_puts("[FAT-WRITE] Reading file contents...\n");
    let count = match super::fsops::read(filesystem, &handle, &mut readback) {
        Ok(count) => count,
        Err(_) => {
            uart_puts("[FAT-WRITE] Readback FAILED\n");
            return;
        }
    };

    if count != TEST_DATA.len() || &readback[..count] != TEST_DATA {
        uart_puts("[FAT-WRITE] CONTENT VERIFICATION FAILED\n");
        return;
    }

    uart_puts("[FAT-WRITE] Content verification PASSED\n");
    uart_puts("[FAT-WRITE] FAT32 CREATE/WRITE/READ TEST PASSED\n");
}

pub fn test_fat_overwrite(filesystem: &MountedFilesystem) {
    const TEST_PATH: &str = "/WRITE.TXT";
    const OVERWRITE_DATA: &[u8] = b"Amborvyn overwrite verification.\r\n";

    uart_puts("\n[FAT-OVERWRITE] Starting overwrite test...\n");

    match super::fsops::write(filesystem, TEST_PATH, OVERWRITE_DATA) {
        Ok(count) if count == OVERWRITE_DATA.len() => uart_puts("[FAT-OVERWRITE] Write PASSED\n"),
        _ => {
            uart_puts("[FAT-OVERWRITE] Write FAILED\n");
            return;
        }
    }

    match filesystem.metadata(TEST_PATH) {
        Ok(metadata) if metadata.size == OVERWRITE_DATA.len() as u64 => uart_puts("[FAT-OVERWRITE] Metadata PASSED\n"),
        _ => {
            uart_puts("[FAT-OVERWRITE] Metadata FAILED\n");
            return;
        }
    }

    let handle = match super::fsops::open(filesystem, TEST_PATH) {
        Ok(handle) => handle,
        Err(_) => {
            uart_puts("[FAT-OVERWRITE] Open FAILED\n");
            return;
        }
    };

    let mut buffer = [0u8; 128];

    match super::fsops::read(filesystem, &handle, &mut buffer) {
        Ok(count) if count == OVERWRITE_DATA.len() && &buffer[..count] == OVERWRITE_DATA => uart_puts("[FAT-OVERWRITE] Content verification PASSED\n"),
        _ => {
            uart_puts("[FAT-OVERWRITE] Content verification FAILED\n");
            return;
        }
    }

    uart_puts("[FAT-OVERWRITE] OVERWRITE TEST PASSED\n");
    uart_puts("\n");
}

pub fn test_fat_append(filesystem: &MountedFilesystem) {
    const TEST_PATH: &str = "/WRITE.TXT";
    const PREFIX: &[u8] = b"Amborvyn overwrite verification.\r\n";
    const SUFFIX: &[u8] = b"Append operation verified.\r\n";

    uart_puts("\n[FAT-APPEND] Starting append test...\n");

    match super::fsops::append(filesystem, TEST_PATH, SUFFIX) {
        Ok(count) if count == SUFFIX.len() => uart_puts("[FAT-APPEND] Write PASSED\n"),
        _ => {
            uart_puts("[FAT-APPEND] Write FAILED\n");
            return;
        }
    }

    let expected_size = PREFIX.len() + SUFFIX.len();

    match filesystem.metadata(TEST_PATH) {
        Ok(metadata) if metadata.size == expected_size as u64 => uart_puts("[FAT-APPEND] Metadata PASSED\n"),
        _ => {
            uart_puts("[FAT-APPEND] Metadata FAILED\n");
            return;
        }
    }

    let handle = match super::fsops::open(filesystem, TEST_PATH) {
        Ok(handle) => handle,
        Err(_) => {
            uart_puts("[FAT-APPEND] Open FAILED\n");
            return;
        }
    };

    let mut buffer = [0u8; 128];
    let mut expected = [0u8; 128];

    expected[..PREFIX.len()].copy_from_slice(PREFIX);
    expected[PREFIX.len()..expected_size].copy_from_slice(SUFFIX);

    match super::fsops::read(filesystem, &handle, &mut buffer) {
        Ok(count) if count == expected_size && &buffer[..count] == &expected[..expected_size] => uart_puts("[FAT-APPEND] Content verification PASSED\n"),
        _ => {
            uart_puts("[FAT-APPEND] Content verification FAILED\n");
            return;
        }
    }

    uart_puts("[FAT-APPEND] APPEND TEST PASSED\n");
    uart_puts("\n");
}

pub fn test_fat_delete(filesystem: &MountedFilesystem) {
    const TEST_PATH: &str = "/WRITE.TXT";

    uart_puts("\n[FAT-DELETE] Starting deletion test...\n");

    match filesystem.metadata(TEST_PATH) {
        Ok(metadata) if !metadata.is_directory => uart_puts("[FAT-DELETE] Target file found\n"),
        _ => {
            uart_puts("[FAT-DELETE] Target file missing or invalid\n");
            return;
        }
    }

    match super::fsops::delete(filesystem, TEST_PATH) {
        Ok(()) => uart_puts("[FAT-DELETE] Delete operation PASSED\n"),
        Err(_) => {
            uart_puts("[FAT-DELETE] Delete operation FAILED\n");
            return;
        }
    }

    match filesystem.metadata(TEST_PATH) {
        Err(hadris_io::ErrorKind::NotFound) => uart_puts("[FAT-DELETE] Metadata removal verification PASSED\n"),
        _ => {
            uart_puts("[FAT-DELETE] File still exists or metadata lookup failed\n");
            return;
        }
    }

    uart_puts("[FAT-DELETE] DELETE TEST PASSED\n");
    uart_puts("\n");
}

pub fn test_persistence(filesystem: &MountedFilesystem) {
    const PATH: &str = "/PERSIST.TXT";
    const EXPECTED: &[u8] = b"AMBORVYN PERSISTENCE TEST\r\nStorage survived reboot verification.\r\n";

    uart_puts("\n[PERSIST] Starting read-only persistence verification...\n");

    let mut buffer = [0u8; 128];

    uart_puts("[PERSIST] Checking for existing persistence file...\n");

    match filesystem.read_file(PATH, &mut buffer) {
        Ok(count) => {
            uart_puts("[PERSIST] Existing file found\n");
            uart_puts("[PERSIST] Bytes read: ");
            uart_put_dec(count as u64);
            uart_puts("\n");

            uart_puts("[PERSIST] Comparing stored payload...\n");

            if count == EXPECTED.len() && &buffer[..count] == EXPECTED {
                uart_puts("[PERSIST] Payload comparison PASSED\n");
                uart_puts("[PERSIST] REBOOT PERSISTENCE VERIFIED\n");
            } else {
                uart_puts("[PERSIST] Payload comparison FAILED\n");
                uart_puts("[PERSIST] Stored contents differ from expected payload\n");
            }
        }
        Err(_) => {
            uart_puts("[PERSIST] Persistence file not found or read failed\n");
            uart_puts("[PERSIST] REBOOT PERSISTENCE VERIFICATION FAILED\n");
        }
    }

    uart_puts("\n");
}