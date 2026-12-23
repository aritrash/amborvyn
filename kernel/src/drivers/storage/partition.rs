/*
 * Filename: partition.rs
 * Purpose: Parses the GPT partition table and creates a bounded reader for the data partition.
 */

use hadris_part::{GptDisk, GptDiskReadExt};
use hadris_part::gpt::Guid;
use hadris_io::ErrorKind;

use super::reader::SectorReader;

const SECTOR_SIZE: u32 = 512;
const BASIC_DATA_GUID: &str = "EBD0A0A2-B9E5-4433-87C0-68B6B72699C7";

pub struct PartitionInfo {
    pub start_sector: u64,
    pub sector_count: u64,
}

pub fn discover_data_partition(mut disk: SectorReader) -> Result<(SectorReader, PartitionInfo), ErrorKind> {
    let disk_sectors = disk.length() / SECTOR_SIZE as u64;

    let guid = Guid::from_str(BASIC_DATA_GUID).ok_or(ErrorKind::InvalidData)?;
    let gpt = GptDisk::read_from(&mut disk, SECTOR_SIZE).map_err(|_| ErrorKind::InvalidData)?;

    for entry in &gpt.entries {
        if entry.type_guid != guid {
            continue;
        }

        let start = entry.first_lba.to_ne();
        let end = entry.last_lba.to_ne();

        if start == 0 || end < start || end >= disk_sectors {
            continue;
        }

        let sector_count = entry.size_sectors();
        if sector_count == 0 || start.checked_add(sector_count).is_none_or(|limit| limit > disk_sectors) {
            continue;
        }

        let info = PartitionInfo { start_sector: start, sector_count };
        let partition = disk.into_partition(start, sector_count)?;
        return Ok((partition, info));
    }

    Err(ErrorKind::NotFound)
}