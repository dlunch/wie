use alloc::vec::Vec;
use core::ops::Range;

use wie_util::{Result, WieError};

// FreeMemSize is identical across the SDK handset profiles.
pub const HEAP_BYTES: usize = 0x0f0000;

pub struct Media {
    pub extent: Range<usize>,
    pub variable: bool,
}

/// Media bodies in guest memory: the program's own bodies, followed by the heap they grow into.
pub struct MediaPool {
    pub entries: Vec<Media>,
    pub bytes: Vec<u8>,
}

impl MediaPool {
    pub fn new(entries: Vec<Media>, bodies: &[u8]) -> Self {
        let mut bytes = bodies.to_vec();
        bytes.resize(bodies.len() + HEAP_BYTES, 0);
        Self { entries, bytes }
    }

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
            let mut occupied: Vec<_> = self.entries.iter().filter(|m| !m.extent.is_empty()).map(|m| m.extent.clone()).collect();
            occupied.sort_unstable_by_key(|r| r.start);
            let next = occupied.iter().find(|r| r.start >= old.end).map_or(self.bytes.len(), |r| r.start);
            if old.is_empty() || next.saturating_sub(old.start) < size {
                // A relocated block may overlap its old extent; copy_within preserves its contents.
                start = 0;
                for block in occupied {
                    if block == old {
                        continue;
                    }
                    if block.start - start >= size {
                        break;
                    }
                    start = block.end;
                }
            }
            let end = start
                .checked_add(size)
                .filter(|&end| end <= self.bytes.len())
                .ok_or(WieError::AllocationFailure)?;
            self.bytes.copy_within(old.clone(), start);
            self.bytes[start + old.len()..end].fill(0);
        }
        let extent = start..start + size;
        self.entries[id as usize].extent = extent.clone();
        Ok(&mut self.bytes[extent])
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use super::*;

    #[test]
    fn growth_only_needs_space_for_the_additional_bytes() -> Result<()> {
        let mut pool = MediaPool::new(
            vec![Media {
                extent: 0..100,
                variable: true,
            }],
            &[7; 100],
        );
        let bytes = pool.resize(0, 150, 100)?;
        assert_eq!(&bytes[..100], &[7; 100]);
        assert_eq!(&bytes[100..], &[0; 50]);
        assert_eq!(pool.entries[0].extent, 0..150);
        Ok(())
    }

    #[test]
    fn unallocated_media_at_the_end_of_the_pool_is_readable() -> Result<()> {
        let pool = MediaPool::new(
            vec![Media {
                extent: 100..100,
                variable: true,
            }],
            &[7; 100],
        );
        assert_eq!(pool.bytes[pool.byte_range(0, 1, 1)?], [0]);
        Ok(())
    }
}
