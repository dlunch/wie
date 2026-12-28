use alloc::{format, string::String, vec, vec::Vec};
use core::ffi::CStr;

use jvm::{
    Array, ClassInstanceRef, JavaError, Jvm, Result as JvmResult,
    runtime::{JavaIoInputStream, JavaLangString},
};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String as JavaString;

use wie_backend::canvas::{ArgbPixel, PixelType, decode_png};
use wie_jvm_support::{JvmSupport, WieJvmContext};
use wie_m3g_core::reader::{Invalid, ObjectType, Reader};

use crate::classes::javax::microedition::m3g::{Image2D, Object3D};

#[derive(Debug)]
pub enum DecodeError {
    Invalid,
    Java(JavaError),
}

impl From<Invalid> for DecodeError {
    fn from(_: Invalid) -> Self {
        Self::Invalid
    }
}

impl From<JavaError> for DecodeError {
    fn from(error: JavaError) -> Self {
        Self::Java(error)
    }
}

pub type Result<T> = core::result::Result<T, DecodeError>;

// class net.wie.M3GDecoder
#[java_class(name = "net/wie/M3GDecoder", public)]
pub struct M3GDecoder {
    #[field(private)]
    parent: ClassInstanceRef<M3GDecoder>,
    #[field(private)]
    path: ClassInstanceRef<JavaString>,
}

