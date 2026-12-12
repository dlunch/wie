use alloc::vec::Vec;

use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::m3g::TriangleStripArray;

// abstract class javax.microedition.m3g.IndexBuffer
#[java_class(
    name = "javax/microedition/m3g/IndexBuffer",
    extends = "javax/microedition/m3g/Object3D",
    public,
    abstract
)]
pub struct IndexBuffer;

#[java_methods]
impl IndexBuffer {
    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.IndexBuffer::<init>({this:?})");

        jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await
    }

    #[method(public)]
    async fn get_index_count(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.IndexBuffer::getIndexCount({this:?})");

        let lengths: ClassInstanceRef<Array<i32>> = jvm
            .get_field(&this, "javax/microedition/m3g/TriangleStripArray", "stripLengths", "[I")
            .await?;
        let lengths: Vec<i32> = jvm.load_array(&lengths, 0, jvm.array_length(&lengths).await?).await?;
        Ok(lengths.iter().map(|length| (length - 2) * 3).sum())
    }

    #[method(public)]
    async fn get_indices(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, indices: ClassInstanceRef<Array<i32>>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.IndexBuffer::getIndices({this:?}, {indices:?})");

        if indices.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "indices").await);
        }
        let triangles = TriangleStripArray::triangles(jvm, &this, None).await?;
        if jvm.array_length(&indices).await? < triangles.len() * 3 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "indices length").await);
        }
        jvm.store_array(&indices, 0, triangles.into_iter().flatten().map(|index| index as i32))
            .await
    }
}
