use alloc::{vec, vec::Vec};
use core::mem::size_of;

use bytemuck::{Pod, Zeroable, bytes_of};

use wie_backend::RecordId;
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{ByteRead, ByteWrite, Result, read_generic, write_generic};

use crate::{Context, Method, Object, allocate, database::DatabaseName, sdk::SUCCESS};

const AEEDB_FT_NONE: u32 = 0;
const AEEDB_FT_WORD: u8 = 2;
const AEE_DB_EBADSTATE: u32 = 0x301;
const AEE_DB_ENULLREC: u32 = 0x302;

// AEEDBFileField
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FieldHeader {
    kind: u8,
    name: u8,
    length: u16,
}

// AEEDBField
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Field {
    header: FieldHeader,
    buffer: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DbRecord {
    base: Object,
    database: DatabaseName,
    id: RecordId,
    // Each field is a header followed by its data.
    fields: u32,
    size: u32,
    current_field: u32,
    next_field: u32,
}

impl DbRecord {
    fn set_fields(&mut self, core: &mut ArmCore, fields: &[u8]) -> Result<()> {
        self.size = fields.len() as u32;
        self.fields = Allocator::alloc(core, self.size)?;
        self.current_field = 0;
        self.next_field = 0;
        core.write_bytes(self.fields, fields)
    }
}

pub fn new(core: &mut ArmCore, vt: u32, database: DatabaseName, id: RecordId, fields: &[u8]) -> Result<u32> {
    let mut record = DbRecord {
        base: Object { vt, refs: 1 },
        database,
        id,
        ..DbRecord::zeroed()
    };
    record.set_fields(core, fields)?;
    allocate(core, record)
}

pub fn read_fields(core: &ArmCore, fields: u32, count: u32) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    for index in 0..count {
        let field: Field = read_generic(core, fields + index * size_of::<Field>() as u32)?;
        let mut data = vec![0; field.header.length as usize];
        core.read_bytes(field.buffer, &mut data)?;
        bytes.extend_from_slice(bytes_of(&field.header));
        bytes.extend(data);
    }
    Ok(bytes)
}

pub const METHODS: &[Method] = methods![
    add_ref,
    release,
    reset,
    update,
    remove,
    get_id,
    next_field,
    get_field,
    get_field_word,
    get_field_dword,
    get_field_string,
];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IDBRECORD_AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IDBRECORD_Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        let record: DbRecord = read_generic(core, this)?;
        Allocator::free(core, record.fields, record.size)?;
        Allocator::free(core, this, size_of::<DbRecord>() as u32)?;
    }
    Ok(refs)
}

