/*
 * Filename: filesystem.rs
 * Purpose: Mounts a FAT volume through Hadris and provides path-based directory enumeration and file access.
 */

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use hadris_fat::sync::{FatDir, FatVolume, FatVolumeReadExt, FatVolumeWriteExt, FileEntry, Read, Write};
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

    fn resolve_entry(&self, path: &str) -> Result<FileEntry, ErrorKind> {
        let mut components = path.split('/').filter(|part| !part.is_empty());
        let mut directory = self.volume.root_dir();
        let mut selected = None;

        while let Some(component) = components.next() {
            let mut entries = directory.entries();
            let mut found = None;

            while let Some(entry) = entries.next() {
                let entry = entry.map_err(|_| ErrorKind::InvalidData)?;
                let file = entry.as_entry().ok_or(ErrorKind::InvalidData)?;

                if file.name().eq_ignore_ascii_case(component) {
                    found = Some(file.clone());
                    break;
                }
            }

            let file = found.ok_or(ErrorKind::NotFound)?;

            if components.clone().next().is_some() {
                if !file.is_directory() {
                    return Err(ErrorKind::InvalidInput);
                }
                directory = directory.open_entry(&file).map_err(|_| ErrorKind::InvalidData)?;
            } else {
                selected = Some(file);
            }
        }

        selected.ok_or(ErrorKind::InvalidInput)
    }

    fn resolve_directory(&self, path: &str) -> Result<FatDir<'_, SectorReader>, ErrorKind> {
        let mut directory = self.volume.root_dir();

        for component in path.split('/').filter(|part| !part.is_empty()) {
            let mut entries = directory.entries();
            let mut found = None;

            while let Some(entry) = entries.next() {
                let entry = entry.map_err(|_| ErrorKind::InvalidData)?;
                let file = entry.as_entry().ok_or(ErrorKind::InvalidData)?;

                if file.name().eq_ignore_ascii_case(component) {
                    found = Some(file.clone());
                    break;
                }
            }

            let file = found.ok_or(ErrorKind::NotFound)?;

            if !file.is_directory() {
                return Err(ErrorKind::InvalidInput);
            }

            directory = directory.open_entry(&file).map_err(|_| ErrorKind::InvalidData)?;
        }

        Ok(directory)
    }

    pub fn list(&self, path: &str) -> Result<Vec<DirectoryItem>, ErrorKind> {
        let directory = self.resolve_directory(path)?;
        let mut entries = directory.entries();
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

    pub fn list_root(&self) -> Result<Vec<DirectoryItem>, ErrorKind> {
        self.list("/")
    }

    pub fn root_entry_count(&self) -> Result<usize, ErrorKind> {
        Ok(self.list_root()?.len())
    }

    pub fn metadata(&self, path: &str) -> Result<DirectoryItem, ErrorKind> {
        let file = self.resolve_entry(path)?;

        Ok(DirectoryItem {
            name: file.name().into_owned(),
            is_directory: file.is_directory(),
            size: file.len(),
        })
    }

    pub fn read_file(&self, path: &str, output: &mut [u8]) -> Result<usize, ErrorKind> {
        let file_entry = self.resolve_entry(path)?;

        if file_entry.is_directory() {
            return Err(ErrorKind::InvalidInput);
        }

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

    pub fn read_root_file(&self, filename: &str, output: &mut [u8]) -> Result<usize, ErrorKind> {
        self.read_file(filename, output)
    }

    pub fn write_file(&self, path: &str, input: &[u8]) -> Result<usize, ErrorKind> {
        let path = path.trim_matches('/');
        let (parent_path, filename) = match path.rsplit_once('/') {
            Some((parent, filename)) => (parent, filename),
            None => ("", path),
        };

        if filename.is_empty() {
            return Err(ErrorKind::InvalidInput);
        }

        let parent = self.resolve_directory(parent_path)?;
        let entry = match self.resolve_entry(path) {
            Ok(entry) => {
                if entry.is_directory() {
                    return Err(ErrorKind::InvalidInput);
                }
                self.volume.truncate(&entry, 0).map_err(|_| ErrorKind::Other)?;
                entry
            }
            Err(ErrorKind::NotFound) => self.volume.create_file(&parent, filename).map_err(|_| ErrorKind::Other)?,
            Err(error) => return Err(error),
        };

        let mut writer = self.volume.write_file(&entry).map_err(|_| ErrorKind::Other)?;
        let written = writer.write(input).map_err(|_| ErrorKind::Other)?;
        if written != input.len() {
            return Err(ErrorKind::Other);
        }

        writer.finish().map_err(|_| ErrorKind::Other)?;
        self.volume.sync().map_err(|_| ErrorKind::Other)?;

        Ok(written)
    }

    pub fn append_file(&self, path: &str, input: &[u8]) -> Result<usize, ErrorKind> {
        let entry = self.resolve_entry(path)?;

        if entry.is_directory() {
            return Err(ErrorKind::InvalidInput);
        }

        let mut writer = hadris_fat::sync::write::FileWriter::new_append(&self.volume, &entry).map_err(|_| ErrorKind::Other)?;
        let written = writer.write(input).map_err(|_| ErrorKind::Other)?;

        if written != input.len() {
            return Err(ErrorKind::Other);
        }

        writer.finish().map_err(|_| ErrorKind::Other)?;
        self.volume.sync().map_err(|_| ErrorKind::Other)?;

        Ok(written)
    }

    pub fn delete_file(&self, path: &str) -> Result<(), ErrorKind> {
        let entry = self.resolve_entry(path)?;
        if entry.is_directory() {
            return Err(ErrorKind::InvalidInput);
        }
        self.volume.delete(&entry).map_err(|_| ErrorKind::Other)?;
        self.volume.sync().map_err(|_| ErrorKind::Other)?;
        Ok(())
    }

    pub fn sync(&self) -> Result<(), ErrorKind> {
        self.volume.sync().map_err(|_| ErrorKind::Other)
    }
}
