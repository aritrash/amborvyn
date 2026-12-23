/*
 * Filename: map.rs
 * Purpose: Defines physical memory region representations.
 */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryRegionType {
    Ram,
    Reserved,
    Mmio,
}

#[derive(Clone, Copy, Debug)]
pub struct MemoryRegion {
    pub base: u64,
    pub size: u64,
    pub region_type: MemoryRegionType,
}

impl MemoryRegion {
    pub fn end(&self) -> Option<u64> {
        self.base.checked_add(self.size)
    }
}