async fn reset(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<()> {
    tracing::debug!("IDBRECORD_Reset({this:#x})");
    let mut record: DbRecord = read_generic(core, this)?;
    record.current_field = 0;
    record.next_field = 0;
    write_generic(core, this, record)
}

async fn update(core: &mut ArmCore, ctx: &mut Context, this: u32, fields: u32, count: u32) -> Result<u32> {
    tracing::debug!("IDBRECORD_Update({this:#x}, {fields:#x}, {count:#x})");
    let mut record: DbRecord = read_generic(core, this)?;
    let fields = read_fields(core, fields, count)?;
    record.database.open(&ctx.system).await?.set(record.id, &fields).await?;
    Allocator::free(core, record.fields, record.size)?;
    record.set_fields(core, &fields)?;
    write_generic(core, this, record)?;
    Ok(SUCCESS)
}

stub!(remove, "IDBRECORD_Remove", (this), AEE_DB_EBADSTATE);

stub!(get_id, "IDBRECORD_GetID", (this), AEE_DB_ENULLREC);

async fn next_field(core: &mut ArmCore, _: &mut Context, this: u32, name: u32, length: u32) -> Result<u32> {
    tracing::debug!("IDBRECORD_NextField({this:#x}, {name:#x}, {length:#x})");
    let mut record: DbRecord = read_generic(core, this)?;
    if record.next_field == record.size {
        return Ok(AEEDB_FT_NONE);
    }
    let header: FieldHeader = read_generic(core, record.fields + record.next_field)?;
    record.current_field = record.next_field;
    record.next_field += size_of::<FieldHeader>() as u32 + u32::from(header.length);
    write_generic(core, this, record)?;
    write_generic(core, name, header.name)?;
    write_generic(core, length, header.length)?;
    Ok(header.kind.into())
}

stub!(get_field, "IDBRECORD_GetField", (this, name, kind, length), 0);

async fn get_field_word(core: &mut ArmCore, _: &mut Context, this: u32, out: u32) -> Result<u32> {
    tracing::debug!("IDBRECORD_GetFieldWord({this:#x}, {out:#x})");
    let record: DbRecord = read_generic(core, this)?;
    let field = record.fields + record.current_field;
    let header: FieldHeader = read_generic(core, field)?;
    if header.kind != AEEDB_FT_WORD {
        return Ok(0);
    }
    let value: u16 = read_generic(core, field + size_of::<FieldHeader>() as u32)?;
    write_generic(core, out, value)?;
    Ok(1)
}

stub!(get_field_dword, "IDBRECORD_GetFieldDWord", (this, out), 0);

stub!(get_field_string, "IDBRECORD_GetFieldString", (this), 0);

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;
    use core::mem::size_of;

    use bytemuck::Zeroable;
    use futures::FutureExt;

    use test_utils::TestPlatform;
    use wie_backend::{DefaultTaskRunner, System};
    use wie_core_arm::{Allocator, ArmCore};
    use wie_util::{ByteWrite, Result, read_generic, write_generic};

    use crate::{Context, allocate, database::DatabaseName, sdk::SUCCESS};

    use super::{AEEDB_FT_NONE, AEEDB_FT_WORD, Field, FieldHeader, get_field_word, new, next_field, read_fields, reset, update};

    const AEEDB_FT_BINARY: u8 = 5;

    #[test]
    fn walks_and_updates_fields() -> Result<()> {
        let mut core = ArmCore::new(Default::default())?;
        Allocator::init(&mut core)?;
        let system = System::new(Box::new(TestPlatform::new()), "test-pid", "test-aid", DefaultTaskRunner);
        let mut ctx = Context { system, shell: 0 };
        let database = DatabaseName::zeroed();
        let repository = ctx.system.platform().database_repository();
        repository.create("", ctx.system.pid()).now_or_never().unwrap()?;

        let data = Allocator::alloc(&mut core, 8)?;
        core.write_bytes(data, &[1, 2, 3, 0, 0x34, 0x12])?;
        let binary = Field {
            header: FieldHeader {
                kind: AEEDB_FT_BINARY,
                name: 7,
                length: 3,
            },
            buffer: data,
        };
        let word = Field {
            header: FieldHeader {
                kind: AEEDB_FT_WORD,
                name: 20,
                length: 2,
            },
            buffer: data + 4,
        };
        let fields = allocate(&mut core, [binary, word])?;
        let stored = read_fields(&core, fields, 2)?;
        let record = new(&mut core, 0, database, 1, &stored)?;

        let header = allocate(&mut core, FieldHeader::zeroed())?;
        let (name, length) = (header + 1, header + 2);
        let value = allocate(&mut core, 0u16)?;
        let next = |core: &mut ArmCore, ctx: &mut Context| next_field(core, ctx, record, name, length).now_or_never().unwrap();

        assert_eq!(next(&mut core, &mut ctx)?, u32::from(AEEDB_FT_BINARY));
        assert_eq!(get_field_word(&mut core, &mut ctx, record, value).now_or_never().unwrap()?, 0);
        assert_eq!(next(&mut core, &mut ctx)?, u32::from(AEEDB_FT_WORD));
        assert_eq!(read_generic::<[u8; 4], _>(&core, header)?, [0, 20, 2, 0]);
        assert_eq!(get_field_word(&mut core, &mut ctx, record, value).now_or_never().unwrap()?, 1);
        assert_eq!(read_generic::<u16, _>(&core, value)?, 0x1234);
        assert_eq!(next(&mut core, &mut ctx)?, AEEDB_FT_NONE);

        reset(&mut core, &mut ctx, record).now_or_never().unwrap()?;
        assert_eq!(next(&mut core, &mut ctx)?, u32::from(AEEDB_FT_BINARY));

        write_generic(&mut core, data + 4, 0x5678u16)?;
        let word_field = fields + size_of::<Field>() as u32;
        assert_eq!(update(&mut core, &mut ctx, record, word_field, 1).now_or_never().unwrap()?, SUCCESS);
        assert_eq!(next(&mut core, &mut ctx)?, u32::from(AEEDB_FT_WORD));
        assert_eq!(get_field_word(&mut core, &mut ctx, record, value).now_or_never().unwrap()?, 1);
        assert_eq!(read_generic::<u16, _>(&core, value)?, 0x5678);

        let updated = read_fields(&core, word_field, 1)?;
        let store = database.open(&ctx.system).now_or_never().unwrap()?;
        assert_eq!(store.get(1).now_or_never().unwrap()?, Some(updated));
        Ok(())
    }
}
