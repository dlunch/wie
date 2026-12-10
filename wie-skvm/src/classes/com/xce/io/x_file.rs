use alloc::vec::Vec;

use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::{
    io::{FileDescriptor, InputStream, OutputStream, RandomAccessFile},
    lang::String,
    util::jar::JarEntry,
};

use wie_jvm_support::{JvmSupport, WieJvmContext, WieResultExt};

pub(super) const STDSTREAM: i32 = 0;
pub(super) const NORMAL: i32 = 1;
const DIRECTORY: i32 = 2;
pub(super) const FILE_JAR: i32 = 3;

pub(super) const STDIN: i32 = 0;
pub(super) const STDOUT: i32 = 1;
pub(super) const STDERR: i32 = 2;

pub(super) const SEEK_SET: i32 = 0;
pub(super) const SEEK_CUR: i32 = 1;
pub(super) const SEEK_END: i32 = 2;

pub(super) const READ: i32 = 1;
pub(super) const WRITE: i32 = 2;
pub(super) const READ_WRITE: i32 = 3;
const READ_DIRECTORY: i32 = 4;
pub(super) const READ_RESOURCE: i32 = 8;

// class com.xce.io.XFile
#[java_class(name = "com/xce/io/XFile", public)]
pub struct XFile {
    #[field(public, static, final)]
    STDSTREAM: i32,
    #[field(public, static, final)]
    NORMAL: i32,
    #[field(public, static, final)]
    DIRECTORY: i32,
    #[field(public, static, final)]
    FILE_JAR: i32,
    #[field(public, static, final)]
    STDIN: i32,
    #[field(public, static, final)]
    STDOUT: i32,
    #[field(public, static, final)]
    STDERR: i32,
    #[field(public, static, final)]
    SEEK_SET: i32,
    #[field(public, static, final)]
    SEEK_CUR: i32,
    #[field(public, static, final)]
    SEEK_END: i32,
    #[field(public, static, final)]
    READ: i32,
    #[field(public, static, final)]
    WRITE: i32,
    #[field(public, static, final)]
    READ_WRITE: i32,
    #[field(public, static, final)]
    READ_DIRECTORY: i32,
    #[field(public, static, final)]
    READ_RESOURCE: i32,
    #[field(protected)]
    r#type: i32,
    #[field(protected)]
    mode: i32,
    #[field(protected)]
    fd: i32,
    #[field(protected)]
    offset: i32,
    #[field(protected)]
    buf: ClassInstanceRef<Array<i8>>,
    #[field(private)]
    is: ClassInstanceRef<InputStream>,
    #[field(private)]
    os: ClassInstanceRef<OutputStream>,
    #[field(private)]
    raf: ClassInstanceRef<RandomAccessFile>,
}

#[java_methods]
impl XFile {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _context: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("com.xce.io.XFile::<clinit>()");

        jvm.put_static_field("com/xce/io/XFile", "STDSTREAM", "I", STDSTREAM).await?;
        jvm.put_static_field("com/xce/io/XFile", "NORMAL", "I", NORMAL).await?;
        jvm.put_static_field("com/xce/io/XFile", "DIRECTORY", "I", DIRECTORY).await?;
        jvm.put_static_field("com/xce/io/XFile", "FILE_JAR", "I", FILE_JAR).await?;
        jvm.put_static_field("com/xce/io/XFile", "STDIN", "I", STDIN).await?;
        jvm.put_static_field("com/xce/io/XFile", "STDOUT", "I", STDOUT).await?;
        jvm.put_static_field("com/xce/io/XFile", "STDERR", "I", STDERR).await?;
        jvm.put_static_field("com/xce/io/XFile", "SEEK_SET", "I", SEEK_SET).await?;
        jvm.put_static_field("com/xce/io/XFile", "SEEK_CUR", "I", SEEK_CUR).await?;
        jvm.put_static_field("com/xce/io/XFile", "SEEK_END", "I", SEEK_END).await?;
        jvm.put_static_field("com/xce/io/XFile", "READ", "I", READ).await?;
        jvm.put_static_field("com/xce/io/XFile", "WRITE", "I", WRITE).await?;
        jvm.put_static_field("com/xce/io/XFile", "READ_WRITE", "I", READ_WRITE).await?;
        jvm.put_static_field("com/xce/io/XFile", "READ_DIRECTORY", "I", READ_DIRECTORY).await?;
        jvm.put_static_field("com/xce/io/XFile", "READ_RESOURCE", "I", READ_RESOURCE).await?;

