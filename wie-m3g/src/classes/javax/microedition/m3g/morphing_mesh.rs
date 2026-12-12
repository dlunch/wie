use alloc::vec::Vec;

use glam::Vec4;
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::canvas::{ArgbPixel, PixelType};
use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::m3g::{Appearance, IndexBuffer, Mesh, VertexArray, VertexBuffer};

pub struct MorphTarget {
    pub weight: f32,
    pub arrays: Vec<ClassInstanceRef<VertexArray>>,
    pub color: Vec4,
}

// class javax.microedition.m3g.MorphingMesh
#[java_class(name = "javax/microedition/m3g/MorphingMesh", extends = "javax/microedition/m3g/Mesh", public)]
pub struct MorphingMesh {
    #[field(private)]
    targets: ClassInstanceRef<Array<VertexBuffer>>,
    #[field(private)]
    weights: ClassInstanceRef<Array<f32>>,
}

#[java_methods]
impl MorphingMesh {
    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        vertices: ClassInstanceRef<VertexBuffer>,
        targets: ClassInstanceRef<Array<VertexBuffer>>,
        submesh: ClassInstanceRef<IndexBuffer>,
        appearance: ClassInstanceRef<Appearance>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.MorphingMesh::<init>({this:?}, {vertices:?}, {targets:?}, {submesh:?}, {appearance:?})");

