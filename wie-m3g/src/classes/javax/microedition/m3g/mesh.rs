use alloc::{vec, vec::Vec};

use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::m3g::{Appearance, IndexBuffer, VertexBuffer};

// class javax.microedition.m3g.Mesh
#[java_class(name = "javax/microedition/m3g/Mesh", extends = "javax/microedition/m3g/Node", public)]
pub struct Mesh {
    #[field(private)]
    vertices: ClassInstanceRef<VertexBuffer>,
    #[field(private)]
    indices: ClassInstanceRef<Array<IndexBuffer>>,
    #[field(private)]
    appearances: ClassInstanceRef<Array<Appearance>>,
}

#[java_methods]
impl Mesh {
    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        vertices: ClassInstanceRef<VertexBuffer>,
        submesh: ClassInstanceRef<IndexBuffer>,
        appearance: ClassInstanceRef<Appearance>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Mesh::<init>({this:?}, {vertices:?}, {submesh:?}, {appearance:?})");

        Self::initialize(jvm, &this, vertices, vec![submesh], vec![appearance]).await
    }

    #[method(constructor, public)]
    async fn init_submeshes(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        vertices: ClassInstanceRef<VertexBuffer>,
        submeshes: ClassInstanceRef<Array<IndexBuffer>>,
        appearances: ClassInstanceRef<Array<Appearance>>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Mesh::<init>({this:?}, {vertices:?}, {submeshes:?}, {appearances:?})");

        if submeshes.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "submeshes").await);
        }
        let count = jvm.array_length(&submeshes).await?;
        if count == 0 || (!appearances.is_null() && jvm.array_length(&appearances).await? < count) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "submesh count").await);
        }
        let indices = jvm.load_array(&submeshes, 0, count).await?;
        let appearances = if appearances.is_null() {
            vec![ClassInstanceRef::new(None); count]
        } else {
            jvm.load_array(&appearances, 0, count).await?
        };
        Self::initialize(jvm, &this, vertices, indices, appearances).await
    }

    async fn initialize(
        jvm: &Jvm,
        this: &ClassInstanceRef<Self>,
        vertices: ClassInstanceRef<VertexBuffer>,
        indices: Vec<ClassInstanceRef<IndexBuffer>>,
        appearances: Vec<ClassInstanceRef<Appearance>>,
    ) -> JvmResult<()> {
        let _: () = jvm.invoke_special(this, "javax/microedition/m3g/Node", "<init>", "()V", ()).await?;
        if vertices.is_null() || indices.iter().any(|v| v.is_null()) {
            return Err(jvm.exception("java/lang/NullPointerException", "vertices or submesh").await);
        }
        let index_buffer_array = jvm.instantiate_array("Ljavax/microedition/m3g/IndexBuffer;", indices.len()).await?;
        jvm.store_array(&index_buffer_array, 0, indices).await?;
        let appearance_array = jvm.instantiate_array("Ljavax/microedition/m3g/Appearance;", appearances.len()).await?;
        jvm.store_array(&appearance_array, 0, appearances).await?;
        jvm.put_field(
            this,
            "javax/microedition/m3g/Mesh",
            "vertices",
            "Ljavax/microedition/m3g/VertexBuffer;",
            vertices,
        )
        .await?;
        jvm.put_field(
            this,
            "javax/microedition/m3g/Mesh",
            "indices",
            "[Ljavax/microedition/m3g/IndexBuffer;",
            index_buffer_array,
        )
        .await?;
        jvm.put_field(
            this,
            "javax/microedition/m3g/Mesh",
            "appearances",
            "[Ljavax/microedition/m3g/Appearance;",
            appearance_array,
        )
        .await
    }

    #[method(public)]
    async fn set_appearance(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        index: i32,
        appearance: ClassInstanceRef<Appearance>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Mesh::setAppearance({this:?}, {index}, {appearance:?})");

        let items: ClassInstanceRef<Array<Appearance>> = jvm
            .get_field(
                &this,
                "javax/microedition/m3g/Mesh",
                "appearances",
                "[Ljavax/microedition/m3g/Appearance;",
            )
            .await?;
        if index as usize >= jvm.array_length(&items).await? {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "submesh").await);
        }
        jvm.store_array(&items, index as usize, [appearance]).await
    }

    #[method(public)]
    async fn get_submesh_count(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Mesh::getSubmeshCount({this:?})");

        let items: ClassInstanceRef<Array<IndexBuffer>> = jvm
            .get_field(&this, "javax/microedition/m3g/Mesh", "indices", "[Ljavax/microedition/m3g/IndexBuffer;")
            .await?;
        Ok(jvm.array_length(&items).await? as i32)
    }

    #[method(public)]
    async fn get_appearance(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, index: i32) -> JvmResult<ClassInstanceRef<Appearance>> {
        tracing::debug!("javax.microedition.m3g.Mesh::getAppearance({this:?}, {index})");

        let items: ClassInstanceRef<Array<Appearance>> = jvm
            .get_field(
                &this,
                "javax/microedition/m3g/Mesh",
                "appearances",
                "[Ljavax/microedition/m3g/Appearance;",
            )
            .await?;
        if index as usize >= jvm.array_length(&items).await? {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "submesh").await);
        }
        Ok(jvm.load_array(&items, index as usize, 1).await?.remove(0))
    }

    #[method(public)]
    async fn get_index_buffer(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        index: i32,
    ) -> JvmResult<ClassInstanceRef<IndexBuffer>> {
        tracing::debug!("javax.microedition.m3g.Mesh::getIndexBuffer({this:?}, {index})");

        let items: ClassInstanceRef<Array<IndexBuffer>> = jvm
            .get_field(&this, "javax/microedition/m3g/Mesh", "indices", "[Ljavax/microedition/m3g/IndexBuffer;")
            .await?;
        if index as usize >= jvm.array_length(&items).await? {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "submesh").await);
        }
        Ok(jvm.load_array(&items, index as usize, 1).await?.remove(0))
    }

    #[method(public)]
    async fn get_vertex_buffer(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<VertexBuffer>> {
        tracing::debug!("javax.microedition.m3g.Mesh::getVertexBuffer({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Mesh", "vertices", "Ljavax/microedition/m3g/VertexBuffer;")
            .await
    }
}
