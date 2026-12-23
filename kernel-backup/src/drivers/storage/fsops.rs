/*
 * Filename: fsops.rs
 * Purpose: Provides the kernel-facing filesystem operations API for opening, reading, listing, writing and executing files.
 */

use alloc::string::String;

use hadris_io::ErrorKind;

use super::filesystem::{DirectoryItem, MountedFilesystem};

pub struct FileHandle {
    pub path: String,
    pub size: u64,
}

pub fn open(filesystem: &MountedFilesystem, path: &str) -> Result<FileHandle, ErrorKind> {
    let metadata = filesystem.metadata(path)?;

    if metadata.is_directory {
        return Err(ErrorKind::InvalidInput);
    }

    Ok(FileHandle {
        path: path.into(),
        size: metadata.size,
    })
}

pub fn read(filesystem: &MountedFilesystem, handle: &FileHandle, output: &mut [u8]) -> Result<usize, ErrorKind> {
    filesystem.read_file(&handle.path, output)
}

pub fn list(filesystem: &MountedFilesystem, path: &str) -> Result<alloc::vec::Vec<DirectoryItem>, ErrorKind> {
    filesystem.list(path)
}

pub fn write(filesystem: &MountedFilesystem, path: &str, input: &[u8]) -> Result<usize, ErrorKind> {
    filesystem.write_file(path, input)
}

pub fn append(filesystem: &MountedFilesystem, path: &str, input: &[u8]) -> Result<usize, ErrorKind> {
    filesystem.append_file(path, input)
}

pub fn delete(filesystem: &MountedFilesystem, path: &str) -> Result<(), ErrorKind> {
    filesystem.delete_file(path)
}

pub fn execute(_filesystem: &MountedFilesystem, _path: &str) -> Result<(), ErrorKind> {
    Err(ErrorKind::Unsupported)
}