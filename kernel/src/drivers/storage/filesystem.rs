/*
 * Filename: filesystem.rs
 * Purpose: Mounts a FAT volume through Hadris and provides read-only root-directory inspection.
 */

use hadris_fat::sync::FatVolume;
use hadris_io::ErrorKind;

use super::reader::SectorReader;

pub struct MountedFilesystem {
    volume: FatVolume<SectorReader>,
}

impl MountedFilesystem {
    pub fn mount(partition: SectorReader) -> Result<Self, ErrorKind> {
        let volume = FatVolume::open(partition).map_err(|_| ErrorKind::InvalidData)?;
        Ok(Self { volume })
    }

    pub fn root_entry_count(&self) -> Result<usize, ErrorKind> {
        let root = self.volume.root_dir();
        let mut entries = root.entries();
        let mut count = 0;

        while let Some(entry) = entries.next() {
            entry.map_err(|_| ErrorKind::InvalidData)?;
            count += 1;
        }

        Ok(count)
    }
}