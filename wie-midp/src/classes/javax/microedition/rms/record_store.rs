use alloc::{borrow::ToOwned, boxed::Box, vec::Vec};

use bytemuck::cast_vec;
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_backend::Database;
use wie_jvm_support::{WieJvmContext, WieResultExt};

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
    async fn init(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, db_name: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.rms.RecordStore::<init>({this:?}, {db_name:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;

        jvm.put_field(&this, "javax/microedition/rms/RecordStore", "dbName", "Ljava/lang/String;", db_name)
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

        let id = database
            .add(&cast_vec(data))
            .await
            .or_java_exception(jvm, "javax/microedition/rms/RecordStoreException")
            .await?;
        Ok(id as _)
    }

    #[method(public)]
    async fn delete_record(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, record_id: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.rms.RecordStore::deleteRecord({this:?}, {record_id})");

        let mut database = Self::get_database(jvm, context, &this).await?;
        if !database
            .delete(record_id as _)
            .await
            .or_java_exception(jvm, "javax/microedition/rms/RecordStoreException")
            .await?
        {
            return Err(jvm.exception("javax/microedition/rms/InvalidRecordIDException", "Record not found").await);
        }

        Ok(())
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

        let record_ids = database
            .get_record_ids()
            .await
            .or_java_exception(jvm, "javax/microedition/rms/RecordStoreException")
            .await?;
        let mut size = 0;
        for record_id in record_ids {
            if let Some(data) = database
                .get(record_id)
                .await
                .or_java_exception(jvm, "javax/microedition/rms/RecordStoreException")
                .await?
            {
                size += data.len();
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

        let next_id = database
            .next_id()
            .await
            .or_java_exception(jvm, "javax/microedition/rms/RecordStoreException")
            .await?;
        Ok(next_id as _)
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

        let Some(data) = database
            .get(record_id as _)
            .await
            .or_java_exception(jvm, "javax/microedition/rms/RecordStoreException")
            .await?
        else {
            return Err(jvm.exception("javax/microedition/rms/InvalidRecordIDException", "Record not found").await);
        };
        if data.is_empty() {
            return Ok(None.into());
        }

        let array = jvm.instantiate_array("B", data.len() as _).await?;
        jvm.store_array(&array, 0, cast_vec::<u8, i8>(data)).await?;

        Ok(array.into())
    }

    #[method(name = "getRecord", public)]
    async fn get_record_array(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        record_id: i32,
        buffer: ClassInstanceRef<Array<i8>>,
        offset: i32,
    ) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.rms.RecordStore::getRecord({this:?}, {record_id}, {buffer:?}, {offset})");

        let database = Self::get_database(jvm, context, &this).await?;

        let Some(data) = database
            .get(record_id as _)
            .await
            .or_java_exception(jvm, "javax/microedition/rms/RecordStoreException")
            .await?
        else {
            return Err(jvm.exception("javax/microedition/rms/InvalidRecordIDException", "Record not found").await);
        };
        let data_length = data.len();
        jvm.store_array(&buffer, offset as _, cast_vec::<u8, i8>(data)).await?;

        Ok(data_length as _)
    }

    #[method(public)]
    async fn get_record_size(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, record_id: i32) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.rms.RecordStore::getRecordSize({this:?}, {record_id})");

        let database = Self::get_database(jvm, context, &this).await?;

        let Some(data) = database
            .get(record_id as _)
            .await
            .or_java_exception(jvm, "javax/microedition/rms/RecordStoreException")
            .await?
        else {
            return Err(jvm.exception("javax/microedition/rms/InvalidRecordIDException", "Record not found").await);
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
        database
            .set(record_id as _, &cast_vec(data))
            .await
            .or_java_exception(jvm, "javax/microedition/rms/RecordStoreException")
            .await
    }

    #[method(public)]
    async fn get_num_records(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.rms.RecordStore::getNumRecords({this:?})");

        let database = Self::get_database(jvm, context, &this).await?;

        let record_ids = database
            .get_record_ids()
            .await
            .or_java_exception(jvm, "javax/microedition/rms/RecordStoreException")
            .await?;
        Ok(record_ids.len() as _)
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
            repository
                .create(&db_name, &pid)
                .await
                .or_java_exception(jvm, "javax/microedition/rms/RecordStoreException")
                .await?;
        } else if !repository
            .exists(&db_name, &pid)
            .await
            .or_java_exception(jvm, "javax/microedition/rms/RecordStoreException")
            .await?
        {
            return Err(jvm
                .exception("javax/microedition/rms/RecordStoreNotFoundException", "Record store not found")
                .await);
        }

        let store = jvm
            .new_class("javax/microedition/rms/RecordStore", "(Ljava/lang/String;)V", (name,))
            .await?;

        Ok(store.into())
    }

    #[method(public, static)]
    async fn delete_record_store(jvm: &Jvm, context: &mut WieJvmContext, name: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.rms.RecordStore::deleteRecordStore({name:?})");

        let db_name = JavaLangString::to_rust_string(jvm, &name).await?;
        let system = context.system();
        if !system
            .platform()
            .database_repository()
            .delete(&db_name, system.pid())
            .await
            .or_java_exception(jvm, "javax/microedition/rms/RecordStoreException")
            .await?
        {
            return Err(jvm
                .exception("javax/microedition/rms/RecordStoreNotFoundException", "Record store not found")
                .await);
        }

        Ok(())
    }

    #[method(public, static)]
    async fn list_record_stores(jvm: &Jvm, context: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Array<String>>> {
        tracing::debug!("javax.microedition.rms.RecordStore::listRecordStores()");

        let system = context.system();
        let names = system
            .platform()
            .database_repository()
            .list(system.pid())
            .await
            .or_java_exception(jvm, "javax/microedition/rms/RecordStoreException")
            .await?;
        if names.is_empty() {
            return Ok(None.into());
        }

        let result = jvm.instantiate_array("Ljava/lang/String;", names.len()).await?;
        for (index, name) in names.into_iter().enumerate() {
            let name = JavaLangString::from_rust_string(jvm, &name).await?;
            jvm.store_array(&result, index, [name]).await?;
        }
        Ok(result.into())
    }

    pub async fn get_database(jvm: &Jvm, context: &mut WieJvmContext, this: &ClassInstanceRef<Self>) -> JvmResult<Box<dyn Database>> {
        let db_name: ClassInstanceRef<String> = jvm
            .get_field(this, "javax/microedition/rms/RecordStore", "dbName", "Ljava/lang/String;")
            .await?;
        let db_name_str = JavaLangString::to_rust_string(jvm, &db_name).await?;

        let system = context.system();
        let pid = system.pid().to_owned();

        system
            .platform()
            .database_repository()
            .open(&db_name_str, &pid)
            .await
            .or_java_exception(jvm, "javax/microedition/rms/RecordStoreException")
            .await
    }
}

#[cfg(test)]
mod test {
    use alloc::{boxed::Box, vec::Vec};

    use jvm::{Array, ClassInstanceRef, JavaError, Result as JvmResult, runtime::JavaLangString};
    use rustjava_runtime::classes::java::lang::String;
    use test_utils::{TestPlatform, run_jvm_test, run_jvm_test_with_system};
    use wie_util::Result;

    use crate::get_protos;

    use super::{RecordComparator, RecordEnumeration, RecordFilter, RecordStore};

    #[test]
    fn list_returns_exact_names_of_the_suites_stores() -> Result<()> {
        run_jvm_test_with_system(Box::new([get_protos().into()]), Box::new(TestPlatform::new()), |jvm, system| async move {
            let class = "javax/microedition/rms/RecordStore";
            let signature = "()[Ljava/lang/String;";
            system.platform().database_repository().create("other", "other-pid").await.unwrap();
            let names: ClassInstanceRef<Array<String>> = jvm.invoke_static(class, "listRecordStores", signature, ()).await?;
            assert!(names.is_null());

            for name in ["/기록", "기록"] {
                let name = JavaLangString::from_rust_string(&jvm, name).await?;
                let _: ClassInstanceRef<RecordStore> = jvm
                    .invoke_static(
                        class,
                        "openRecordStore",
                        "(Ljava/lang/String;Z)Ljavax/microedition/rms/RecordStore;",
                        (name, true),
                    )
                    .await?;
            }

            let names: ClassInstanceRef<Array<String>> = jvm.invoke_static(class, "listRecordStores", signature, ()).await?;
            assert_eq!(jvm.array_length(&names).await?, 2);
            let mut actual = Vec::new();
            for name in jvm.load_array::<ClassInstanceRef<String>>(&names, 0, 2).await? {
                actual.push(JavaLangString::to_rust_string(&jvm, &name).await?);
            }
            actual.sort();
            assert_eq!(actual, ["/기록", "기록"]);
            Ok(())
        })
    }

    #[test]
    fn deleted_store_is_recreated_empty_and_cannot_be_deleted_twice() -> Result<()> {
        run_jvm_test(Box::new([get_protos().into()]), |jvm| async move {
            let class = "javax/microedition/rms/RecordStore";
            let open_signature = "(Ljava/lang/String;Z)Ljavax/microedition/rms/RecordStore;";
            let name: ClassInstanceRef<String> = JavaLangString::from_rust_string(&jvm, "delete-store").await?.into();

            let store: ClassInstanceRef<RecordStore> = jvm.invoke_static(class, "openRecordStore", open_signature, (name.clone(), true)).await?;
            let _: i32 = jvm
                .invoke_virtual(&store, class, "addRecord", "([BII)I", (ClassInstanceRef::<Array<i8>>::from(None), 0, 0))
                .await?;
            let _: () = jvm
                .invoke_static(class, "deleteRecordStore", "(Ljava/lang/String;)V", (name.clone(),))
                .await?;

            let missing: JvmResult<()> = jvm
                .invoke_static(class, "deleteRecordStore", "(Ljava/lang/String;)V", (name.clone(),))
                .await;
            let Err(JavaError::JavaException(exception)) = missing else {
                panic!("deleting a missing record store succeeded")
            };
            assert!(jvm.is_instance(&*exception, "javax/microedition/rms/RecordStoreNotFoundException"));

            let store: ClassInstanceRef<RecordStore> = jvm.invoke_static(class, "openRecordStore", open_signature, (name, true)).await?;
            assert_eq!(jvm.invoke_virtual::<_, i32>(&store, class, "getNumRecords", "()I", ()).await?, 0);

            Ok(())
        })
    }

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

            let data = jvm.instantiate_array("B", 2).await?;
            jvm.store_array(&data, 0, [1i8, 2]).await?;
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
