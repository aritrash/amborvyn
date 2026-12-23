/*
 * Filename: reader.rs
 * Purpose: Adapts the synchronous VirtIO block driver into a bounded byte-stream reader and writer for Hadris.
 */

use crate::drivers::virtio::block::BlockDevice;
use hadris_io::{Error as HadrisError, ErrorKind, SeekFrom};
use hadris_io::sync::{Read, Seek, Write};

const SECTOR_SIZE: u64 = 512;

pub struct SectorReader {
    device: BlockDevice,
    base_sector: u64,
    length: u64,
    position: u64,
}

impl SectorReader {
    pub fn whole_disk(device: BlockDevice) -> Result<Self, ErrorKind> {
        let length = device.capacity_sectors.checked_mul(SECTOR_SIZE).ok_or(ErrorKind::InvalidInput)?;
        Ok(Self { device, base_sector: 0, length, position: 0 })
    }

    pub fn into_partition(self, start_sector: u64, sector_count: u64) -> Result<Self, ErrorKind> {
        let end_sector = start_sector.checked_add(sector_count).ok_or(ErrorKind::InvalidInput)?;
        if sector_count == 0 || end_sector > self.device.capacity_sectors {
            return Err(ErrorKind::InvalidInput);
        }
        let length = sector_count.checked_mul(SECTOR_SIZE).ok_or(ErrorKind::InvalidInput)?;
        Ok(Self { device: self.device, base_sector: start_sector, length, position: 0 })
    }

    pub fn length(&self) -> u64 {
        self.length
    }

    pub fn self_test(&mut self) -> Result<(), ErrorKind> {
        const TEST_OFFSET: u64 = 512128;
        const TEST_LENGTH: usize = 32;

        let original_position = self.position;
        let mut original = [0u8; TEST_LENGTH];
        let mut pattern = [0u8; TEST_LENGTH];
        let mut readback = [0u8; TEST_LENGTH];

        for (index, byte) in pattern.iter_mut().enumerate() {
            *byte = (index as u8).wrapping_mul(19).wrapping_add(0xA7);
        }

        crate::uart_puts("[SECTOR-READER] Seeking to test offset...\n");
        if self.seek(SeekFrom::Start(TEST_OFFSET)).is_err() {
            crate::uart_puts("[SECTOR-READER] Initial seek FAILED\n");
            return Err(ErrorKind::Other);
        }

        crate::uart_puts("[SECTOR-READER] Reading original bytes...\n");
        match self.read(&mut original) {
            Ok(TEST_LENGTH) => {
                crate::uart_puts("[SECTOR-READER] Original read PASSED\n");
                if self.seek(SeekFrom::Start(TEST_OFFSET)).is_err() {
                    crate::uart_puts("[SECTOR-READER] Pre-write seek FAILED\n");
                    let _ = self.seek(SeekFrom::Start(original_position));
                    return Err(ErrorKind::Other);
                }
            }
            _ => {
                crate::uart_puts("[SECTOR-READER] Original read FAILED\n");
                let _ = self.seek(SeekFrom::Start(original_position));
                return Err(ErrorKind::Other);
            }
        }

        crate::uart_puts("[SECTOR-READER] Writing test pattern...\n");
        let write_result = self.write(&pattern);

        match write_result {
            Ok(TEST_LENGTH) => crate::uart_puts("[SECTOR-READER] Write PASSED\n"),
            _ => crate::uart_puts("[SECTOR-READER] Write FAILED\n"),
        }

        let mut result = if write_result == Ok(TEST_LENGTH) {
            crate::uart_puts("[SECTOR-READER] Seeking for readback...\n");

            if self.seek(SeekFrom::Start(TEST_OFFSET)).is_err() {
                crate::uart_puts("[SECTOR-READER] Readback seek FAILED\n");
                Err(ErrorKind::Other)
            } else {
                crate::uart_puts("[SECTOR-READER] Reading back data...\n");

                match self.read(&mut readback) {
                    Ok(TEST_LENGTH) if readback == pattern => {
                        crate::uart_puts("[SECTOR-READER] Readback verification PASSED\n");
                        Ok(())
                    }
                    Ok(count) => {
                        crate::uart_puts("[SECTOR-READER] DATA MISMATCH\n");
                        crate::uart_puts("[SECTOR-READER] Bytes read: ");
                        crate::uart_put_dec(count as u64);
                        crate::uart_puts("\n");

                        for index in 0..TEST_LENGTH {
                            if readback[index] != pattern[index] {
                                crate::uart_puts("[SECTOR-READER] First mismatch at index: ");
                                crate::uart_put_dec(index as u64);
                                crate::uart_puts("\nExpected: ");
                                crate::uart_put_hex(pattern[index] as u64);
                                crate::uart_puts(" Actual: ");
                                crate::uart_put_hex(readback[index] as u64);
                                crate::uart_puts("\n");
                                break;
                            }
                        }

                        // Inspect the underlying sector directly to distinguish a reader-offset issue from a device-I/O issue.
                        crate::uart_puts("[SECTOR-READER] Inspecting raw sector...\n");
                        let mut raw_sector = [0u8; 512];
                        match self.device.read_sector(TEST_OFFSET / SECTOR_SIZE, &mut raw_sector) {
                            Ok(()) => {
                                let sector_offset = (TEST_OFFSET % SECTOR_SIZE) as usize;
                                for index in 0..TEST_LENGTH {
                                    let actual = raw_sector[sector_offset + index];
                                    if actual != pattern[index] {
                                        crate::uart_puts("[SECTOR-READER] Raw mismatch at index: ");
                                        crate::uart_put_dec(index as u64);
                                        crate::uart_puts(" Expected: ");
                                        crate::uart_put_hex(pattern[index] as u64);
                                        crate::uart_puts(" Actual: ");
                                        crate::uart_put_hex(actual as u64);
                                        crate::uart_puts("\n");
                                        break;
                                    }
                                }
                            }
                            Err(_) => crate::uart_puts("[SECTOR-READER] Raw sector read FAILED\n"),
                        }

                        Err(ErrorKind::InvalidData)
                    }
                    Err(_) => {
                        crate::uart_puts("[SECTOR-READER] Readback FAILED\n");
                        Err(ErrorKind::Other)
                    }
                }
            }
        } else {
            Err(ErrorKind::Other)
        };

        crate::uart_puts("[SECTOR-READER] Restoring original bytes...\n");

        match self.seek(SeekFrom::Start(TEST_OFFSET)) {
            Ok(_) => match self.write(&original) {
                Ok(TEST_LENGTH) => crate::uart_puts("[SECTOR-READER] Restoration PASSED\n"),
                _ => {
                    crate::uart_puts("[SECTOR-READER] RESTORATION FAILED\n");
                    result = Err(ErrorKind::Other);
                }
            },
            Err(_) => {
                crate::uart_puts("[SECTOR-READER] Restoration seek FAILED\n");
                result = Err(ErrorKind::Other);
            }
        }

        let _ = self.seek(SeekFrom::Start(original_position));
        result
    }
}

