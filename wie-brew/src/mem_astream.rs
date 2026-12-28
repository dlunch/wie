use alloc::vec;
use core::mem::size_of;

use bytemuck::{Pod, Zeroable};

use wie_core_arm::{Allocator, ArmCore};
use wie_util::{ByteRead, ByteWrite, Result, read_generic, write_generic};

use crate::{Context, Method, Object, allocate, helpers};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MemAStream {
    object: Object,
    buffer: u32,
    size: u32,
    position: u32,
}

pub fn new(core: &mut ArmCore, vt: u32) -> Result<u32> {
    allocate(
        core,
        MemAStream {
            object: Object { vt, refs: 1 },
            ..MemAStream::zeroed()
        },
    )
}

pub const METHODS: &[Method] = methods![add_ref, release, readable, read, cancel, set, set_ex];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IMEMASTREAM_AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, ctx: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IMEMASTREAM_Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        let stream: MemAStream = read_generic(core, this)?;
        helpers::free(core, ctx.shell, stream.buffer)?;
        Allocator::free(core, this, size_of::<MemAStream>() as u32)?;
    }
    Ok(refs)
}

stub!(readable, "IMEMASTREAM_Readable", (this, callback, user));

async fn read(core: &mut ArmCore, _: &mut Context, this: u32, data: u32, size: u32) -> Result<u32> {
    tracing::debug!("IMEMASTREAM_Read({this:#x}, {data:#x}, {size:#x})");
    let mut stream: MemAStream = read_generic(core, this)?;
    let length = stream.size.saturating_sub(stream.position).min(size);
    let mut bytes = vec![0; length as usize];
    core.read_bytes(stream.buffer + stream.position, &mut bytes)?;
    core.write_bytes(data, &bytes)?;
    stream.position += length;
    write_generic(core, this, stream)?;
    Ok(length)
}

stub!(cancel, "IMEMASTREAM_Cancel", (this, callback, user));

async fn set(core: &mut ArmCore, ctx: &mut Context, this: u32, buffer: u32, size: u32, offset: u32, system_memory: u32) -> Result<()> {
    tracing::debug!("IMEMASTREAM_Set({this:#x}, {buffer:#x}, {size:#x}, {offset:#x}, {system_memory:#x})");
    let mut stream: MemAStream = read_generic(core, this)?;
    if stream.buffer != 0 {
        helpers::free(core, ctx.shell, stream.buffer)?;
    }
    stream.buffer = buffer;
    stream.size = size;
    stream.position = offset;
    write_generic(core, this, stream)
}

stub!(set_ex, "IMEMASTREAM_SetEx", (this, buffer, size, offset, free_callback, user));

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use bytemuck::Zeroable;
    use futures::FutureExt;

    use test_utils::TestPlatform;
    use wie_backend::{DefaultTaskRunner, System};
    use wie_core_arm::{Allocator, ArmCore};
    use wie_util::{ByteRead, ByteWrite, Result, read_generic};

    use crate::{Context, allocate, helpers, shell::Shell};

    use super::{new, read, release, set};

    #[test]
    fn reads_from_offset_to_end_and_frees_buffer() -> Result<()> {
        let mut core = ArmCore::new(Default::default())?;
        Allocator::init(&mut core)?;
        let shell = allocate(&mut core, Shell::zeroed())?;
        let mut ctx = Context {
            system: System::new(Box::new(TestPlatform::new()), "", "", DefaultTaskRunner),
            shell,
        };
        let buffer = helpers::malloc(&mut core, shell, 8)?;
        core.write_bytes(buffer, b"headbody")?;
        let output = Allocator::alloc(&mut core, 8)?;
        let stream = new(&mut core, 0)?;
        set(&mut core, &mut ctx, stream, buffer, 8, 4, 0).now_or_never().unwrap()?;

        assert_eq!(read(&mut core, &mut ctx, stream, output, 3).now_or_never().unwrap()?, 3);
        assert_eq!(read(&mut core, &mut ctx, stream, output + 3, 5).now_or_never().unwrap()?, 1);
        assert_eq!(read(&mut core, &mut ctx, stream, output, 8).now_or_never().unwrap()?, 0);
        let mut data = [0; 4];
        core.read_bytes(output, &mut data)?;
        assert_eq!(&data, b"body");

        assert_eq!(release(&mut core, &mut ctx, stream).now_or_never().unwrap()?, 0);
        assert_eq!(read_generic::<Shell, _>(&core, shell)?.allocated_bytes, 0);
        Ok(())
    }
}
