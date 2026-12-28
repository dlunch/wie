use alloc::{string::String, vec, vec::Vec};
use core::mem::size_of;

use bytemuck::{Pod, Zeroable};
use wipi_types::wipic::WIPICError;

use wie_backend::{RecordId, normalize_guest_path};
use wie_util::{Result, read_generic, read_null_terminated_string_bytes, write_generic};

use crate::{WIPICContext, WIPICMethodResult};

const DATABASE_HANDLE_MAGIC: u32 = 0x44424844;

// Name bytes follow the fixed-size guest handle.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct DatabaseHandle {
    magic: u32,
    record_size: u32,
    name_length: u32,
}

struct Record {
    id: RecordId,
    data: Vec<u8>,
}

pub async fn open(context: &mut dyn WIPICContext, name: u32, record_size: i32, create: i32, mode: i32) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_dbOpenDataBase({name:#x}, {record_size}, {create}, {mode})");
    if !(1..=3).contains(&mode) || (create != 0 && record_size <= 0) {
        return Err(WIPICError::Invalid.into());
    }
    let Some(name) = read_name(context, name)? else {
        return Err(WIPICError::Invalid.into());
    };
    let system = context.system().clone();
    let exists = system.platform().database_repository().exists(&name, system.pid()).await?;
    if !exists {
        if create == 0 {
            return Err(WIPICError::NoSuchEntry.into());
        }
        system.platform().database_repository().create(&name, system.pid()).await?;
    }
    let mut database = system.platform().database_repository().open(&name, system.pid()).await?;
    let header = match database.get(0).await? {
        Some(header) => header,
        None if create != 0 => {
            let header = [record_size.to_le_bytes(), mode.to_le_bytes()].concat();
            database.set(0, &header).await?;
            header
        }
        None => return Err(WIPICError::Error.into()),
    };
    let Ok(header) = <[u8; 8]>::try_from(header.as_slice()) else {
        return Err(WIPICError::Error.into());
    };
    let record_size = i32::from_le_bytes(header[..4].try_into().unwrap());
    if record_size <= 0 {
        return Err(WIPICError::Error.into());
    }
    let handle = DatabaseHandle {
        magic: DATABASE_HANDLE_MAGIC,
        record_size: record_size as u32,
        name_length: name.len() as u32,
    };
    let address = context.alloc_raw(size_of::<DatabaseHandle>() as u32 + handle.name_length)?;
    write_generic(context, address, handle)?;
    context.write_bytes(address + size_of::<DatabaseHandle>() as u32, name.as_bytes())?;
    Ok(address as i32)
}

pub async fn close(context: &mut dyn WIPICContext, db_id: i32) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_dbCloseDataBase({db_id:#x})");
    let Some((handle, _)) = load_handle(context, db_id)? else {
        return Err(WIPICError::BadFileDescriptor.into());
    };
    write_generic(context, db_id as u32, 0u32)?;
    context.free_raw(db_id as u32, size_of::<DatabaseHandle>() as u32 + handle.name_length)?;
    Ok(0)
}

pub async fn delete(context: &mut dyn WIPICContext, name: u32, mode: i32) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_dbDeleteDataBase({name:#x}, {mode})");
    if !(1..=3).contains(&mode) {
        return Err(WIPICError::Invalid.into());
    }
    let Some(name) = read_name(context, name)? else {
        return Err(WIPICError::Invalid.into());
    };
    let system = context.system();
    if !system.platform().database_repository().exists(&name, system.pid()).await? {
        return Err(WIPICError::NoSuchEntry.into());
    }
    if !system.platform().database_repository().delete(&name, system.pid()).await? {
        return Err(WIPICError::Error.into());
    }
    Ok(0)
}

pub async fn insert_record(context: &mut dyn WIPICContext, db_id: i32, buffer: u32, length: i32) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_dbInsertRecord({db_id:#x}, {buffer:#x}, {length})");
    let Some((handle, name)) = load_handle(context, db_id)? else {
        return Err(WIPICError::BadFileDescriptor.into());
    };
    if buffer == 0 || length <= 0 {
        return Err(WIPICError::Invalid.into());
    }
    if length as u32 > handle.record_size {
        return Err(WIPICError::DataTooBig.into());
    }
    let mut bytes = vec![0; handle.record_size as usize];
    context.read_bytes(buffer, &mut bytes[..length as usize])?;
    let system = context.system();
    let mut database = system.platform().database_repository().open(&name, system.pid()).await?;
    let mut ids = database.get_record_ids().await?;
    ids.sort_unstable();
    let mut id = 1;
    for existing in ids {
        if existing == id {
            id += 1;
        }
    }
    database.set(id, &bytes).await?;
    Ok(id as i32)
}

pub async fn select_record(context: &mut dyn WIPICContext, db_id: i32, record_id: i32, buffer: u32, length: i32) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_dbSelectRecord({db_id:#x}, {record_id}, {buffer:#x}, {length})");
    let Some((handle, name)) = load_handle(context, db_id)? else {
        return Err(WIPICError::BadFileDescriptor.into());
    };
    if buffer == 0 || length <= 0 {
        return Err(WIPICError::Invalid.into());
    }
    if (length as u32) < handle.record_size {
        return Err(WIPICError::InsufficientBufferSize.into());
    }
    if record_id <= 0 {
        return Err(WIPICError::BadRecordId.into());
    }
    let system = context.system();
    let database = system.platform().database_repository().open(&name, system.pid()).await?;
    let bytes = database.get(record_id as u32).await?.ok_or(WIPICError::BadRecordId)?;
    context.write_bytes(buffer, &bytes)?;
    Ok(0)
}

pub async fn update_record(context: &mut dyn WIPICContext, db_id: i32, record_id: i32, buffer: u32, length: i32) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_dbUpdateRecord({db_id:#x}, {record_id}, {buffer:#x}, {length})");
    let Some((handle, name)) = load_handle(context, db_id)? else {
        return Err(WIPICError::BadFileDescriptor.into());
    };
    if buffer == 0 || length <= 0 {
        return Err(WIPICError::Invalid.into());
    }
    if length as u32 > handle.record_size {
        return Err(WIPICError::DataTooBig.into());
    }
    if record_id <= 0 {
        return Err(WIPICError::BadRecordId.into());
    }
    let system = context.system().clone();
    let mut database = system.platform().database_repository().open(&name, system.pid()).await?;
    let mut bytes = database.get(record_id as u32).await?.ok_or(WIPICError::BadRecordId)?;
    context.read_bytes(buffer, &mut bytes[..length as usize])?;
    database.set(record_id as u32, &bytes).await?;
    Ok(0)
}

pub async fn delete_record(context: &mut dyn WIPICContext, db_id: i32, record_id: i32) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_dbDeleteRecord({db_id:#x}, {record_id})");
    let Some((_, name)) = load_handle(context, db_id)? else {
        return Err(WIPICError::BadFileDescriptor.into());
    };
    if record_id <= 0 {
        return Err(WIPICError::BadRecordId.into());
    }
    let system = context.system();
    let mut database = system.platform().database_repository().open(&name, system.pid()).await?;
    if database.get(record_id as u32).await?.is_none() {
        return Err(WIPICError::BadRecordId.into());
    }
    if !database.delete(record_id as u32).await? {
        return Err(WIPICError::Error.into());
    }
    Ok(0)
}

pub async fn list_records(context: &mut dyn WIPICContext, db_id: i32, buffer: u32, length: i32) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_dbListRecords({db_id:#x}, {buffer:#x}, {length})");
    let Some((_, name)) = load_handle(context, db_id)? else {
        return Err(WIPICError::BadFileDescriptor.into());
    };
    if buffer == 0 || length <= 0 {
        return Err(WIPICError::Invalid.into());
    }
    let system = context.system();
    let database = system.platform().database_repository().open(&name, system.pid()).await?;
    let mut ids = database.get_record_ids().await?;
    ids.retain(|id| *id != 0);
    if (length as usize) < ids.len() {
        return Err(WIPICError::InsufficientBufferSize.into());
    }
    ids.sort_unstable();
    for (index, id) in ids.iter().enumerate() {
        write_generic(context, buffer + (index * size_of::<u32>()) as u32, *id)?;
    }
    Ok(ids.len() as i32)
}

pub async fn sort_records(context: &mut dyn WIPICContext, db_id: i32, buffer: u32, length: i32, compare: u32, filter: u32) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_dbSortRecords({db_id:#x}, {buffer:#x}, {length}, {compare:#x}, {filter:#x})");
    let Some((handle, name)) = load_handle(context, db_id)? else {
        return Err(WIPICError::BadFileDescriptor.into());
    };
    if buffer == 0 || length <= 0 {
        return Err(WIPICError::Invalid.into());
    }
    let system = context.system().clone();
    let database = system.platform().database_repository().open(&name, system.pid()).await?;
    let mut ids = database.get_record_ids().await?;
    ids.retain(|id| *id != 0);
    ids.sort_unstable();
    let mut records = Vec::with_capacity(ids.len());
    for id in ids {
        let data = database.get(id).await?.ok_or(WIPICError::Error)?;
        records.push(Record { id, data });
    }

    let record_address = context.alloc_raw(handle.record_size)?;
    let previous_address = context.alloc_raw(handle.record_size)?;
    let mut sorted: Vec<Record> = Vec::with_capacity(records.len());
    for record in records {
        context.write_bytes(record_address, &record.data)?;
        if filter != 0 && context.call_function(filter, &[record_address]).await? == 0 {
            continue;
        }
        let mut position = sorted.len();
        while position > 0 {
            let previous = &sorted[position - 1];
            let precedes = if compare == 0 {
                record.data < previous.data
            } else {
                context.write_bytes(previous_address, &previous.data)?;
                // Unlike a qsort comparator, a positive result places the first record before the second.
                context.call_function(compare, &[record_address, previous_address]).await? as i32 > 0
            };
            if !precedes {
                break;
            }
            position -= 1;
        }
        sorted.insert(position, record);
    }
    context.free_raw(previous_address, handle.record_size)?;
    context.free_raw(record_address, handle.record_size)?;

    if (length as usize) < sorted.len() {
        return Err(WIPICError::InsufficientBufferSize.into());
    }
    for (index, record) in sorted.iter().enumerate() {
        write_generic(context, buffer + (index * size_of::<u32>()) as u32, record.id)?;
    }
    Ok(sorted.len() as i32)
}

pub async fn get_access_mode(context: &mut dyn WIPICContext, name: u32) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_dbGetAccessMode({name:#x})");
    let Some(name) = read_name(context, name)? else {
        return Err(WIPICError::Invalid.into());
    };
    let system = context.system();
    if !system.platform().database_repository().exists(&name, system.pid()).await? {
        return Err(WIPICError::NoSuchEntry.into());
    }
    let database = system.platform().database_repository().open(&name, system.pid()).await?;
    let header = database.get(0).await?.ok_or(WIPICError::Error)?;
    let Ok(header) = <[u8; 8]>::try_from(header.as_slice()) else {
        return Err(WIPICError::Error.into());
    };
    Ok(i32::from_le_bytes(header[4..].try_into().unwrap()))
}

pub async fn get_number_of_records(context: &mut dyn WIPICContext, db_id: i32) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_dbGetNumberOfRecords({db_id:#x})");
    let Some((_, name)) = load_handle(context, db_id)? else {
        return Err(WIPICError::BadFileDescriptor.into());
    };
    let system = context.system();
    let database = system.platform().database_repository().open(&name, system.pid()).await?;
    let ids = database.get_record_ids().await?;
    Ok(ids.into_iter().filter(|id| *id != 0).count() as i32)
}

pub async fn get_record_size(context: &mut dyn WIPICContext, db_id: i32) -> WIPICMethodResult<i32> {
    tracing::debug!("MC_dbGetRecordSize({db_id:#x})");
    let (handle, _) = load_handle(context, db_id)?.ok_or(WIPICError::BadFileDescriptor)?;
    Ok(handle.record_size as i32)
}

fn read_name(context: &dyn WIPICContext, address: u32) -> Result<Option<String>> {
    if address == 0 {
        return Ok(None);
    }
    let Ok(name) = String::from_utf8(read_null_terminated_string_bytes(context, address)?) else {
        return Ok(None);
    };
    Ok(normalize_guest_path(&name))
}

fn load_handle(context: &dyn WIPICContext, db_id: i32) -> Result<Option<(DatabaseHandle, String)>> {
    let Ok(handle) = read_generic::<DatabaseHandle, _>(context, db_id as u32) else {
        return Ok(None);
    };
    if handle.magic != DATABASE_HANDLE_MAGIC {
        return Ok(None);
    }
    let mut bytes = vec![0; handle.name_length as usize];
    context.read_bytes(db_id as u32 + size_of::<DatabaseHandle>() as u32, &mut bytes)?;
    Ok(Some((handle, String::from_utf8_lossy(&bytes).into_owned())))
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use test_utils::TestPlatform;
    use wipi_types::wipic::WIPICError;

    use wie_backend::{DefaultTaskRunner, System};
    use wie_util::{ByteRead, ByteWrite, Result, read_generic};

    use crate::{
        MethodImpl, WIPICContext, WIPICMethodResult,
        test_context::{TestContext, guest_result},
    };

    use super::{
        close, delete, delete_record, get_access_mode, get_number_of_records, get_record_size, insert_record, list_records, open, select_record,
        sort_records, update_record,
    };

    #[futures_test::test]
    async fn fixed_records_persist_size_and_support_crud() -> Result<()> {
        let system = System::new(Box::new(TestPlatform::new()), "test-pid", "same-aid", DefaultTaskRunner);
        let mut context = TestContext::with_system(system.clone());
        context.write_bytes(0x1000, b"/ga/tm\0")?;
        context.write_bytes(0x2000, &[1, 2, 3, 4])?;
        assert_eq!(guest_result(open(&mut context, 0x1000, 0, 0, 1).await), Err(WIPICError::NoSuchEntry));
        assert_eq!(guest_result(open(&mut context, 0x1000, 0, 1, 1).await), Err(WIPICError::Invalid));
        assert_eq!(guest_result(open(&mut context, 0x1000, 4, 1, 0).await), Err(WIPICError::Invalid));
        assert_eq!(guest_result(open(&mut context, 0, 4, 1, 1).await), Err(WIPICError::Invalid));
        let first = guest_result(open(&mut context, 0x1000, 4, 1, 1).await).unwrap();
        assert!(first > 0);
        assert_eq!(guest_result(get_number_of_records(&mut context, first).await), Ok(0));
        assert_eq!(guest_result(get_access_mode(&mut context, 0x1000).await), Ok(1));
        assert_eq!(guest_result(get_record_size(&mut context, first).await), Ok(4));
        assert_eq!(
            guest_result(insert_record(&mut context, first, 0x2000, 5).await),
            Err(WIPICError::DataTooBig)
        );
        assert_eq!(guest_result(insert_record(&mut context, first, 0, 2).await), Err(WIPICError::Invalid));
        let id = guest_result(insert_record(&mut context, first, 0x2000, 2).await).unwrap();
        assert!(id > 0);
        assert_eq!(
            guest_result(select_record(&mut context, first, id, 0x2100, 3).await),
            Err(WIPICError::InsufficientBufferSize)
        );
        assert_eq!(
            guest_result(select_record(&mut context, first, 0, 0x2100, 4).await),
            Err(WIPICError::BadRecordId)
        );
        assert_eq!(guest_result(select_record(&mut context, first, id, 0x2100, 4).await), Ok(0));
        let mut bytes = [0; 4];
        context.read_bytes(0x2100, &mut bytes)?;
        assert_eq!(bytes, [1, 2, 0, 0]);
        context.write_bytes(0x2000, &[9])?;
        assert_eq!(guest_result(update_record(&mut context, first, id, 0x2000, 1).await), Ok(0));
        assert_eq!(guest_result(get_number_of_records(&mut context, first).await), Ok(1));
        assert_eq!(guest_result(list_records(&mut context, first, 0x2200, 1).await), Ok(1));
        assert_eq!(read_generic::<u32, _>(&context, 0x2200)?, id as u32);
        let second = guest_result(open(&mut context, 0x1000, 99, 1, 1).await).unwrap();
        assert_eq!(guest_result(get_record_size(&mut context, second).await), Ok(4));
        assert_eq!(guest_result(close(&mut context, first).await), Ok(0));
        assert_eq!(guest_result(close(&mut context, first).await), Err(WIPICError::BadFileDescriptor));
        assert_eq!(
            guest_result(get_record_size(&mut context, first).await),
            Err(WIPICError::BadFileDescriptor)
        );
        assert_eq!(guest_result(close(&mut context, second).await), Ok(0));

        let repository = system.platform().database_repository();
        assert!(repository.exists("ga/tm", "test-pid").await?);
        assert!(!repository.exists("ga/tm", "same-aid").await?);
        assert!(!repository.exists("ga/tm", "other-pid").await?);
        let mut context = TestContext::with_system(system);
        context.write_bytes(0x1000, b"ga/tm\0")?;
        let reopened = guest_result(open(&mut context, 0x1000, 0, 0, 1).await).unwrap();
        assert_eq!(guest_result(get_record_size(&mut context, reopened).await), Ok(4));
        assert_eq!(guest_result(select_record(&mut context, reopened, id, 0x2100, 4).await), Ok(0));
        context.read_bytes(0x2100, &mut bytes)?;
        assert_eq!(bytes, [9, 2, 0, 0]);
        context.write_bytes(0x2000, &[4, 3, 2, 1])?;
        let next_id = guest_result(insert_record(&mut context, reopened, 0x2000, 4).await).unwrap();
        assert_ne!(next_id, id);
        assert_eq!(
            guest_result(list_records(&mut context, reopened, 0x2200, 1).await),
            Err(WIPICError::InsufficientBufferSize)
        );
        assert_eq!(guest_result(list_records(&mut context, reopened, 0x2200, 2).await), Ok(2));
        assert_eq!(read_generic::<[u32; 2], _>(&context, 0x2200)?, [id as u32, next_id as u32]);
        assert_eq!(guest_result(delete_record(&mut context, reopened, id).await), Ok(0));
        assert_eq!(
            guest_result(delete_record(&mut context, reopened, id).await),
            Err(WIPICError::BadRecordId)
        );
        assert_eq!(guest_result(insert_record(&mut context, reopened, 0x2000, 4).await), Ok(id));
        assert_eq!(guest_result(get_number_of_records(&mut context, reopened).await), Ok(2));
        assert_eq!(guest_result(select_record(&mut context, reopened, next_id, 0x2100, 4).await), Ok(0));
        context.read_bytes(0x2100, &mut bytes)?;
        assert_eq!(bytes, [4, 3, 2, 1]);
        assert_eq!(guest_result(delete_record(&mut context, reopened, next_id).await), Ok(0));
        assert_eq!(guest_result(delete_record(&mut context, reopened, id).await), Ok(0));
        assert_eq!(guest_result(get_number_of_records(&mut context, reopened).await), Ok(0));
        assert_eq!(guest_result(close(&mut context, reopened).await), Ok(0));
        assert_eq!(guest_result(delete(&mut context, 0x1000, 1).await), Ok(0));
        assert_eq!(guest_result(open(&mut context, 0x1000, 4, 0, 1).await), Err(WIPICError::NoSuchEntry));
        let shared = guest_result(open(&mut context, 0x1000, 4, 1, 2).await).unwrap();
        assert_eq!(guest_result(get_access_mode(&mut context, 0x1000).await), Ok(2));
        assert_eq!(guest_result(delete(&mut context, 0x1000, 2).await), Ok(0));
        assert_eq!(guest_result(insert_record(&mut context, shared, 0x2000, 4).await), Err(WIPICError::Error));
        assert_eq!(guest_result(close(&mut context, shared).await), Ok(0));
        Ok(())
    }

    #[futures_test::test]
    async fn records_sort_by_bytes_or_by_guest_compare_and_filter() -> Result<()> {
        async fn descending(context: &mut dyn WIPICContext, first: u32, second: u32) -> WIPICMethodResult<i32> {
            let first: [u8; 2] = read_generic(context, first)?;
            let second: [u8; 2] = read_generic(context, second)?;
            Ok(if first > second { 1 } else { -1 })
        }
        async fn starts_with_0x11(context: &mut dyn WIPICContext, record: u32) -> WIPICMethodResult<i32> {
            let record: [u8; 2] = read_generic(context, record)?;
            Ok((record[0] == 0x11) as i32)
        }

        let system = System::new(Box::new(TestPlatform::new()), "test-pid", "test-aid", DefaultTaskRunner);
        let mut context = TestContext::with_system(system);
        context.functions.push((0x3000, descending.into_body().into()));
        context.functions.push((0x3100, starts_with_0x11.into_body().into()));
        context.write_bytes(0x1000, b"db\0")?;
        let db = guest_result(open(&mut context, 0x1000, 2, 1, 1).await).unwrap();
        for record in [[0x33, 0x22], [0x11, 0x22], [0x22, 0xff], [0x11, 0xff]] {
            context.write_bytes(0x2000, &record)?;
            guest_result(insert_record(&mut context, db, 0x2000, 2).await).unwrap();
        }

        assert_eq!(guest_result(sort_records(&mut context, db, 0x2200, 4, 0, 0).await), Ok(4));
        assert_eq!(read_generic::<[u32; 4], _>(&context, 0x2200)?, [2, 4, 3, 1]);
        assert_eq!(guest_result(sort_records(&mut context, db, 0x2200, 4, 0x3000, 0).await), Ok(4));
        assert_eq!(read_generic::<[u32; 4], _>(&context, 0x2200)?, [1, 3, 4, 2]);
        assert_eq!(guest_result(sort_records(&mut context, db, 0x2200, 2, 0, 0x3100).await), Ok(2));
        assert_eq!(read_generic::<[u32; 2], _>(&context, 0x2200)?, [2, 4]);
        assert_eq!(
            guest_result(sort_records(&mut context, db, 0x2200, 3, 0, 0).await),
            Err(WIPICError::InsufficientBufferSize)
        );
        Ok(())
    }
}