impl Read for SectorReader {
    type Error = ErrorKind;

    fn read(&mut self, output: &mut [u8]) -> Result<usize, HadrisError<ErrorKind>> {
        if output.is_empty() || self.position >= self.length {
            return Ok(0);
        }

        let count = output.len().min((self.length - self.position) as usize);
        let mut copied = 0;

        while copied < count {
            let relative_sector = self.position / SECTOR_SIZE;
            let sector_offset = (self.position % SECTOR_SIZE) as usize;
            let sector = self.base_sector.checked_add(relative_sector).ok_or_else(|| HadrisError::from_kind(ErrorKind::InvalidInput))?;
            let mut buffer = [0u8; 512];

            self.device.read_sector(sector, &mut buffer).map_err(|_| HadrisError::from_kind(ErrorKind::Other))?;

            let chunk = (512 - sector_offset).min(count - copied);
            output[copied..copied + chunk].copy_from_slice(&buffer[sector_offset..sector_offset + chunk]);

            copied += chunk;
            self.position += chunk as u64;
        }

        Ok(copied)
    }
}

impl Write for SectorReader {
    type Error = ErrorKind;

    fn write(&mut self, input: &[u8]) -> Result<usize, HadrisError<ErrorKind>> {
        if input.is_empty() || self.position >= self.length {
            return Ok(0);
        }

        let remaining = self.length - self.position;
        let count = if remaining < input.len() as u64 { remaining as usize } else { input.len() };
        let mut written = 0;

        while written < count {
            let relative_sector = self.position / SECTOR_SIZE;
            let sector_offset = (self.position % SECTOR_SIZE) as usize;
            let sector = self.base_sector.checked_add(relative_sector).ok_or_else(|| HadrisError::from_kind(ErrorKind::InvalidInput))?;
            let mut buffer = [0u8; 512];

            self.device.read_sector(sector, &mut buffer).map_err(|_| HadrisError::from_kind(ErrorKind::Other))?;

            let chunk = (512 - sector_offset).min(count - written);
            buffer[sector_offset..sector_offset + chunk].copy_from_slice(&input[written..written + chunk]);

            self.device.write_sector(sector, &buffer).map_err(|_| HadrisError::from_kind(ErrorKind::Other))?;

            written += chunk;
            self.position += chunk as u64;
        }

        Ok(written)
    }

    fn flush(&mut self) -> Result<(), HadrisError<ErrorKind>> {
        self.device.flush().map_err(|_| HadrisError::from_kind(ErrorKind::Other))
    }
}

impl Seek for SectorReader {
    type Error = ErrorKind;

    fn seek(&mut self, from: SeekFrom) -> Result<u64, HadrisError<ErrorKind>> {
        let next = match from {
            SeekFrom::Start(position) => position,
            SeekFrom::Current(offset) => self.position.checked_add_signed(offset).ok_or_else(|| HadrisError::from_kind(ErrorKind::InvalidInput))?,
            SeekFrom::End(offset) => self.length.checked_add_signed(offset).ok_or_else(|| HadrisError::from_kind(ErrorKind::InvalidInput))?,
        };

        if next > self.length {
            return Err(HadrisError::from_kind(ErrorKind::InvalidInput));
        }

        self.position = next;
        Ok(next)
    }
}