#[java_methods]
impl M3GDecoder {
    #[method(constructor)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        parent: ClassInstanceRef<Self>,
        path: ClassInstanceRef<JavaString>,
    ) -> JvmResult<()> {
        tracing::debug!("net.wie.M3GDecoder::<init>({this:?}, {parent:?}, {path:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.put_field(&this, "net/wie/M3GDecoder", "parent", "Lnet/wie/M3GDecoder;", parent)
            .await?;
        jvm.put_field(&this, "net/wie/M3GDecoder", "path", "Ljava/lang/String;", path).await
    }

    #[method(public, static)]
    async fn decode_bytes(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        data: ClassInstanceRef<Array<i8>>,
        offset: i32,
    ) -> JvmResult<ClassInstanceRef<Array<Object3D>>> {
        tracing::debug!("net.wie.M3GDecoder::decodeBytes({data:?}, {offset})");

        let bytes = Self::finish(jvm, Self::bytes(&data, offset as usize)).await?;
        let result = Self::decode(jvm, ClassInstanceRef::new(None), &bytes).await;
        Self::finish(jvm, result).await
    }

    #[method(public, static)]
    async fn decode_resource(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        name: ClassInstanceRef<JavaString>,
        parent: ClassInstanceRef<Self>,
    ) -> JvmResult<ClassInstanceRef<Array<Object3D>>> {
        tracing::debug!("net.wie.M3GDecoder::decodeResource({name:?}, {parent:?})");

        let name = JavaLangString::to_rust_string(jvm, &name).await?;
        let result = Self::resource(jvm, parent, &name).await;
        Self::finish(jvm, result).await
    }

    pub fn bytes(data: &ClassInstanceRef<Array<i8>>, offset: usize) -> Result<Vec<u8>> {
        let array = data.as_array_instance().ok_or(Invalid)?;
        let mut bytes = vec![0; array.length().checked_sub(offset).ok_or(Invalid)?];
        array.read(offset, &mut bytes)?;
        Ok(bytes)
    }

    pub async fn finish<T>(jvm: &Jvm, result: Result<T>) -> JvmResult<T> {
        match result {
            Ok(value) => Ok(value),
            Err(DecodeError::Java(JavaError::JavaException(e)))
                if jvm.is_instance(&*e, "java/lang/SecurityException") || jvm.is_instance(&*e, "java/lang/Error") =>
            {
                Err(JavaError::JavaException(e))
            }
            Err(err) => {
                tracing::debug!("Invalid M3G or PNG resource: {err:?}");
                Err(jvm.exception("java/io/IOException", "Cannot load M3G or PNG resource").await)
            }
        }
    }

    fn resolve(base: &str, name: &str) -> Result<String> {
        let mut parts = Vec::new();
        let path = if let Some((scheme, path)) = name.split_once(':') {
            if scheme != "resource" {
                return Err(DecodeError::Invalid);
            }
            path
        } else {
            if !name.starts_with('/')
                && let Some((parent, _)) = base.rsplit_once('/')
            {
                parts.extend(parent.split('/').filter(|s| !s.is_empty()));
            }
            name
        };
        for part in path.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                _ => parts.push(part),
            }
        }
        Ok(format!("/{}", parts.join("/")))
    }

    async fn resource(jvm: &Jvm, parent: ClassInstanceRef<Self>, name: &str) -> Result<ClassInstanceRef<Array<Object3D>>> {
        let mut ancestor = parent.clone();
        let mut paths = Vec::new();
        while !ancestor.is_null() {
            let path: ClassInstanceRef<JavaString> = jvm.get_field(&ancestor, "net/wie/M3GDecoder", "path", "Ljava/lang/String;").await?;
            paths.push(JavaLangString::to_rust_string(jvm, &path).await?);
            ancestor = jvm.get_field(&ancestor, "net/wie/M3GDecoder", "parent", "Lnet/wie/M3GDecoder;").await?;
        }
        let path = Self::resolve(paths.first().map_or("", String::as_str), name)?;
        if paths.contains(&path) {
            return Err(DecodeError::Invalid);
        }

        let stream = JvmSupport::open_resource(jvm, &path).await?.ok_or(Invalid)?;
        let bytes = JavaIoInputStream::read_until_end(jvm, &stream).await;
        let closed: JvmResult<()> = jvm.invoke_virtual(&stream, "java/io/InputStream", "close", "()V", ()).await;
        let bytes = bytes?;
        closed?;
        let path = JavaLangString::from_rust_string(jvm, &path).await?;
        let decoder = jvm
            .new_class("net/wie/M3GDecoder", "(Lnet/wie/M3GDecoder;Ljava/lang/String;)V", (parent, path))
            .await?;
        Self::decode(jvm, decoder.into(), &bytes).await
    }

    async fn decode(jvm: &Jvm, decoder: ClassInstanceRef<Self>, data: &[u8]) -> Result<ClassInstanceRef<Array<Object3D>>> {
        // The Loader accepts M3G files and PNG images, and the PNG decoder rejects anything else.
        match Reader::header(data) {
            Ok((file, external)) => Self::m3g_objects(jvm, decoder, file, external).await,
            Err(Invalid) => Self::png_image(jvm, data).await,
        }
    }

    async fn png_image(jvm: &Jvm, data: &[u8]) -> Result<ClassInstanceRef<Array<Object3D>>> {
        let (image, color_type) = decode_png(data).map_err(|_| Invalid)?;
        let format = match (color_type.has_color(), color_type.has_alpha()) {
            (false, false) => Image2D::LUMINANCE,
            (false, true) => Image2D::LUMINANCE_ALPHA,
            (true, false) => Image2D::RGB,
            (true, true) => Image2D::RGBA,
        };
        let pixels = image.colors().into_iter().map(|color| ArgbPixel::from_color(color) as i32).collect();
        let object = Image2D::from_pixels(jvm, format, image.width() as i32, image.height() as i32, pixels).await?;
        let roots = jvm.instantiate_array("Ljavax/microedition/m3g/Object3D;", 1).await?;
        jvm.store_array(&roots, 0, [object]).await?;
        Ok(roots.into())
    }

    async fn m3g_objects(
        jvm: &Jvm,
        decoder: ClassInstanceRef<Self>,
        mut file: Reader<'_>,
        external: bool,
    ) -> Result<ClassInstanceRef<Array<Object3D>>> {
        // Indices 0 and 1 are reserved for null and the file header.
        let mut entries = vec![ClassInstanceRef::<Object3D>::new(None); 2];
        if external {
            let section = file.section()?;
            let mut records = Reader(&section);
            while !records.0.is_empty() {
                if ObjectType::from(records.byte()?) != ObjectType::ExternalReference {
                    return Err(DecodeError::Invalid);
                }
                let path = CStr::from_bytes_until_nul(records.bytes()?)
                    .map_err(|_| Invalid)?
                    .to_str()
                    .map_err(|_| Invalid)?;
                // Data loaded from a byte array has no location to resolve relative names against.
                if decoder.is_null() && !path.contains(':') {
                    return Err(DecodeError::Invalid);
                }
                let name = JavaLangString::from_rust_string(jvm, path).await?;
                let roots: ClassInstanceRef<Array<Object3D>> = jvm
                    .invoke_static(
                        "net/wie/M3GDecoder",
                        "decodeResource",
                        "(Ljava/lang/String;Lnet/wie/M3GDecoder;)[Ljavax/microedition/m3g/Object3D;",
                        (name, decoder.clone()),
                    )
                    .await?;
                let first_root = if jvm.array_length(&roots).await? == 0 {
                    ClassInstanceRef::new(None)
                } else {
                    jvm.load_array(&roots, 0, 1).await?.remove(0)
                };
                entries.push(first_root);
            }
        }
        let initial = jvm.instantiate_array("Ljavax/microedition/m3g/Object3D;", entries.len()).await?;
        jvm.store_array(&initial, 0, entries).await?;
        let objects = jvm
            .new_class("net/wie/M3GObjectDecoder", "([Ljavax/microedition/m3g/Object3D;)V", (initial,))
            .await?;
        while !file.0.is_empty() {
            let section = file.section()?;
            let bytes = jvm.instantiate_array("B", section.len()).await?;
            bytes.as_array_instance().ok_or(Invalid)?.write(0, &section)?;
            let _: () = jvm
                .invoke_virtual(&objects, "net/wie/M3GObjectDecoder", "decodeSection", "([B)V", (bytes,))
                .await?;
        }
        Ok(jvm
            .invoke_virtual(
                &objects,
                "net/wie/M3GObjectDecoder",
                "getRoots",
                "()[Ljavax/microedition/m3g/Object3D;",
                (),
            )
            .await?)
    }
}
