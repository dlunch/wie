use alloc::{borrow::ToOwned, boxed::Box, string::ToString, vec::Vec};

use bytemuck::cast_vec;
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_backend::Database;
use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::rms::{RecordComparator, RecordEnumeration, RecordFilter};

// class javax.microedition.rms.RecordStore
#[java_class(name = "javax/microedition/rms/RecordStore", public)]
pub struct RecordStore {
    #[field(private)]
    dbName: ClassInstanceRef<String>,
}

#[java_methods]
impl RecordStore {
    #[method(constructor, private)]
    async fn init(jvm: &Jvm, _context: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, db_name: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.rms.RecordStore::<init>({this:?}, {db_name:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;

        jvm.put_field(&mut this, "javax/microedition/rms/RecordStore", "dbName", "Ljava/lang/String;", db_name)
            .await?;

        Ok(())
    }

    #[method(public)]
    async fn add_record(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        data: ClassInstanceRef<Array<i8>>,
        offset: i32,
        length: i32,
    ) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.rms.RecordStore::addRecord({this:?}, {data:?}, {offset}, {length})");

        let mut database = Self::get_database(jvm, context, &this).await?;

        let data: Vec<i8> = if data.is_null() {
            if length != 0 {
                return Err(jvm.exception("java/lang/NullPointerException", "Record data is null").await);
            }
            Vec::new()
        } else {
            jvm.load_array(&data, offset as _, length as _).await?
        };

        match database.add(&cast_vec(data)).await {
            Ok(id) => Ok(id as _),
            Err(error) => Err(jvm.exception("javax/microedition/rms/RecordStoreException", &error.to_string()).await),
        }
    }

    #[method(public)]
    async fn delete_record(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, record_id: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.rms.RecordStore::deleteRecord({this:?}, {record_id})");

        let mut database = Self::get_database(jvm, context, &this).await?;
        match database.delete(record_id as _).await {
            Ok(true) => Ok(()),
            Ok(false) => Err(jvm.exception("javax/microedition/rms/InvalidRecordIDException", "Record not found").await),
            Err(error) => Err(jvm.exception("javax/microedition/rms/RecordStoreException", &error.to_string()).await),
        }
    }

    #[method(public)]
    async fn get_size_available(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::warn!("stub javax.microedition.rms.RecordStore::getSizeAvailable({this:?})");

        Ok(1000000 as _)
    }

    #[method(public)]
    async fn get_name(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<String>> {
        tracing::debug!("javax.microedition.rms.RecordStore::getName({this:?})");

        jvm.get_field(&this, "javax/microedition/rms/RecordStore", "dbName", "Ljava/lang/String;")
            .await
    }

    #[method(public)]
    async fn get_size(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.rms.RecordStore::getSize({this:?})");

        let database = Self::get_database(jvm, context, &this).await?;

        let record_ids = match database.get_record_ids().await {
            Ok(record_ids) => record_ids,
            Err(error) => return Err(jvm.exception("javax/microedition/rms/RecordStoreException", &error.to_string()).await),
        };
        let mut size = 0;
        for record_id in record_ids {
            match database.get(record_id).await {
                Ok(Some(data)) => size += data.len(),
                Ok(None) => {}
                Err(error) => return Err(jvm.exception("javax/microedition/rms/RecordStoreException", &error.to_string()).await),
            }
        }

        Ok(size as _)
    }

    #[method(public)]
    async fn get_last_modified(_jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i64> {
        tracing::warn!("stub javax.microedition.rms.RecordStore::getLastModified({this:?})");

        Ok(context.system().platform().now().raw() as _)
    }

    #[method(name = "getNextRecordID", public)]
    async fn get_next_record_id(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.rms.RecordStore::getNextRecordID({this:?})");

        let database = Self::get_database(jvm, context, &this).await?;

        match database.next_id().await {
            Ok(next_id) => Ok(next_id as _),
            Err(error) => Err(jvm.exception("javax/microedition/rms/RecordStoreException", &error.to_string()).await),
        }
    }

    #[method(public)]
    async fn get_record(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        record_id: i32,
    ) -> JvmResult<ClassInstanceRef<Array<i8>>> {
        tracing::debug!("javax.microedition.rms.RecordStore::getRecord({this:?}, {record_id})");

        let database = Self::get_database(jvm, context, &this).await?;

        let data = match database.get(record_id as _).await {
            Ok(Some(data)) => data,
            Ok(None) => return Err(jvm.exception("javax/microedition/rms/InvalidRecordIDException", "Record not found").await),
            Err(error) => return Err(jvm.exception("javax/microedition/rms/RecordStoreException", &error.to_string()).await),
        };
        if data.is_empty() {
            return Ok(None.into());
        }

        let mut array = jvm.instantiate_array("B", data.len() as _).await?;
        jvm.store_array(&mut array, 0, cast_vec::<u8, i8>(data)).await?;

        Ok(array.into())
    }

    #[method(name = "getRecord", public)]
    async fn get_record_array(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        record_id: i32,
        mut buffer: ClassInstanceRef<Array<i8>>,
        offset: i32,
    ) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.rms.RecordStore::getRecord({this:?}, {record_id}, {buffer:?}, {offset})");

        let database = Self::get_database(jvm, context, &this).await?;

        let data = match database.get(record_id as _).await {
            Ok(Some(data)) => data,
            Ok(None) => return Err(jvm.exception("javax/microedition/rms/InvalidRecordIDException", "Record not found").await),
            Err(error) => return Err(jvm.exception("javax/microedition/rms/RecordStoreException", &error.to_string()).await),
        };
        let data_length = data.len();
        jvm.store_array(&mut buffer, offset as _, cast_vec::<u8, i8>(data)).await?;

        Ok(data_length as _)
    }

    #[method(public)]
    async fn get_record_size(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, record_id: i32) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.rms.RecordStore::getRecordSize({this:?}, {record_id})");

        let database = Self::get_database(jvm, context, &this).await?;

        let data = match database.get(record_id as _).await {
            Ok(Some(data)) => data,
            Ok(None) => return Err(jvm.exception("javax/microedition/rms/InvalidRecordIDException", "Record not found").await),
            Err(error) => return Err(jvm.exception("javax/microedition/rms/RecordStoreException", &error.to_string()).await),
        };

        Ok(data.len() as _)
    }

    #[method(public)]
    async fn set_record(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        record_id: i32,
        data: ClassInstanceRef<Array<i8>>,
        offset: i32,
        length: i32,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.rms.RecordStore::setRecord({this:?}, {record_id}, {data:?}, {offset}, {length})");

        let data: Vec<i8> = if data.is_null() {
            if length != 0 {
                return Err(jvm.exception("java/lang/NullPointerException", "Record data is null").await);
            }
            Vec::new()
        } else {
            jvm.load_array(&data, offset as _, length as _).await?
        };

        let mut database = Self::get_database(jvm, context, &this).await?;
        match database.set(record_id as _, &cast_vec(data)).await {
            Ok(()) => Ok(()),
            Err(error) => Err(jvm.exception("javax/microedition/rms/RecordStoreException", &error.to_string()).await),
        }
    }

    #[method(public)]
    async fn get_num_records(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.rms.RecordStore::getNumRecords({this:?})");

        let database = Self::get_database(jvm, context, &this).await?;

        match database.get_record_ids().await {
            Ok(record_ids) => Ok(record_ids.len() as _),
            Err(error) => Err(jvm.exception("javax/microedition/rms/RecordStoreException", &error.to_string()).await),
        }
    }

    #[method(public)]
    async fn enumerate_records(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        filter: ClassInstanceRef<RecordFilter>,
        comparator: ClassInstanceRef<RecordComparator>,
        keep_updated: bool,
    ) -> JvmResult<ClassInstanceRef<RecordEnumeration>> {
        tracing::debug!("javax.microedition.rms.RecordStore::enumerateRecords({this:?}, {filter:?}, {comparator:?}, {keep_updated})");
        Ok(jvm
            .new_class(
                "net/wie/RecordEnumeration",
                "(Ljavax/microedition/rms/RecordStore;Ljavax/microedition/rms/RecordFilter;Ljavax/microedition/rms/RecordComparator;Z)V",
                (this, filter, comparator, keep_updated),
            )
            .await?
            .into())
    }

    #[method(public)]
    async fn close_record_store(_jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::warn!("stub javax.microedition.rms.RecordStore::closeRecordStore({this:?})");

        Ok(())
    }

    #[method(public, static)]
    async fn open_record_store(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        name: ClassInstanceRef<String>,
        create: bool,
    ) -> JvmResult<ClassInstanceRef<Self>> {
        tracing::debug!("javax.microedition.rms.RecordStore::openRecordStore({name:?}, {create:?})");

        let db_name = JavaLangString::to_rust_string(jvm, &name).await?;
        let system = context.system();
        let pid = system.pid().to_owned();
        let repository = system.platform().database_repository();
        if create {
            if let Err(error) = repository.create(&db_name, &pid).await {
                return Err(jvm.exception("javax/microedition/rms/RecordStoreException", &error.to_string()).await);
            }
        } else {
            match repository.exists(&db_name, &pid).await {
                Ok(true) => {}
                Ok(false) => {
                    return Err(jvm
                        .exception("javax/microedition/rms/RecordStoreNotFoundException", "Record store not found")
                        .await);
                }
                Err(error) => return Err(jvm.exception("javax/microedition/rms/RecordStoreException", &error.to_string()).await),
            }
        }

        let store = jvm
            .new_class("javax/microedition/rms/RecordStore", "(Ljava/lang/String;)V", (name,))
            .await?;

        Ok(store.into())
    }

    #[method(public, static)]
    async fn delete_record_store(_jvm: &Jvm, _context: &mut WieJvmContext, name: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::warn!("stub javax.microedition.rms.RecordStore::deleteRecordStore({name:?})");

        Ok(())
    }

    #[method(public, static)]
    async fn list_record_stores(jvm: &Jvm, _context: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Array<String>>> {
        tracing::warn!("stub javax.microedition.rms.RecordStore::listRecordStores()");

        let result = jvm.instantiate_array("Ljava/lang/String;", 0).await?;

        Ok(result.into())
    }

    pub async fn get_database(jvm: &Jvm, context: &mut WieJvmContext, this: &ClassInstanceRef<Self>) -> JvmResult<Box<dyn Database>> {
        let db_name: ClassInstanceRef<String> = jvm
            .get_field(this, "javax/microedition/rms/RecordStore", "dbName", "Ljava/lang/String;")
            .await?;
        let db_name_str = JavaLangString::to_rust_string(jvm, &db_name).await?;

        let system = context.system();
        let pid = system.pid().to_owned();

        match system.platform().database_repository().open(&db_name_str, &pid).await {
            Ok(database) => Ok(database),
            Err(error) => Err(jvm.exception("javax/microedition/rms/RecordStoreException", &error.to_string()).await),
        }
    }
}

#[cfg(test)]
mod test {
    use alloc::boxed::Box;

    use jvm::{Array, ClassInstanceRef, JavaError, Result as JvmResult, runtime::JavaLangString};
    use rustjava_runtime::classes::java::lang::String;
    use test_utils::run_jvm_test;
    use wie_util::Result;

    use crate::get_protos;

    use super::{RecordComparator, RecordEnumeration, RecordFilter, RecordStore};

    #[test]
    fn empty_records_can_be_updated_and_deleted() -> Result<()> {
        run_jvm_test(Box::new([get_protos().into()]), |jvm| async move {
            let name: ClassInstanceRef<String> = JavaLangString::from_rust_string(&jvm, "delete-record").await?.into();
            let store: ClassInstanceRef<RecordStore> = jvm
                .invoke_static(
                    "javax/microedition/rms/RecordStore",
                    "openRecordStore",
                    "(Ljava/lang/String;Z)Ljavax/microedition/rms/RecordStore;",
                    (name, true),
                )
                .await?;

            let record_id: i32 = jvm
                .invoke_virtual(
                    &store,
                    "javax/microedition/rms/RecordStore",
                    "addRecord",
                    "([BII)I",
                    (ClassInstanceRef::<Array<i8>>::from(None), 0, 0),
                )
                .await?;
            assert_eq!(record_id, 1);
            let empty: ClassInstanceRef<Array<i8>> = jvm
                .invoke_virtual(&store, "javax/microedition/rms/RecordStore", "getRecord", "(I)[B", (record_id,))
                .await?;
            assert!(empty.is_null());

            let mut data = jvm.instantiate_array("B", 2).await?;
            jvm.store_array(&mut data, 0, [1i8, 2]).await?;
            let _: () = jvm
                .invoke_virtual(
                    &store,
                    "javax/microedition/rms/RecordStore",
                    "setRecord",
                    "(I[BII)V",
                    (record_id, data, 0, 2),
                )
                .await?;
            let loaded: ClassInstanceRef<Array<i8>> = jvm
                .invoke_virtual(&store, "javax/microedition/rms/RecordStore", "getRecord", "(I)[B", (record_id,))
                .await?;
            assert_eq!(jvm.load_array::<i8>(&loaded, 0, 2).await?, [1, 2]);
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&store, "javax/microedition/rms/RecordStore", "getSize", "()I", ())
                    .await?,
                2
            );
            let store_name: ClassInstanceRef<String> = jvm
                .invoke_virtual(&store, "javax/microedition/rms/RecordStore", "getName", "()Ljava/lang/String;", ())
                .await?;
            assert_eq!(JavaLangString::to_rust_string(&jvm, &store_name).await?, "delete-record");

            let _: () = jvm
                .invoke_virtual(
                    &store,
                    "javax/microedition/rms/RecordStore",
                    "setRecord",
                    "(I[BII)V",
                    (record_id, ClassInstanceRef::<Array<i8>>::from(None), 0, 0),
                )
                .await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&store, "javax/microedition/rms/RecordStore", "getRecordSize", "(I)I", (record_id,))
                    .await?,
                0
            );

            let count: i32 = jvm
                .invoke_virtual(&store, "javax/microedition/rms/RecordStore", "getNumRecords", "()I", ())
                .await?;
            assert_eq!(count, 1);

            let snapshot: ClassInstanceRef<RecordEnumeration> = jvm
                .invoke_virtual(
                    &store,
                    "javax/microedition/rms/RecordStore",
                    "enumerateRecords",
                    "(Ljavax/microedition/rms/RecordFilter;Ljavax/microedition/rms/RecordComparator;Z)Ljavax/microedition/rms/RecordEnumeration;",
                    (
                        ClassInstanceRef::<RecordFilter>::from(None),
                        ClassInstanceRef::<RecordComparator>::from(None),
                        false,
                    ),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&store, "javax/microedition/rms/RecordStore", "deleteRecord", "(I)V", (record_id,))
                .await?;
            let count: i32 = jvm
                .invoke_virtual(&store, "javax/microedition/rms/RecordStore", "getNumRecords", "()I", ())
                .await?;
            assert_eq!(count, 0);

            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&snapshot, "javax/microedition/rms/RecordEnumeration", "nextRecordId", "()I", ())
                    .await?,
                record_id
            );
            let _: () = jvm
                .invoke_virtual(&snapshot, "javax/microedition/rms/RecordEnumeration", "reset", "()V", ())
                .await?;
            let stale: JvmResult<ClassInstanceRef<Array<i8>>> = jvm
                .invoke_virtual(&snapshot, "javax/microedition/rms/RecordEnumeration", "nextRecord", "()[B", ())
                .await;
            let Err(JavaError::JavaException(exception)) = stale else {
                panic!("deleted snapshot record lookup succeeded")
            };
            assert!(jvm.is_instance(&*exception, "javax/microedition/rms/InvalidRecordIDException"));

            let deleted: JvmResult<ClassInstanceRef<Array<i8>>> = jvm
                .invoke_virtual(&store, "javax/microedition/rms/RecordStore", "getRecord", "(I)[B", (record_id,))
                .await;
            let Err(JavaError::JavaException(exception)) = deleted else {
                panic!("deleted record lookup succeeded");
            };
            assert!(jvm.is_instance(&*exception, "javax/microedition/rms/InvalidRecordIDException"));

            let unknown: JvmResult<()> = jvm
                .invoke_virtual(&store, "javax/microedition/rms/RecordStore", "deleteRecord", "(I)V", (99,))
                .await;
            let Err(JavaError::JavaException(exception)) = unknown else {
                panic!("unknown record deletion succeeded");
            };
            assert!(jvm.is_instance(&*exception, "javax/microedition/rms/InvalidRecordIDException"));
            let _: () = jvm
                .invoke_virtual(&snapshot, "javax/microedition/rms/RecordEnumeration", "rebuild", "()V", ())
                .await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&snapshot, "javax/microedition/rms/RecordEnumeration", "numRecords", "()I", ())
                    .await?,
                0
            );
            for method in ["hasNextElement", "hasPreviousElement"] {
                assert!(
                    !jvm.invoke_virtual::<_, bool>(&snapshot, "javax/microedition/rms/RecordEnumeration", method, "()Z", ())
                        .await?
                );
            }

            Ok(())
        })
    }
}
