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
        let Some(mut end) = base.checked_add(size) else { return false; };
        if size == 0 { return false; }
        let mut start = base;
        let mut index = 0usize;

        // Keep entries sorted and merge overlapping or adjacent ranges. Pi firmware
        // can describe the same carve-out in both /memreserve/ and /reserved-memory.
        while index < self.count {
            let Some(existing) = self.entries[index] else { return false; };
            let Some(existing_end) = existing.end() else { return false; };
            if existing_end < start {
                index += 1;
                continue;
            }
            if end < existing.base { break; }
            start = start.min(existing.base);
            end = end.max(existing_end);
            for move_index in index + 1..self.count {
                self.entries[move_index - 1] = self.entries[move_index];
            }
            self.count -= 1;
            self.entries[self.count] = None;
        }

        if self.count == MAX_RESERVATIONS { return false; }
        for move_index in (index..self.count).rev() {
            self.entries[move_index + 1] = self.entries[move_index];
        }
        self.entries[index] = Some(MemoryRegion {
            base: start,
            size: end - start,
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
