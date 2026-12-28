use alloc::boxed::Box;
use core::mem::size_of;

use bytemuck::{Pod, Zeroable};

use wie_backend::{Database as RecordStore, RecordId, System};
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, read_generic, write_generic};

use crate::{
    Context, Method, Object, allocate, db_record,
    file::{AEE_MAX_FILE_NAME, path},
};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct DatabaseName([u8; AEE_MAX_FILE_NAME]);

impl DatabaseName {
    pub async fn open(&self, system: &System) -> Result<Box<dyn RecordStore>> {
        let end = self.0.iter().position(|&byte| byte == 0).unwrap_or(self.0.len());
        system.platform().database_repository().open(&path(&self.0[..end]), system.pid()).await
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Database {
    base: Object,
    record_vt: u32,
    last_record: RecordId,
    name: DatabaseName,
}

pub fn new(core: &mut ArmCore, vt: u32, record_vt: u32, name: &[u8]) -> Result<u32> {
    let mut database = Database {
        base: Object { vt, refs: 1 },
        record_vt,
        ..Database::zeroed()
    };
    database.name.0[..name.len()].copy_from_slice(name);
    allocate(core, database)
}

pub const METHODS: &[Method] = methods![
    add_ref,
    release,
    get_record_count,
    reset,
    get_next_record,
    get_record_by_id,
    create_record,
];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IDATABASE_AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IDATABASE_Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        Allocator::free(core, this, size_of::<Database>() as u32)?;
    }
    Ok(refs)
}

stub!(get_record_count, "IDATABASE_GetRecordCount", (this), 0);

async fn reset(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<()> {
    tracing::debug!("IDATABASE_Reset({this:#x})");
    let mut database: Database = read_generic(core, this)?;
    database.last_record = 0;
    write_generic(core, this, database)
}

async fn get_next_record(core: &mut ArmCore, ctx: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IDATABASE_GetNextRecord({this:#x})");
    let mut database: Database = read_generic(core, this)?;
    let store = database.name.open(&ctx.system).await?;
    let ids = store.get_record_ids().await?;
    let Some(id) = ids.into_iter().filter(|&id| id > database.last_record).min() else {
        return Ok(0);
    };
    let Some(fields) = store.get(id).await? else { return Ok(0) };
    database.last_record = id;
    write_generic(core, this, database)?;
    db_record::new(core, database.record_vt, database.name, id, &fields)
}

stub!(get_record_by_id, "IDATABASE_GetRecordByID", (this, id), 0);

async fn create_record(core: &mut ArmCore, ctx: &mut Context, this: u32, fields: u32, count: u32) -> Result<u32> {
    tracing::debug!("IDATABASE_CreateRecord({this:#x}, {fields:#x}, {count:#x})");
    let database: Database = read_generic(core, this)?;
    let fields = db_record::read_fields(core, fields, count)?;
    let id = database.name.open(&ctx.system).await?.add(&fields).await?;
    db_record::new(core, database.record_vt, database.name, id, &fields)
}
