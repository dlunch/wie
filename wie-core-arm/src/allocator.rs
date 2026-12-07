mod bucket;
mod list;

use wie_util::Result;

use crate::{
    ArmCore,
    core::{HEAP_BASE, HEAP_SIZE},
};

use self::{
    bucket::{BUCKET_MAX, BucketAllocator},
    list::ListAllocator,
};

pub struct Allocator;

impl Allocator {
    pub fn init(core: &mut ArmCore) -> Result<()> {
        // The allocators commit heap pages as allocations reach them; mapping the whole heap up front
        // would make every app pay for all of HEAP_SIZE in host memory.
        ListAllocator::init(core, HEAP_BASE, HEAP_SIZE / 2)?;
        BucketAllocator::init(core, HEAP_BASE + HEAP_SIZE / 2, HEAP_SIZE / 2)?;

        Ok(())
    }

    pub fn alloc(core: &mut ArmCore, size: u32) -> Result<u32> {
        if size > BUCKET_MAX as u32 {
            Self::alloc_list(core, size)
        } else {
            BucketAllocator::alloc(core, HEAP_BASE + HEAP_SIZE / 2, size)
        }
    }

    /// Allocate from the variable-size heap when differently sized records must share an address region.
    pub fn alloc_list(core: &mut ArmCore, size: u32) -> Result<u32> {
        ListAllocator::alloc(core, HEAP_BASE, HEAP_SIZE / 2, size)
    }

    pub fn free(core: &mut ArmCore, address: u32, size: u32) -> Result<()> {
        if (HEAP_BASE..HEAP_BASE + HEAP_SIZE / 2).contains(&address) {
            ListAllocator::free(core, address)
        } else {
            BucketAllocator::free(core, HEAP_BASE + HEAP_SIZE / 2, address, size)
        }
    }

    pub fn is_allocated(core: &ArmCore, address: u32, size: u32) -> Result<bool> {
        if (HEAP_BASE..HEAP_BASE + HEAP_SIZE / 2).contains(&address) {
            ListAllocator::is_allocated(core, HEAP_BASE, HEAP_SIZE / 2, address, size)
        } else {
            BucketAllocator::is_allocated(core, HEAP_BASE + HEAP_SIZE / 2, address, size)
        }
    }
}

#[cfg(test)]
mod tests {
    use wie_util::{Result, read_generic};

    use crate::{
        Allocator, ArmCore,
        core::{HEAP_BASE, HEAP_SIZE},
    };

    #[test]
    fn allocation_status_tracks_bucket_and_list_allocations() -> Result<()> {
        let mut core = ArmCore::new(wie_backend::Options::default())?;
        Allocator::init(&mut core)?;
        assert!(
            read_generic::<u32, _>(&core, HEAP_BASE + HEAP_SIZE / 4).is_err(),
            "untouched heap stays uncommitted"
        );

        let bucket = Allocator::alloc(&mut core, 12)?;
        let list = Allocator::alloc(&mut core, 1024)?;
        assert!(Allocator::is_allocated(&core, bucket, 12)?);
        assert!(Allocator::is_allocated(&core, list, 1024)?);
        assert!(!Allocator::is_allocated(&core, bucket + 4, 12)?);

        assert!(Allocator::free(&mut core, bucket + 4, 12).is_err());
        assert!(Allocator::free(&mut core, bucket, 32).is_err());
        assert!(Allocator::is_allocated(&core, bucket, 12)?);
        Allocator::free(&mut core, bucket, 12)?;
        assert!(Allocator::free(&mut core, bucket, 12).is_err());
        Allocator::free(&mut core, list, 1024)?;
        assert!(!Allocator::is_allocated(&core, bucket, 12)?);
        assert!(!Allocator::is_allocated(&core, list, 1024)?);

        Ok(())
    }
}