        let _: () = jvm
            .invoke_special(
                &this,
                "javax/microedition/m3g/Mesh",
                "<init>",
                "(Ljavax/microedition/m3g/VertexBuffer;Ljavax/microedition/m3g/IndexBuffer;Ljavax/microedition/m3g/Appearance;)V",
                (vertices, submesh, appearance),
            )
            .await?;
        Self::initialize(jvm, &this, targets).await
    }

    #[method(constructor, public)]
    async fn init_submeshes(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        vertices: ClassInstanceRef<VertexBuffer>,
        targets: ClassInstanceRef<Array<VertexBuffer>>,
        submeshes: ClassInstanceRef<Array<IndexBuffer>>,
        appearances: ClassInstanceRef<Array<Appearance>>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.MorphingMesh::<init>({this:?}, {vertices:?}, {targets:?}, {submeshes:?}, {appearances:?})");

        let _: () = jvm
            .invoke_special(
                &this,
                "javax/microedition/m3g/Mesh",
                "<init>",
                "(Ljavax/microedition/m3g/VertexBuffer;[Ljavax/microedition/m3g/IndexBuffer;[Ljavax/microedition/m3g/Appearance;)V",
                (vertices, submeshes, appearances),
            )
            .await?;
        Self::initialize(jvm, &this, targets).await
    }

    async fn initialize(jvm: &Jvm, this: &ClassInstanceRef<Self>, targets: ClassInstanceRef<Array<VertexBuffer>>) -> JvmResult<()> {
        if targets.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "targets").await);
        }
        let count = jvm.array_length(&targets).await?;
        if count == 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "empty targets").await);
        }
        let buffers: Vec<ClassInstanceRef<VertexBuffer>> = jvm.load_array(&targets, 0, count).await?;
        if buffers.iter().any(|buffer| buffer.is_null()) {
            return Err(jvm.exception("java/lang/NullPointerException", "target buffer").await);
        }
        jvm.put_field(
            this,
            "javax/microedition/m3g/MorphingMesh",
            "targets",
            "[Ljavax/microedition/m3g/VertexBuffer;",
            jvm.shallow_clone(&targets)?,
        )
        .await?;
        let weights = jvm.instantiate_array("F", count).await?;
        jvm.put_field(this, "javax/microedition/m3g/MorphingMesh", "weights", "[F", weights).await
    }

    #[method(public)]
    async fn get_morph_target_count(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.MorphingMesh::getMorphTargetCount({this:?})");

        let targets: ClassInstanceRef<Array<VertexBuffer>> = jvm
            .get_field(
                &this,
                "javax/microedition/m3g/MorphingMesh",
                "targets",
                "[Ljavax/microedition/m3g/VertexBuffer;",
            )
            .await?;
        Ok(jvm.array_length(&targets).await? as i32)
    }

    #[method(public)]
    async fn get_morph_target(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        index: i32,
    ) -> JvmResult<ClassInstanceRef<VertexBuffer>> {
        tracing::debug!("javax.microedition.m3g.MorphingMesh::getMorphTarget({this:?}, {index})");

        let targets: ClassInstanceRef<Array<VertexBuffer>> = jvm
            .get_field(
                &this,
                "javax/microedition/m3g/MorphingMesh",
                "targets",
                "[Ljavax/microedition/m3g/VertexBuffer;",
            )
            .await?;
        if index as usize >= jvm.array_length(&targets).await? {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "morph target").await);
        }
        Ok(jvm.load_array(&targets, index as usize, 1).await?.remove(0))
    }

    #[method(public)]
    async fn set_weights(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, weights: ClassInstanceRef<Array<f32>>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.MorphingMesh::setWeights({this:?}, {weights:?})");

        let storage: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/MorphingMesh", "weights", "[F").await?;
        Self::copy_weights(jvm, &weights, &storage, jvm.array_length(&storage).await?).await
    }

    #[method(public)]
    async fn get_weights(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, weights: ClassInstanceRef<Array<f32>>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.MorphingMesh::getWeights({this:?}, {weights:?})");

        let storage: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/MorphingMesh", "weights", "[F").await?;
        Self::copy_weights(jvm, &storage, &weights, jvm.array_length(&storage).await?).await
    }

    async fn copy_weights(jvm: &Jvm, src: &ClassInstanceRef<Array<f32>>, dst: &ClassInstanceRef<Array<f32>>, count: usize) -> JvmResult<()> {
        if src.is_null() || dst.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "weights").await);
        }
        if jvm.array_length(src).await? < count || jvm.array_length(dst).await? < count {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "weights length").await);
        }
        let values: Vec<f32> = jvm.load_array(src, 0, count).await?;
        jvm.store_array(dst, 0, values).await
    }

    pub async fn targets(jvm: &Jvm, mesh: &ClassInstanceRef<Mesh>, base: &ClassInstanceRef<VertexBuffer>) -> JvmResult<Vec<MorphTarget>> {
        let targets: ClassInstanceRef<Array<VertexBuffer>> = jvm
            .get_field(
                mesh,
                "javax/microedition/m3g/MorphingMesh",
                "targets",
                "[Ljavax/microedition/m3g/VertexBuffer;",
            )
            .await?;
        let storage: ClassInstanceRef<Array<f32>> = jvm.get_field(mesh, "javax/microedition/m3g/MorphingMesh", "weights", "[F").await?;
        let count = jvm.array_length(&targets).await?;
        let buffers: Vec<ClassInstanceRef<VertexBuffer>> = jvm.load_array(&targets, 0, count).await?;
        let weights: Vec<f32> = jvm.load_array(&storage, 0, count).await?;
        let mut result: Vec<MorphTarget> = Vec::with_capacity(count);
        // Buffers can be edited after construction. Check even attributes unused by this appearance.
        for (buffer, weight) in buffers.iter().zip(weights) {
            let attributes: ClassInstanceRef<Array<VertexArray>> = jvm
                .get_field(
                    buffer,
                    "javax/microedition/m3g/VertexBuffer",
                    "attributes",
                    "[Ljavax/microedition/m3g/VertexArray;",
                )
                .await?;
            let arrays: Vec<ClassInstanceRef<VertexArray>> = jvm.load_array(&attributes, 0, VertexBuffer::COLOR + 1).await?;
            for (slot, array) in arrays.iter().enumerate() {
                if let Some(first) = result.first()
                    && first.arrays[slot].is_null() != array.is_null()
                {
                    return Err(jvm.exception("java/lang/IllegalStateException", "inconsistent morph targets").await);
                }
                if array.is_null() {
                    continue;
                }
                let original = VertexBuffer::array(jvm, base, slot).await?;
                if original.is_null() {
                    return Err(jvm.exception("java/lang/IllegalStateException", "missing base attribute").await);
                }
                for field in ["count", "components", "componentSize"] {
                    let expected: i32 = jvm.get_field(&original, "javax/microedition/m3g/VertexArray", field, "I").await?;
                    if expected != jvm.get_field::<i32>(array, "javax/microedition/m3g/VertexArray", field, "I").await? {
                        return Err(jvm.exception("java/lang/IllegalStateException", "morph attribute dimensions").await);
                    }
                }
            }
            let argb: i32 = jvm.get_field(buffer, "javax/microedition/m3g/VertexBuffer", "defaultColor", "I").await?;
            result.push(MorphTarget {
                weight,
                arrays,
                color: ArgbPixel::to_color(argb as u32).into(),
            });
        }
        Ok(result)
    }
}
