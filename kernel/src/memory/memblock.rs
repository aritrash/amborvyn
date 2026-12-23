/*
 * Filename: memblock.rs
 * Purpose: Adapts the external Linux-inspired memblock implementation for Amborvyn.
 */

use super::map::{MemoryRegion, MemoryRegionType};
use the_memblock::{Memblock, MemblockFlags};

pub const PAGE_SIZE: u64 = 4096;
pub const MAX_MEMORY_REGIONS: usize = 32;
pub const MAX_RESERVED_REGIONS: usize = 32;
pub const MAX_AVAILABLE_REGIONS: usize = 64;

pub struct MemBlock {
    inner: Memblock<u64, 32>,
}

impl MemBlock {
    pub const fn new() -> Self {
        Self {
            inner: Memblock::new(),
        }
    }

    pub fn add_memory(&mut self, base: u64, size: u64) -> bool {
        self.inner.add(base, size).is_ok()
    }

    pub fn reserve(&mut self, base: u64, size: u64) -> bool {
        self.inner.reserve(base, size).is_ok()
    }

    pub fn validate_reservations(&self) -> bool {
        !self.inner.memory().is_empty()
            && self
                .inner
                .reserved()
                .regions()
                .iter()
                .all(|region| self.inner.is_region_memory(region.base(), region.size()))
    }

    pub fn memory_regions(&self) -> impl Iterator<Item = MemoryRegion> + '_ {
        self.inner
            .memory()
            .regions()
            .iter()
            .map(|region| MemoryRegion {
                base: region.base(),
                size: region.size(),
                region_type: MemoryRegionType::Ram,
            })
    }

    pub fn reserved_regions(&self) -> impl Iterator<Item = MemoryRegion> + '_ {
        self.inner
            .reserved()
            .regions()
            .iter()
            .map(|region| MemoryRegion {
                base: region.base(),
                size: region.size(),
                region_type: MemoryRegionType::Reserved,
            })
    }

    pub fn memory_count(&self) -> usize {
        self.inner.memory().count()
    }

    pub fn reserved_count(&self) -> usize {
        self.inner.reserved().count()
    }

    pub fn total_memory(&self) -> Option<u64> {
        Some(self.inner.phys_mem_size())
    }

    pub fn total_reserved_memory(&self) -> Option<u64> {
        Some(self.inner.reserved_size())
    }

    pub fn available_regions(
        &self,
        output: &mut [Option<MemoryRegion>; MAX_AVAILABLE_REGIONS],
    ) -> Option<usize> {
        output.fill(None);

        if !self.validate_reservations() {
            return None;
        }

        let mut count = 0;

        for (start, end) in self.inner.free_mem_ranges(MemblockFlags::NONE) {
            let available_start = start.checked_add(PAGE_SIZE - 1)? & !(PAGE_SIZE - 1);
            let available_end = end & !(PAGE_SIZE - 1);

            if available_end <= available_start {
                continue;
            }

            if count == MAX_AVAILABLE_REGIONS {
                return None;
            }

            output[count] = Some(MemoryRegion {
                base: available_start,
                size: available_end - available_start,
                region_type: MemoryRegionType::Ram,
            });

            count += 1;
        }

        Some(count)
    }
}
