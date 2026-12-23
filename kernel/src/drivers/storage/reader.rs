/*
 * Filename: reader.rs
 * Purpose: Adapts the synchronous VirtIO block driver into a bounded byte-stream reader for Hadris.
 */

use crate::drivers::virtio::block::BlockDevice;
use hadris_io::{Error as HadrisError, ErrorKind, SeekFrom};
use hadris_io::sync::{Read, Seek};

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