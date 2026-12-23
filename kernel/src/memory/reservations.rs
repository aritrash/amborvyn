/*
 * Filename: reservations.rs
 * Purpose: Stores physical memory ranges excluded from general allocation.
 */

use super::map::{MemoryRegion, MemoryRegionType};

pub const MAX_RESERVATIONS: usize = 32;

pub struct ReservationSet {
    entries: [Option<MemoryRegion>; MAX_RESERVATIONS],
    count: usize,
}

impl ReservationSet {
    pub const fn new() -> Self {
        Self {
            entries: [None; MAX_RESERVATIONS],
            count: 0,
        }
    }

    pub fn add(&mut self, base: u64, size: u64) -> bool {
        if size == 0 || base.checked_add(size).is_none() || self.count == MAX_RESERVATIONS {
            return false;
        }

        self.entries[self.count] = Some(MemoryRegion {
            base,
            size,
            region_type: MemoryRegionType::Reserved,
        });
        self.count += 1;
        true
    }

    pub fn regions(&self) -> impl Iterator<Item = &MemoryRegion> {
        self.entries[..self.count].iter().filter_map(Option::as_ref)
    }

    pub fn len(&self) -> usize {
        self.count
    }
}
