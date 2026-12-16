mod action_table;
mod affine_trans;
mod effect_3d;
mod figure;
mod figure_layout;
mod graphics_3d;
mod light;
mod texture;
mod vector_3d;

pub use {
    action_table::ActionTable, affine_trans::AffineTrans, effect_3d::Effect3D, figure::Figure, figure_layout::FigureLayout, graphics_3d::Graphics3D,
    light::Light, texture::Texture, vector_3d::Vector3D,
};

use alloc::vec::Vec;

use jvm::{
    ClassInstanceRef, Jvm, Result as JvmResult,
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