        Ok(())
    }

    #[method(constructor, public)]
    async fn init_with_fd(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, fd: i32) -> JvmResult<()> {
        tracing::debug!("com.xce.io.XFile::<init>({this:?}, {fd})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        if fd != STDIN && fd != STDOUT && fd != STDERR {
            return Err(jvm
                .exception("java/lang/IllegalArgumentException", "Invalid standard stream descriptor")
                .await);
        }

        jvm.put_field(&this, "com/xce/io/XFile", "type", "I", STDSTREAM).await?;
        jvm.put_field(&this, "com/xce/io/XFile", "mode", "I", if fd == STDIN { READ } else { WRITE })
            .await?;
        jvm.put_field(&this, "com/xce/io/XFile", "fd", "I", fd).await?;
        jvm.put_field(&this, "com/xce/io/XFile", "offset", "I", 0).await?;

        if fd == STDIN {
            let empty: ClassInstanceRef<Array<i8>> = jvm.instantiate_array("B", 0).await?.into();
            let stream = jvm.new_class("java/io/ByteArrayInputStream", "([B)V", (empty,)).await?;
            jvm.put_field(&this, "com/xce/io/XFile", "is", "Ljava/io/InputStream;", stream).await?;
        } else {
            let field_name = if fd == STDOUT { "out" } else { "err" };
            let descriptor: ClassInstanceRef<FileDescriptor> = jvm
                .get_static_field("java/io/FileDescriptor", field_name, "Ljava/io/FileDescriptor;")
                .await?;
            if descriptor.is_null() {
                return Err(jvm.exception("java/io/IOException", "Standard stream is not supported").await);
            }
            let stream = jvm
                .new_class("java/io/FileOutputStream", "(Ljava/io/FileDescriptor;)V", (descriptor,))
                .await?;
            jvm.put_field(&this, "com/xce/io/XFile", "os", "Ljava/io/OutputStream;", stream).await?;
        }

        Ok(())
    }

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, context: &mut WieJvmContext, this: ClassInstanceRef<Self>, name: ClassInstanceRef<String>, mode: i32) -> JvmResult<()> {
        tracing::debug!("com.xce.io.XFile::<init>({this:?}, {name:?}, {mode:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        if name.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "name is null").await);
        }

        jvm.put_field(&this, "com/xce/io/XFile", "mode", "I", mode).await?;
        jvm.put_field(&this, "com/xce/io/XFile", "offset", "I", 0).await?;

        if mode == READ_RESOURCE {
            let resource_name = JavaLangString::to_rust_string(jvm, &name).await?;
            let Some(resource_stream) = JvmSupport::open_resource(jvm, &resource_name).await? else {
                return Err(jvm.exception("java/io/IOException", "Resource not found").await);
            };

            Self::load_resource(jvm, &this, resource_stream.into()).await?;
        } else {
            if mode == READ_DIRECTORY {
                return Err(jvm.exception("java/io/IOException", "Directory reads are not supported").await);
            }
            if mode != READ && mode != WRITE && mode != READ_WRITE {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "Invalid file mode").await);
            }

            let guest_path = JavaLangString::to_rust_string(jvm, &name).await?;
            if !context.system().filesystem().is_valid_path(&guest_path) {
                return Err(jvm.exception("java/io/IOException", "Invalid file path").await);
            }

            let file = jvm.new_class("java/io/File", "(Ljava/lang/String;)V", (name,)).await?;

            let file_mode = if mode == READ { "r" } else { "rw" };
            let file_mode = JavaLangString::from_rust_string(jvm, file_mode).await?;

            let raf: ClassInstanceRef<RandomAccessFile> = jvm
                .new_class("java/io/RandomAccessFile", "(Ljava/io/File;Ljava/lang/String;)V", (file, file_mode))
                .await?
                .into();
            let descriptor: ClassInstanceRef<FileDescriptor> = jvm
                .invoke_virtual(&raf, "java/io/RandomAccessFile", "getFD", "()Ljava/io/FileDescriptor;", ())
                .await?;
            let fd: i32 = jvm.get_field(&descriptor, "java/io/FileDescriptor", "fd", "I").await?;

            jvm.put_field(&this, "com/xce/io/XFile", "type", "I", NORMAL).await?;
            jvm.put_field(&this, "com/xce/io/XFile", "fd", "I", fd).await?;
            jvm.put_field(&this, "com/xce/io/XFile", "raf", "Ljava/io/RandomAccessFile;", raf).await?;
        }

        Ok(())
    }

    /// Opens an entry of another JAR in the app's storage, read like a resource of the app's own JAR.
    #[method(constructor, public)]
    async fn init_with_jar(
        jvm: &Jvm,
        context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        jar_file: ClassInstanceRef<String>,
        name: ClassInstanceRef<String>,
    ) -> JvmResult<()> {
        tracing::debug!("com.xce.io.XFile::<init>({this:?}, {jar_file:?}, {name:?})");

        if jar_file.is_null() || name.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "jarfile and name must not be null").await);
        }

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;

        let guest_path = JavaLangString::to_rust_string(jvm, &jar_file).await?;
        if !context.system().filesystem().is_valid_path(&guest_path) {
            return Err(jvm.exception("java/io/IOException", "Invalid file path").await);
        }
        let file = jvm.new_class("java/io/File", "(Ljava/lang/String;)V", (jar_file,)).await?;
        let exists: bool = jvm.invoke_virtual(&file, "java/io/File", "exists", "()Z", ()).await?;
        if !exists {
            return Err(jvm.exception("java/io/IOException", "File not found").await);
        }

        let jar = jvm.new_class("java/util/jar/JarFile", "(Ljava/io/File;)V", (file,)).await?;
        let entry: ClassInstanceRef<JarEntry> = jvm
            .invoke_virtual(
                &jar,
                "java/util/jar/JarFile",
                "getJarEntry",
                "(Ljava/lang/String;)Ljava/util/jar/JarEntry;",
                (name,),
            )
            .await?;
        if entry.is_null() {
            return Err(jvm.exception("java/io/IOException", "Entry not found").await);
        }
        let stream: ClassInstanceRef<InputStream> = jvm
            .invoke_virtual(
                &jar,
                "java/util/jar/JarFile",
                "getInputStream",
                "(Ljava/util/zip/ZipEntry;)Ljava/io/InputStream;",
                (entry,),
            )
            .await?;

        jvm.put_field(&this, "com/xce/io/XFile", "mode", "I", READ_RESOURCE).await?;
        jvm.put_field(&this, "com/xce/io/XFile", "offset", "I", 0).await?;
        Self::load_resource(jvm, &this, stream).await
    }

    // A resource is read whole into `buf`, and `offset` is the read position in it.
    async fn load_resource(jvm: &Jvm, this: &ClassInstanceRef<Self>, stream: ClassInstanceRef<InputStream>) -> JvmResult<()> {
        let chunk: ClassInstanceRef<Array<i8>> = jvm.instantiate_array("B", 4096).await?.into();
        let mut data = Vec::new();
        loop {
            let read: i32 = jvm
                .invoke_virtual(&stream, "java/io/InputStream", "read", "([BII)I", (chunk.clone(), 0, 4096))
                .await?;
            if read <= 0 {
                break;
            }
            data.extend(jvm.load_array::<i8>(&chunk, 0, read as usize).await?);
        }
        let _: () = jvm.invoke_virtual(&stream, "java/io/InputStream", "close", "()V", ()).await?;

        let buf = jvm.instantiate_array("B", data.len()).await?;
        jvm.store_array(&buf, 0, data).await?;
        jvm.put_field(this, "com/xce/io/XFile", "buf", "[B", buf).await?;
        jvm.put_field(this, "com/xce/io/XFile", "type", "I", FILE_JAR).await
    }

    async fn resource_data(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Array<i8>>> {
        let buf: ClassInstanceRef<Array<i8>> = jvm.get_field(this, "com/xce/io/XFile", "buf", "[B").await?;
        if buf.is_null() {
            return Err(jvm.exception("java/io/IOException", "File is not open for reading").await);
        }

        Ok(buf)
    }

    #[method(public, static)]
    async fn exists(jvm: &Jvm, context: &mut WieJvmContext, name: ClassInstanceRef<String>) -> JvmResult<bool> {
        tracing::debug!("com.xce.io.XFile::exists({name:?})");

        if name.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "name is null").await);
        }
        let guest_path = JavaLangString::to_rust_string(jvm, &name).await?;
        if !context.system().filesystem().is_valid_path(&guest_path) {
            return Err(jvm.exception("java/io/IOException", "Invalid file path").await);
        }

        let file = jvm.new_class("java/io/File", "(Ljava/lang/String;)V", (name,)).await?;
        let exists = jvm.invoke_virtual(&file, "java/io/File", "exists", "()Z", ()).await?;

        Ok(exists)
    }

    #[method(public, static)]
    async fn filesize(jvm: &Jvm, context: &mut WieJvmContext, name: ClassInstanceRef<String>) -> JvmResult<i32> {
        tracing::debug!("com.xce.io.XFile::filesize({name:?})");

        if name.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "name is null").await);
        }
        let guest_path = JavaLangString::to_rust_string(jvm, &name).await?;
        if !context.system().filesystem().is_valid_path(&guest_path) {
            return Err(jvm.exception("java/io/IOException", "Invalid file path").await);
        }

        let file = jvm.new_class("java/io/File", "(Ljava/lang/String;)V", (name,)).await?;
        let exists: bool = jvm.invoke_virtual(&file, "java/io/File", "exists", "()Z", ()).await?;
        if !exists {
            return Err(jvm.exception("java/io/IOException", "File not found").await);
        }
        let size: i64 = jvm.invoke_virtual(&file, "java/io/File", "length", "()J", ()).await?;
        if size < 0 || size > i32::MAX as i64 {
            return Err(jvm.exception("java/io/IOException", "File is too large").await);
        }

        Ok(size as i32)
    }

    #[method(public, static)]
    async fn unlink(jvm: &Jvm, context: &mut WieJvmContext, name: ClassInstanceRef<String>) -> JvmResult<i32> {
        tracing::debug!("com.xce.io.XFile::unlink({name:?})");

        if name.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "name is null").await);
        }
        let guest_path = JavaLangString::to_rust_string(jvm, &name).await?;
        if !context.system().filesystem().is_valid_path(&guest_path) {
            return Err(jvm.exception("java/io/IOException", "Invalid file path").await);
        }

        let file = jvm.new_class("java/io/File", "(Ljava/lang/String;)V", (name,)).await?;
        let deleted: bool = jvm.invoke_virtual(&file, "java/io/File", "delete", "()Z", ()).await?;
        if !deleted {
            return Err(jvm.exception("java/io/IOException", "Unable to delete file").await);
        }

        Ok(0)
    }

    #[method(public)]
    async fn available(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.xce.io.XFile::available({this:?})");

        let file_type: i32 = jvm.get_field(&this, "com/xce/io/XFile", "type", "I").await?;
        let mode: i32 = jvm.get_field(&this, "com/xce/io/XFile", "mode", "I").await?;
        if mode != READ && mode != READ_WRITE && mode != READ_RESOURCE {
            return Err(jvm.exception("java/io/IOException", "File is not open for reading").await);
        }
        if mode == READ_RESOURCE {
            let buf = Self::resource_data(jvm, &this).await?;
            let position: i32 = jvm.get_field(&this, "com/xce/io/XFile", "offset", "I").await?;

            Ok(jvm.array_length(&buf).await? as i32 - position)
        } else if file_type == STDSTREAM {
            let is: ClassInstanceRef<InputStream> = jvm.get_field(&this, "com/xce/io/XFile", "is", "Ljava/io/InputStream;").await?;
            if is.is_null() {
                return Err(jvm.exception("java/io/IOException", "File is not open for reading").await);
            }
            let available = jvm.invoke_virtual(&is, "java/io/InputStream", "available", "()I", ()).await?;

            Ok(available)
        } else {
            let raf: ClassInstanceRef<RandomAccessFile> = jvm.get_field(&this, "com/xce/io/XFile", "raf", "Ljava/io/RandomAccessFile;").await?;
            let file_length: i64 = jvm.invoke_virtual(&raf, "java/io/RandomAccessFile", "length", "()J", ()).await?;
            let file_pointer: i64 = jvm.invoke_virtual(&raf, "java/io/RandomAccessFile", "getFilePointer", "()J", ()).await?;

            Ok((file_length - file_pointer).clamp(0, i32::MAX as i64) as i32)
        }
    }

    #[method(public)]
    async fn read(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        data: ClassInstanceRef<Array<i8>>,
        offset: i32,
        length: i32,
    ) -> JvmResult<i32> {
        tracing::debug!("com.xce.io.XFile::read({this:?}, {data:?}, {offset}, {length})");

        if data.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "buffer is null").await);
        }
        let array_length = jvm.array_length(&data).await? as i32;
        if offset < 0 || length < 0 || offset > array_length - length {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "Invalid offset or length").await);
        }
        if length == 0 {
            return Ok(0);
        }

        let file_type: i32 = jvm.get_field(&this, "com/xce/io/XFile", "type", "I").await?;
        let mode: i32 = jvm.get_field(&this, "com/xce/io/XFile", "mode", "I").await?;
        let read = if mode == READ_RESOURCE {
            let buf = Self::resource_data(jvm, &this).await?;
            let position: i32 = jvm.get_field(&this, "com/xce/io/XFile", "offset", "I").await?;
            let remaining = jvm.array_length(&buf).await? as i32 - position;
            if remaining == 0 {
                -1
            } else {
                let read = length.min(remaining);
                let bytes = jvm.load_array::<i8>(&buf, position as usize, read as usize).await?;
                jvm.store_array(&data, offset as usize, bytes).await?;

                read
            }
        } else if file_type == STDSTREAM {
            let is: ClassInstanceRef<InputStream> = jvm.get_field(&this, "com/xce/io/XFile", "is", "Ljava/io/InputStream;").await?;
            if is.is_null() {
                return Err(jvm.exception("java/io/IOException", "File is not open for reading").await);
            }

            jvm.invoke_virtual(&is, "java/io/InputStream", "read", "([BII)I", (data, offset, length))
                .await?
        } else {
            if mode != READ && mode != READ_WRITE {
                return Err(jvm.exception("java/io/IOException", "File is not open for reading").await);
            }
            let raf: ClassInstanceRef<RandomAccessFile> = jvm.get_field(&this, "com/xce/io/XFile", "raf", "Ljava/io/RandomAccessFile;").await?;

            jvm.invoke_virtual(&raf, "java/io/RandomAccessFile", "read", "([BII)I", (data, offset, length))
                .await?
        };

        if read > 0 {
            let old_offset: i32 = jvm.get_field(&this, "com/xce/io/XFile", "offset", "I").await?;
            jvm.put_field(&this, "com/xce/io/XFile", "offset", "I", old_offset.saturating_add(read))
                .await?;
        }

        Ok(read)
    }

    #[method(public)]
    async fn write(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        data: ClassInstanceRef<Array<i8>>,
        offset: i32,
        length: i32,
    ) -> JvmResult<i32> {
        tracing::debug!("com.xce.io.XFile::write({this:?}, {data:?}, {offset}, {length})");

        if data.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "buffer is null").await);
        }
        let array_length = jvm.array_length(&data).await? as i32;
        if offset < 0 || length < 0 || offset > array_length - length {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "Invalid offset or length").await);
        }
        if length == 0 {
            return Ok(0);
        }

        let file_type: i32 = jvm.get_field(&this, "com/xce/io/XFile", "type", "I").await?;
        let mode: i32 = jvm.get_field(&this, "com/xce/io/XFile", "mode", "I").await?;
        if file_type == STDSTREAM {
            let os: ClassInstanceRef<OutputStream> = jvm.get_field(&this, "com/xce/io/XFile", "os", "Ljava/io/OutputStream;").await?;
            if os.is_null() {
                return Err(jvm.exception("java/io/IOException", "File is not open for writing").await);
            }
            let _: () = jvm
                .invoke_virtual(&os, "java/io/OutputStream", "write", "([BII)V", (data, offset, length))
                .await?;
        } else {
            if mode != WRITE && mode != READ_WRITE {
                return Err(jvm.exception("java/io/IOException", "File is not open for writing").await);
            }
            let raf: ClassInstanceRef<RandomAccessFile> = jvm.get_field(&this, "com/xce/io/XFile", "raf", "Ljava/io/RandomAccessFile;").await?;
            let _: () = jvm
                .invoke_virtual(&raf, "java/io/RandomAccessFile", "write", "([BII)V", (data, offset, length))
                .await?;
        }

        let old_offset: i32 = jvm.get_field(&this, "com/xce/io/XFile", "offset", "I").await?;
        jvm.put_field(&this, "com/xce/io/XFile", "offset", "I", old_offset.saturating_add(length))
            .await?;

        Ok(length)
    }

    #[method(public)]
    async fn close(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.xce.io.XFile::close({this:?})");

        let file_type: i32 = jvm.get_field(&this, "com/xce/io/XFile", "type", "I").await?;
        let mode: i32 = jvm.get_field(&this, "com/xce/io/XFile", "mode", "I").await?;
        if file_type == STDSTREAM {
            return Ok(());
        } else if mode == READ_RESOURCE {
            jvm.put_field(&this, "com/xce/io/XFile", "buf", "[B", None).await?;
        } else {
            let raf: ClassInstanceRef<RandomAccessFile> = jvm.get_field(&this, "com/xce/io/XFile", "raf", "Ljava/io/RandomAccessFile;").await?;
            let _: () = jvm.invoke_virtual(&raf, "java/io/RandomAccessFile", "close", "()V", ()).await?;
        }

        Ok(())
    }

    #[method(public)]
    async fn flush(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.xce.io.XFile::flush({this:?})");

        let file_type: i32 = jvm.get_field(&this, "com/xce/io/XFile", "type", "I").await?;
        if file_type == STDSTREAM {
            let os: ClassInstanceRef<OutputStream> = jvm.get_field(&this, "com/xce/io/XFile", "os", "Ljava/io/OutputStream;").await?;
            if os.is_null() {
                return Err(jvm.exception("java/io/IOException", "File is not open for writing").await);
            }
            let _: () = jvm.invoke_virtual(&os, "java/io/OutputStream", "flush", "()V", ()).await?;
        }

        Ok(())
    }

    #[method(public)]
    async fn seek(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, n: i32, whence: i32) -> JvmResult<i32> {
        tracing::debug!("com.xce.io.XFile::seek({this:?}, {n}, {whence})");

        let file_type: i32 = jvm.get_field(&this, "com/xce/io/XFile", "type", "I").await?;
        let mode: i32 = jvm.get_field(&this, "com/xce/io/XFile", "mode", "I").await?;
        if file_type == STDSTREAM {
            return Err(jvm.exception("java/io/IOException", "File is not seekable").await);
        }

        let raf: ClassInstanceRef<RandomAccessFile> = jvm.get_field(&this, "com/xce/io/XFile", "raf", "Ljava/io/RandomAccessFile;").await?;
        let (current, length) = if mode == READ_RESOURCE {
            let buf = Self::resource_data(jvm, &this).await?;
            let position: i32 = jvm.get_field(&this, "com/xce/io/XFile", "offset", "I").await?;
            (position as i64, jvm.array_length(&buf).await? as i64)
        } else {
            (
                jvm.invoke_virtual(&raf, "java/io/RandomAccessFile", "getFilePointer", "()J", ()).await?,
                jvm.invoke_virtual(&raf, "java/io/RandomAccessFile", "length", "()J", ()).await?,
            )
        };
        let new_pos = match whence {
            SEEK_SET => n as i64,
            SEEK_CUR => current + n as i64,
            SEEK_END => length + n as i64,
            _ => return Err(jvm.exception("java/io/IOException", "Invalid whence").await),
        };
        if new_pos < 0 || new_pos > i32::MAX as i64 || (mode == READ_RESOURCE && new_pos > length) {
            return Err(jvm.exception("java/io/IOException", "Invalid seek position").await);
        }

        if mode != READ_RESOURCE {
            let _: () = jvm.invoke_virtual(&raf, "java/io/RandomAccessFile", "seek", "(J)V", (new_pos,)).await?;
        }
        jvm.put_field(&this, "com/xce/io/XFile", "offset", "I", new_pos as i32).await?;

        Ok(new_pos as i32)
    }

    #[method(name = "readdir", public)]
    async fn read_dir(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<String>> {
        tracing::warn!("unsupported com.xce.io.XFile::readdir({this:?})");

        Err(jvm.exception("java/io/IOException", "Directory reads are not supported").await)
    }

    #[method(name = "mkdir", public, static)]
    async fn make_dir(jvm: &Jvm, _context: &mut WieJvmContext, name: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::warn!("unsupported com.xce.io.XFile::mkdir({name:?})");

        if name.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "dirname is null").await);
        }
        Err(jvm.exception("java/io/IOException", "Directory creation is not supported").await)
    }

    #[method(name = "rmdir", public, static)]
    async fn remove_dir(jvm: &Jvm, _context: &mut WieJvmContext, name: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::warn!("unsupported com.xce.io.XFile::rmdir({name:?})");

        if name.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "dirname is null").await);
        }
        Err(jvm.exception("java/io/IOException", "Directory removal is not supported").await)
    }

    #[method(name = "rmrdir", public, static)]
    async fn remove_dir_recursive(jvm: &Jvm, _context: &mut WieJvmContext, name: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::warn!("unsupported com.xce.io.XFile::rmrdir({name:?})");

        if name.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "dirname is null").await);
        }
        Err(jvm.exception("java/io/IOException", "Recursive directory removal is not supported").await)
    }

    #[method(name = "fsused", public, static)]
    async fn fs_used(jvm: &Jvm, context: &mut WieJvmContext) -> JvmResult<i32> {
        tracing::debug!("com.xce.io.XFile::fsused()");

        let usage = context
            .system()
            .filesystem()
            .usage()
            .await
            .or_java_exception(jvm, "java/io/IOException")
            .await?;
        Ok(usage as i32)
    }

    #[method(name = "fsavail", public, static)]
    async fn fs_available(jvm: &Jvm, context: &mut WieJvmContext) -> JvmResult<i32> {
        tracing::warn!("stub com.xce.io.XFile::fsavail()");

        let usage = context
            .system()
            .filesystem()
            .usage()
            .await
            .or_java_exception(jvm, "java/io/IOException")
            .await?;
        Ok((1024_u64 * 1024).saturating_sub(usage) as i32)
    }

    pub async fn raf(jvm: &Jvm, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<RandomAccessFile>> {
        let raf: ClassInstanceRef<RandomAccessFile> = jvm.get_field(&this, "com/xce/io/XFile", "raf", "Ljava/io/RandomAccessFile;").await?;
        if raf.is_null() {
            return Err(jvm.exception("java/io/IOException", "File has no random access handle").await);
        }

        Ok(raf)
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use jvm::{Array, ClassInstanceRef, JavaError, Result as JvmResult, runtime::JavaLangString};
    use rustjava_runtime::classes::java::lang::String;
    use test_utils::{TestPlatform, run_jvm_test, run_jvm_test_with_system};
    use wie_jvm_support::{JvmSupport, RustJavaJvmImplementation};

    use super::{READ_RESOURCE, XFile};
    use crate::classes::com::xce::io::{file_input_stream::FileInputStream, file_output_stream::FileOutputStream};

    #[test]
    fn xfile_write_read_and_seek_round_trip() {
        let result = run_jvm_test(
            Box::new([Box::new([XFile::as_proto(), FileInputStream::as_proto(), FileOutputStream::as_proto()])]),
            |jvm| async move {
                assert_eq!(jvm.invoke_static::<_, i32>("com/xce/io/XFile", "fsused", "()I", ()).await?, 0);
                let read_write: i32 = jvm.get_static_field("com/xce/io/XFile", "READ_WRITE", "I").await?;
                let seek_set: i32 = jvm.get_static_field("com/xce/io/XFile", "SEEK_SET", "I").await?;
                let name: ClassInstanceRef<String> = JavaLangString::from_rust_string(&jvm, "xfile-round-trip.dat").await?.into();
                let file: ClassInstanceRef<XFile> = jvm
                    .new_class("com/xce/io/XFile", "(Ljava/lang/String;I)V", (name, read_write))
                    .await?
                    .into();

                let source = jvm.instantiate_array("B", 4).await?;
                jvm.store_array(&source, 0, [10_i8, 20, 30, 40]).await?;
                let written: i32 = jvm.invoke_virtual(&file, "com/xce/io/XFile", "write", "([BII)I", (source, 1, 2)).await?;
                assert_eq!(written, 2);
                assert_eq!(jvm.invoke_static::<_, i32>("com/xce/io/XFile", "fsused", "()I", ()).await?, 2);

                let position: i32 = jvm.invoke_virtual(&file, "com/xce/io/XFile", "seek", "(II)I", (0, seek_set)).await?;
                assert_eq!(position, 0);

                let target: ClassInstanceRef<Array<i8>> = jvm.instantiate_array("B", 4).await?.into();
                let read: i32 = jvm
                    .invoke_virtual(&file, "com/xce/io/XFile", "read", "([BII)I", (target.clone(), 1, 2))
                    .await?;
                assert_eq!(read, 2);
                assert_eq!(jvm.load_array::<i8>(&target, 0, 4).await?, [0, 20, 30, 0]);

                let range_result: JvmResult<i32> = jvm
                    .invoke_virtual(&file, "com/xce/io/XFile", "read", "([BII)I", (target, i32::MAX, 1))
                    .await;
                let Err(JavaError::JavaException(exception)) = range_result else {
                    panic!("XFile.read accepted an invalid range");
                };
                assert!(jvm.is_instance(&*exception, "java/lang/IndexOutOfBoundsException"));

                let null_data = ClassInstanceRef::<Array<i8>>::new(None);
                let null_result: JvmResult<i32> = jvm.invoke_virtual(&file, "com/xce/io/XFile", "write", "([BII)I", (null_data, 0, 1)).await;
                let Err(JavaError::JavaException(exception)) = null_result else {
                    panic!("XFile.write accepted null");
                };
                assert!(jvm.is_instance(&*exception, "java/lang/NullPointerException"));

                let _: () = jvm.invoke_virtual(&file, "com/xce/io/XFile", "close", "()V", ()).await?;

                Ok(())
            },
        );

        assert!(result.is_ok(), "JVM test failed: {result:?}");
    }

    #[test]
    fn invalid_paths_and_missing_jars_raise_io_exception() {
        let result = run_jvm_test(
            Box::new([Box::new([XFile::as_proto(), FileInputStream::as_proto(), FileOutputStream::as_proto()])]),
            |jvm| async move {
                let write: i32 = jvm.get_static_field("com/xce/io/XFile", "WRITE", "I").await?;
                let traversal: ClassInstanceRef<String> = JavaLangString::from_rust_string(&jvm, "../escape.dat").await?.into();
                let open_result: JvmResult<ClassInstanceRef<XFile>> = jvm
                    .new_class("com/xce/io/XFile", "(Ljava/lang/String;I)V", (traversal, write))
                    .await
                    .map(Into::into);
                let Err(JavaError::JavaException(exception)) = open_result else {
                    panic!("XFile accepted a traversal path");
                };
                assert!(jvm.is_instance(&*exception, "java/io/IOException"));

                let trailing: ClassInstanceRef<String> = JavaLangString::from_rust_string(&jvm, "missing/").await?.into();
                let metadata_result: JvmResult<bool> = jvm
                    .invoke_static("com/xce/io/XFile", "exists", "(Ljava/lang/String;)Z", (trailing,))
                    .await;
                let Err(JavaError::JavaException(exception)) = metadata_result else {
                    panic!("XFile.exists accepted a trailing-slash path");
                };
                assert!(jvm.is_instance(&*exception, "java/io/IOException"));

                let jar: ClassInstanceRef<String> = JavaLangString::from_rust_string(&jvm, "other.jar").await?.into();
                let entry: ClassInstanceRef<String> = JavaLangString::from_rust_string(&jvm, "entry.dat").await?.into();
                let jar_result: JvmResult<ClassInstanceRef<XFile>> = jvm
                    .new_class("com/xce/io/XFile", "(Ljava/lang/String;Ljava/lang/String;)V", (jar, entry))
                    .await
                    .map(Into::into);
                let Err(JavaError::JavaException(exception)) = jar_result else {
                    panic!("XFile opened an entry of a missing JAR");
                };
                assert!(jvm.is_instance(&*exception, "java/io/IOException"));

                Ok(())
            },
        );

        assert!(result.is_ok(), "JVM test failed: {result:?}");
    }

    #[test]
    fn jar_selection_reads_an_entry_of_a_stored_jar() {
        const JAR: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/resource.jar"));

        let result = run_jvm_test(
            Box::new([Box::new([XFile::as_proto(), FileInputStream::as_proto(), FileOutputStream::as_proto()])]),
            |jvm| async move {
                let write: i32 = jvm.get_static_field("com/xce/io/XFile", "WRITE", "I").await?;
                let jar: ClassInstanceRef<String> = JavaLangString::from_rust_string(&jvm, "other.jar").await?.into();
                let output: ClassInstanceRef<XFile> = jvm
                    .new_class("com/xce/io/XFile", "(Ljava/lang/String;I)V", (jar.clone(), write))
                    .await?
                    .into();
                let source = jvm.instantiate_array("B", JAR.len()).await?;
                jvm.store_array(&source, 0, JAR.iter().map(|byte| *byte as i8)).await?;
                let _: i32 = jvm
                    .invoke_virtual(&output, "com/xce/io/XFile", "write", "([BII)I", (source, 0, JAR.len() as i32))
                    .await?;
                let _: () = jvm.invoke_virtual(&output, "com/xce/io/XFile", "close", "()V", ()).await?;

                let entry: ClassInstanceRef<String> = JavaLangString::from_rust_string(&jvm, "data.bin").await?.into();
                let file: ClassInstanceRef<XFile> = jvm
                    .new_class("com/xce/io/XFile", "(Ljava/lang/String;Ljava/lang/String;)V", (jar.clone(), entry))
                    .await?
                    .into();
                assert_eq!(jvm.invoke_virtual::<_, i32>(&file, "com/xce/io/XFile", "available", "()I", ()).await?, 2);
                let target: ClassInstanceRef<Array<i8>> = jvm.instantiate_array("B", 2).await?.into();
                let read: i32 = jvm
                    .invoke_virtual(&file, "com/xce/io/XFile", "read", "([BII)I", (target.clone(), 0, 2))
                    .await?;
                assert_eq!(read, 2);
                assert_eq!(jvm.load_array::<i8>(&target, 0, 2).await?, [7, 8]);

                // The entry is held in `buf`, which makes it seekable.
                let buf: ClassInstanceRef<Array<i8>> = jvm.get_field(&file, "com/xce/io/XFile", "buf", "[B").await?;
                assert_eq!(jvm.load_array::<i8>(&buf, 0, 2).await?, [7, 8]);
                let seek_set: i32 = jvm.get_static_field("com/xce/io/XFile", "SEEK_SET", "I").await?;
                assert_eq!(
                    jvm.invoke_virtual::<_, i32>(&file, "com/xce/io/XFile", "seek", "(II)I", (1, seek_set))
                        .await?,
                    1
                );
                assert_eq!(jvm.invoke_virtual::<_, i32>(&file, "com/xce/io/XFile", "available", "()I", ()).await?, 1);
                let read: i32 = jvm
                    .invoke_virtual(&file, "com/xce/io/XFile", "read", "([BII)I", (target.clone(), 0, 2))
                    .await?;
                assert_eq!(read, 1);
                assert_eq!(jvm.load_array::<i8>(&target, 0, 1).await?, [8]);
                let _: () = jvm.invoke_virtual(&file, "com/xce/io/XFile", "close", "()V", ()).await?;

                let missing: ClassInstanceRef<String> = JavaLangString::from_rust_string(&jvm, "missing.dat").await?.into();
                let missing_result: JvmResult<ClassInstanceRef<XFile>> = jvm
                    .new_class("com/xce/io/XFile", "(Ljava/lang/String;Ljava/lang/String;)V", (jar, missing))
                    .await
                    .map(Into::into);
                let Err(JavaError::JavaException(exception)) = missing_result else {
                    panic!("XFile opened an entry the JAR does not hold");
                };
                assert!(jvm.is_instance(&*exception, "java/io/IOException"));

                Ok(())
            },
        );

        assert!(result.is_ok(), "JVM test failed: {result:?}");
    }

    #[test]
    fn stream_constructors_validate_mode_and_resource_reset_restores_offset() {
        let result = run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |_jvm, system| async move {
            system.filesystem().add_virtual(
                "resource.jar",
                include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/resource.jar")).to_vec(),
            );
            let jvm = JvmSupport::new_jvm(
                &system,
                Some("resource.jar"),
                Box::new([Box::new([XFile::as_proto(), FileInputStream::as_proto(), FileOutputStream::as_proto()])]),
                &[],
                RustJavaJvmImplementation,
            )
            .await
            .unwrap();
            let write: i32 = jvm.get_static_field("com/xce/io/XFile", "WRITE", "I").await?;
            let name: ClassInstanceRef<String> = JavaLangString::from_rust_string(&jvm, "write-only.dat").await?.into();
            let write_only: ClassInstanceRef<XFile> = jvm.new_class("com/xce/io/XFile", "(Ljava/lang/String;I)V", (name, write)).await?.into();
            let available_result: JvmResult<i32> = jvm.invoke_virtual(&write_only, "com/xce/io/XFile", "available", "()I", ()).await;
            let Err(JavaError::JavaException(exception)) = available_result else {
                panic!("write-only XFile reported readable bytes");
            };
            assert!(jvm.is_instance(&*exception, "java/io/IOException"));

            let input_result: JvmResult<ClassInstanceRef<FileInputStream>> = jvm
                .new_class("com/xce/io/FileInputStream", "(Lcom/xce/io/XFile;)V", (write_only.clone(),))
                .await
                .map(Into::into);
            let Err(JavaError::JavaException(exception)) = input_result else {
                panic!("FileInputStream accepted a write-only XFile");
            };
            assert!(jvm.is_instance(&*exception, "java/io/IOException"));

            let one_byte = jvm.instantiate_array("B", 1).await?;
            jvm.store_array(&one_byte, 0, [1_i8]).await?;
            let _: i32 = jvm
                .invoke_virtual(&write_only, "com/xce/io/XFile", "write", "([BII)I", (one_byte, 0, 1))
                .await?;
            let _: () = jvm.invoke_virtual(&write_only, "com/xce/io/XFile", "close", "()V", ()).await?;

            let read: i32 = jvm.get_static_field("com/xce/io/XFile", "READ", "I").await?;
            let name: ClassInstanceRef<String> = JavaLangString::from_rust_string(&jvm, "write-only.dat").await?.into();
            let read_only: ClassInstanceRef<XFile> = jvm.new_class("com/xce/io/XFile", "(Ljava/lang/String;I)V", (name, read)).await?.into();
            let output_result: JvmResult<ClassInstanceRef<FileOutputStream>> = jvm
                .new_class("com/xce/io/FileOutputStream", "(Lcom/xce/io/XFile;)V", (read_only,))
                .await
                .map(Into::into);
            let Err(JavaError::JavaException(exception)) = output_result else {
                panic!("FileOutputStream accepted a read-only XFile");
            };
            assert!(jvm.is_instance(&*exception, "java/io/IOException"));

            let absolute_name = JavaLangString::from_rust_string(&jvm, "/data.bin").await?;
            jvm.new_class("com/xce/io/XFile", "(Ljava/lang/String;I)V", (absolute_name, READ_RESOURCE))
                .await?;

            let name = JavaLangString::from_rust_string(&jvm, "data.bin").await?;
            let resource: ClassInstanceRef<XFile> = jvm
                .new_class("com/xce/io/XFile", "(Ljava/lang/String;I)V", (name, READ_RESOURCE))
                .await?
                .into();
            let buf: ClassInstanceRef<Array<i8>> = jvm.get_field(&resource, "com/xce/io/XFile", "buf", "[B").await?;
            assert_eq!(jvm.load_array::<i8>(&buf, 0, 2).await?, [7, 8]);

            let input: ClassInstanceRef<FileInputStream> = jvm
                .new_class("com/xce/io/FileInputStream", "(Lcom/xce/io/XFile;)V", (resource.clone(),))
                .await?
                .into();
            let _: () = jvm.invoke_virtual(&input, "com/xce/io/FileInputStream", "mark", "(I)V", (2,)).await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&input, "com/xce/io/FileInputStream", "read", "()I", ())
                    .await?,
                7
            );
            assert_eq!(jvm.get_field::<i32>(&resource, "com/xce/io/XFile", "offset", "I").await?, 1);
            let _: () = jvm.invoke_virtual(&input, "com/xce/io/FileInputStream", "reset", "()V", ()).await?;
            assert_eq!(jvm.get_field::<i32>(&resource, "com/xce/io/XFile", "offset", "I").await?, 0);
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&input, "com/xce/io/FileInputStream", "read", "()I", ())
                    .await?,
                7
            );

            Ok(())
        });

        assert!(result.is_ok(), "JVM test failed: {result:?}");
    }
}
