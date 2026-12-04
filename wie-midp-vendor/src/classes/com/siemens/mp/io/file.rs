use alloc::{string::String, vec::Vec};

use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::{io::RandomAccessFile, lang::String as JavaString, util::Vector};

use wie_jvm_support::{WieJvmContext, WieResultExt};

// Free space is reported against the same 16 MiB budget the WIPI file API reports.
const STORAGE_LIMIT: u64 = 16 * 1024 * 1024;

// class com.siemens.mp.io.File
#[java_class(name = "com/siemens/mp/io/File", public)]
pub struct File {
    // Open files indexed by descriptor; closed descriptors leave a null slot for reuse.
    // The table is static so a descriptor opened through one File instance works through any other.
    #[field(private, static)]
    files: ClassInstanceRef<Vector>,
}

#[java_methods]
impl File {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.io.File::<clinit>()");

        let files = jvm.new_class("java/util/Vector", "()V", ()).await?;
        jvm.put_static_field("com/siemens/mp/io/File", "files", "Ljava/util/Vector;", files).await
    }

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.io.File::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(public)]
    async fn open(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, name: ClassInstanceRef<JavaString>) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.io.File::open({this:?}, {name:?})");

        Self::check_path(jvm, context, &name).await?;
        let mode = JavaLangString::from_rust_string(jvm, "rw").await?;
        let file = jvm
            .new_class("java/io/RandomAccessFile", "(Ljava/lang/String;Ljava/lang/String;)V", (name, mode))
            .await?;

        let files = Self::files(jvm).await?;
        let free: i32 = jvm
            .invoke_virtual(&files, "java/util/Vector", "indexOf", "(Ljava/lang/Object;)I", (None,))
            .await?;
        if free >= 0 {
            let _: () = jvm
                .invoke_virtual(&files, "java/util/Vector", "setElementAt", "(Ljava/lang/Object;I)V", (file, free))
                .await?;
            return Ok(free);
        }

        let _: () = jvm
            .invoke_virtual(&files, "java/util/Vector", "addElement", "(Ljava/lang/Object;)V", (file,))
            .await?;
        let size: i32 = jvm.invoke_virtual(&files, "java/util/Vector", "size", "()I", ()).await?;
        Ok(size - 1)
    }

    #[method(public)]
    async fn close(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, descriptor: i32) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.io.File::close({this:?}, {descriptor})");

        let Some(file) = Self::file(jvm, descriptor).await? else {
            return Ok(-1);
        };
        let _: () = jvm.invoke_virtual(&file, "java/io/RandomAccessFile", "close", "()V", ()).await?;

        let files = Self::files(jvm).await?;
        let _: () = jvm
            .invoke_virtual(&files, "java/util/Vector", "setElementAt", "(Ljava/lang/Object;I)V", (None, descriptor))
            .await?;

        Ok(0)
    }

    #[method(public)]
    async fn read(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        descriptor: i32,
        buf: ClassInstanceRef<Array<i8>>,
        offset: i32,
        length: i32,
    ) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.io.File::read({this:?}, {descriptor}, {buf:?}, {offset}, {length})");

        let Some(file) = Self::file(jvm, descriptor).await? else {
            return Ok(-1);
        };
        jvm.invoke_virtual(&file, "java/io/RandomAccessFile", "read", "([BII)I", (buf, offset, length))
            .await
    }

    #[method(public)]
    async fn write(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        descriptor: i32,
        buf: ClassInstanceRef<Array<i8>>,
        offset: i32,
        length: i32,
    ) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.io.File::write({this:?}, {descriptor}, {buf:?}, {offset}, {length})");

        let Some(file) = Self::file(jvm, descriptor).await? else {
            return Ok(-1);
        };
        let _: () = jvm
            .invoke_virtual(&file, "java/io/RandomAccessFile", "write", "([BII)V", (buf, offset, length))
            .await?;

        Ok(length)
    }

    #[method(public)]
    async fn seek(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, descriptor: i32, position: i32) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.io.File::seek({this:?}, {descriptor}, {position})");

        let Some(file) = Self::file(jvm, descriptor).await? else {
            return Ok(-1);
        };
        let _: () = jvm
            .invoke_virtual(&file, "java/io/RandomAccessFile", "seek", "(J)V", (position as i64,))
            .await?;

        Ok(position)
    }

    #[method(public)]
    async fn length(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, descriptor: i32) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.io.File::length({this:?}, {descriptor})");

        let Some(file) = Self::file(jvm, descriptor).await? else {
            return Ok(-1);
        };
        let length: i64 = jvm.invoke_virtual(&file, "java/io/RandomAccessFile", "length", "()J", ()).await?;

        Ok(length as i32)
    }

    #[method(public, static)]
    async fn exists(jvm: &Jvm, context: &mut WieJvmContext, name: ClassInstanceRef<JavaString>) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.io.File::exists({name:?})");

        let path = Self::check_path(jvm, context, &name).await?;
        let found = context
            .system()
            .filesystem()
            .exists(&path)
            .await
            .or_java_exception(jvm, "java/io/IOException")
            .await?;
        Ok(if found { 1 } else { -1 })
    }

    #[method(public, static)]
    async fn delete(jvm: &Jvm, context: &mut WieJvmContext, name: ClassInstanceRef<JavaString>) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.io.File::delete({name:?})");

        let path = Self::check_path(jvm, context, &name).await?;
        let removed = context
            .system()
            .filesystem()
            .remove(&path)
            .await
            .or_java_exception(jvm, "java/io/IOException")
            .await?;
        Ok(if removed { 1 } else { -1 })
    }

    #[method(public, static)]
    async fn rename(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        source: ClassInstanceRef<JavaString>,
        dest: ClassInstanceRef<JavaString>,
    ) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.io.File::rename({source:?}, {dest:?})");

        let source = Self::check_path(jvm, context, &source).await?;
        let dest = Self::check_path(jvm, context, &dest).await?;
        let renamed = context
            .system()
            .filesystem()
            .rename(&source, &dest)
            .await
            .or_java_exception(jvm, "java/io/IOException")
            .await?;
        Ok(if renamed { 1 } else { -1 })
    }

    #[method(public, static)]
    async fn is_directory(jvm: &Jvm, context: &mut WieJvmContext, name: ClassInstanceRef<JavaString>) -> JvmResult<bool> {
        tracing::debug!("com.siemens.mp.io.File::isDirectory({name:?})");

        let path = Self::check_path(jvm, context, &name).await?;
        context
            .system()
            .filesystem()
            .is_directory(&path)
            .await
            .or_java_exception(jvm, "java/io/IOException")
            .await
    }

    #[method(public, static)]
    async fn list(jvm: &Jvm, context: &mut WieJvmContext, name: ClassInstanceRef<JavaString>) -> JvmResult<ClassInstanceRef<Array<JavaString>>> {
        tracing::debug!("com.siemens.mp.io.File::list({name:?})");

        let path = Self::check_path(jvm, context, &name).await?;
        let Some(names) = context
            .system()
            .filesystem()
            .list(&path)
            .await
            .or_java_exception(jvm, "java/io/IOException")
            .await?
        else {
            return Err(jvm.exception("java/io/IOException", "Not a directory").await);
        };

        let mut entries = Vec::with_capacity(names.len());
        for name in names {
            entries.push(JavaLangString::from_rust_string(jvm, &name).await?);
        }
        let mut array = jvm.instantiate_array("Ljava/lang/String;", entries.len()).await?;
        jvm.store_array(&mut array, 0, entries).await?;

        Ok(array.into())
    }

    #[method(public, static)]
    async fn space_available(jvm: &Jvm, context: &mut WieJvmContext) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.io.File::spaceAvailable()");

        let usage = context
            .system()
            .filesystem()
            .usage()
            .await
            .or_java_exception(jvm, "java/io/IOException")
            .await?;
        Ok(STORAGE_LIMIT.saturating_sub(usage) as i32)
    }

    async fn files(jvm: &Jvm) -> JvmResult<ClassInstanceRef<Vector>> {
        jvm.get_static_field("com/siemens/mp/io/File", "files", "Ljava/util/Vector;").await
    }

    // None when the descriptor does not name an open file.
    async fn file(jvm: &Jvm, descriptor: i32) -> JvmResult<Option<ClassInstanceRef<RandomAccessFile>>> {
        let files = Self::files(jvm).await?;
        let size: i32 = jvm.invoke_virtual(&files, "java/util/Vector", "size", "()I", ()).await?;
        if !(0..size).contains(&descriptor) {
            return Ok(None);
        }

        let file: ClassInstanceRef<RandomAccessFile> = jvm
            .invoke_virtual(&files, "java/util/Vector", "elementAt", "(I)Ljava/lang/Object;", (descriptor,))
            .await?;
        Ok((!file.is_null()).then_some(file))
    }

    // The storage root, `/` or an empty name, is valid as well.
    async fn check_path(jvm: &Jvm, context: &mut WieJvmContext, name: &ClassInstanceRef<JavaString>) -> JvmResult<String> {
        let path = JavaLangString::to_rust_string(jvm, name).await?;
        if !path.trim_start_matches('/').is_empty() && !context.system().filesystem().is_valid_path(&path) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Invalid path").await);
        }

        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, vec::Vec};

    use jvm::{Array, ClassInstanceRef, runtime::JavaLangString};
    use rustjava_runtime::classes::java::lang::String as JavaString;
    use test_utils::run_jvm_test;

    const FILE: &str = "com/siemens/mp/io/File";

    #[test]
    fn descriptors_read_write_and_seek_and_paths_list_rename_and_delete() {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
            let file = jvm.new_class(FILE, "()V", ()).await?;
            let name = JavaLangString::from_rust_string(&jvm, "score.dat").await?;
            assert_eq!(
                jvm.invoke_static::<_, i32>(FILE, "exists", "(Ljava/lang/String;)I", (name.clone(),))
                    .await?,
                -1
            );

            let descriptor: i32 = jvm.invoke_virtual(&file, FILE, "open", "(Ljava/lang/String;)I", (name.clone(),)).await?;
            let mut data = jvm.instantiate_array("B", 4).await?;
            jvm.store_array(&mut data, 0, [1_i8, 2, 3, 4]).await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&file, FILE, "write", "(I[BII)I", (descriptor, data, 0, 4))
                    .await?,
                4
            );
            assert_eq!(jvm.invoke_virtual::<_, i32>(&file, FILE, "seek", "(II)I", (descriptor, 1)).await?, 1);

            // Descriptors belong to the class, so another instance reads the same open file.
            let other = jvm.new_class(FILE, "()V", ()).await?;
            let buf: ClassInstanceRef<Array<i8>> = jvm.instantiate_array("B", 4).await?.into();
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&other, FILE, "read", "(I[BII)I", (descriptor, buf.clone(), 0, 4))
                    .await?,
                3
            );
            assert_eq!(jvm.load_array::<i8>(&buf, 0, 4).await?, [2, 3, 4, 0]);
            assert_eq!(jvm.invoke_virtual::<_, i32>(&file, FILE, "length", "(I)I", (descriptor,)).await?, 4);

            // A second open file gets its own descriptor, and the closed slot is reused.
            let second: i32 = jvm.invoke_virtual(&file, FILE, "open", "(Ljava/lang/String;)I", (name.clone(),)).await?;
            assert_ne!(second, descriptor);
            assert_eq!(jvm.invoke_virtual::<_, i32>(&file, FILE, "close", "(I)I", (descriptor,)).await?, 0);
            assert_eq!(jvm.invoke_virtual::<_, i32>(&file, FILE, "length", "(I)I", (descriptor,)).await?, -1);
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&file, FILE, "open", "(Ljava/lang/String;)I", (name.clone(),))
                    .await?,
                descriptor
            );
            for descriptor in [descriptor, second] {
                assert_eq!(jvm.invoke_virtual::<_, i32>(&file, FILE, "close", "(I)I", (descriptor,)).await?, 0);
            }

            let renamed = JavaLangString::from_rust_string(&jvm, "best.dat").await?;
            assert_eq!(
                jvm.invoke_static::<_, i32>(FILE, "rename", "(Ljava/lang/String;Ljava/lang/String;)I", (name.clone(), renamed.clone()))
                    .await?,
                1
            );
            let root = JavaLangString::from_rust_string(&jvm, "/").await?;
            let names: ClassInstanceRef<Array<JavaString>> = jvm
                .invoke_static(FILE, "list", "(Ljava/lang/String;)[Ljava/lang/String;", (root,))
                .await?;
            let mut listed = Vec::new();
            for entry in jvm
                .load_array::<ClassInstanceRef<JavaString>>(&names, 0, jvm.array_length(&names).await?)
                .await?
            {
                listed.push(JavaLangString::to_rust_string(&jvm, &entry).await?);
            }
            assert_eq!(listed, ["best.dat"]);

            assert_eq!(
                jvm.invoke_static::<_, i32>(FILE, "delete", "(Ljava/lang/String;)I", (renamed.clone(),))
                    .await?,
                1
            );
            assert_eq!(
                jvm.invoke_static::<_, i32>(FILE, "exists", "(Ljava/lang/String;)I", (renamed,)).await?,
                -1
            );

            Ok(())
        })
        .unwrap();
    }
}
