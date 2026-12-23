/*
 * Filename: filesystem.rs
 * Purpose: Mounts a FAT volume through Hadris and provides read-only directory enumeration and file access.
 */

use alloc::string::String;
use alloc::vec::Vec;

use hadris_fat::sync::{FatVolume, FatVolumeReadExt, Read};
use hadris_io::ErrorKind;

use super::reader::SectorReader;

pub struct DirectoryItem {
    pub name: String,
    pub is_directory: bool,
    pub size: u64,
}

pub struct MountedFilesystem {
    volume: FatVolume<SectorReader>,
}

impl MountedFilesystem {
    pub fn mount(partition: SectorReader) -> Result<Self, ErrorKind> {
        let volume = FatVolume::open(partition).map_err(|_| ErrorKind::InvalidData)?;
        Ok(Self { volume })
    }

    pub fn list_root(&self) -> Result<Vec<DirectoryItem>, ErrorKind> {
        let root = self.volume.root_dir();
        let mut entries = root.entries();
        let mut result = Vec::new();

        while let Some(entry) = entries.next() {
            let entry = entry.map_err(|_| ErrorKind::InvalidData)?;
            let file = entry.as_entry().ok_or(ErrorKind::InvalidData)?;

            result.push(DirectoryItem {
                name: entry.name().into_owned(),
                is_directory: file.is_directory(),
                size: file.len(),
            });
        }

        Ok(result)
    }

    pub fn root_entry_count(&self) -> Result<usize, ErrorKind> {
        Ok(self.list_root()?.len())
    }

    pub fn read_root_file(&self, filename: &str, output: &mut [u8]) -> Result<usize, ErrorKind> {
        let file_entry = {
            let root = self.volume.root_dir();
            let mut entries = root.entries();
            let mut selected = None;

            while let Some(entry) = entries.next() {
                let entry = entry.map_err(|_| ErrorKind::InvalidData)?;
                let file = entry.as_entry().ok_or(ErrorKind::InvalidData)?;

                if file.name().eq_ignore_ascii_case(filename) {
                    if file.is_directory() {
                        return Err(ErrorKind::InvalidInput);
                    }
                    selected = Some(file.clone());
                    break;
                }
            }

            selected.ok_or(ErrorKind::NotFound)?
        };

        let mut reader = self.volume.read_file(&file_entry).map_err(|_| ErrorKind::InvalidData)?;
        let mut total = 0;

        while total < output.len() {
            let count = reader.read(&mut output[total..]).map_err(|_| ErrorKind::InvalidData)?;
            if count == 0 {
                break;
            }
            total += count;
        }

        Ok(total)
    }
}