mod action_table;
mod affine_trans;
mod effect_3d;
mod figure;
mod figure_layout;
mod graphics_3d;
mod light;
mod texture;
mod util_3d;
mod vector_3d;

pub use {
    action_table::ActionTable, affine_trans::AffineTrans, effect_3d::Effect3D, figure::Figure, figure_layout::FigureLayout, graphics_3d::Graphics3D,
    light::Light, texture::Texture, util_3d::Util3D, vector_3d::Vector3D,
};

use alloc::vec::Vec;

use bytemuck::{cast_slice, cast_vec};
use jvm::{
    Array, ClassInstanceRef, Jvm, Result as JvmResult,
    runtime::{JavaIoInputStream, JavaLangString},
};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::JvmSupport;

/// The bytes of the JAR resource `name`, which the data classes' `(String)` constructors load.
async fn resource(jvm: &Jvm, name: &ClassInstanceRef<String>) -> JvmResult<Vec<u8>> {
    if name.is_null() {
        return Err(jvm.exception("java/lang/NullPointerException", "name").await);
    }
    let name = JavaLangString::to_rust_string(jvm, name).await?;
    let Some(stream) = JvmSupport::open_resource(jvm, &name).await? else {
        return Err(jvm.exception("java/io/IOException", "Resource not found").await);
    };
    JavaIoInputStream::read_until_end(jvm, &stream).await
}

async fn byte_array(jvm: &Jvm, bytes: &[u8]) -> JvmResult<ClassInstanceRef<Array<i8>>> {
    let array = jvm.instantiate_array("B", bytes.len()).await?;
    jvm.store_array(&array, 0, cast_slice::<u8, i8>(bytes).iter().copied()).await?;
    Ok(array.into())
}

/// The array's bytes, or None for null.
async fn bytes(jvm: &Jvm, array: &ClassInstanceRef<Array<i8>>) -> JvmResult<Option<Vec<u8>>> {
    if array.is_null() {
        return Ok(None);
    }
    let bytes: Vec<i8> = jvm.load_array(array, 0, jvm.array_length(array).await?).await?;
    Ok(Some(cast_vec(bytes)))
}
