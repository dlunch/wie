use alloc::vec::Vec;
use core::ops::Range;

use wie_util::{Result, WieError};

pub struct Media {
    pub extent: Range<usize>,
    pub variable: bool,
}

pub struct MediaPool {
    pub entries: Vec<Media>,
    pub bytes: Vec<u8>,
}

impl MediaPool {
    pub fn body(&self, id: i32) -> Result<&[u8]> {
        let entry = self.entries.get(id as usize).ok_or(WieError::InvalidMemoryAccess(id as u32))?;
        Ok(&self.bytes[entry.extent.clone()])
    }

    pub fn byte_range(&self, id: i32, offset: i32, count: usize) -> Result<Range<usize>> {
        let entry = self.entries.get(id as usize).ok_or(WieError::InvalidMemoryAccess(id as u32))?;
        let start = entry
            .extent
            .start
            .checked_add_signed(offset as isize)
            .ok_or(WieError::InvalidMemoryAccess(offset as u32))?;
        let end = start
            .checked_add(count)
            .filter(|&end| end <= self.bytes.len())
            .ok_or(WieError::InvalidMemoryAccess(offset as u32))?;
        Ok(start..end)
    }

    pub fn resize(&mut self, id: i32, size: usize, free: usize) -> Result<&mut [u8]> {
        let old = self
            .entries
            .get(id as usize)
            .filter(|m| m.variable)
            .ok_or(WieError::InvalidMemoryAccess(id as u32))?
            .extent
            .clone();
        let mut start = old.start;
        if size > old.len() {
            if size - old.len() > free {
                return Err(WieError::AllocationFailure);
            }
            // Handles keep their identity when their bytes move. Reuse the first gap between live allocations.
            let mut occupied: Vec<_> = self.entries.iter().filter(|m| !m.extent.is_empty()).map(|m| m.extent.clone()).collect();
            let limit = occupied.iter().map(|range| range.len()).sum::<usize>().saturating_add(free);
            occupied.sort_unstable_by_key(|r| r.start);
            start = 0;
            for block in occupied {
                if block.start - start >= size {
                    break;
                }
                start = block.end;
            }
            let end = start.checked_add(size).ok_or(WieError::AllocationFailure)?;
            if end > self.bytes.len() {
                if end > limit {
                    return Err(WieError::AllocationFailure);
                }
                self.bytes.try_reserve(end - self.bytes.len()).map_err(|_| WieError::AllocationFailure)?;
                self.bytes.resize(end, 0);
            }
            self.bytes.copy_within(old.clone(), start);
            self.bytes[start + old.len()..end].fill(0);
        }
        let extent = start..start + size;
        self.entries[id as usize].extent = extent.clone();
        if old.end == self.bytes.len() && extent.end < old.end {
            let end = self.entries.iter().map(|m| m.extent.end).max().unwrap_or(0);
            self.bytes.truncate(end);
        }
        Ok(&mut self.bytes[extent])
    }
}
