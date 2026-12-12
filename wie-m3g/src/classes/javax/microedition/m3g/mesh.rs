use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::m3g::{Appearance, IndexBuffer, VertexBuffer};

// class javax.microedition.m3g.Mesh
#[java_class(name = "javax/microedition/m3g/Mesh", extends = "javax/microedition/m3g/Node", public)]
pub struct Mesh {
    #[field(private)]
    vertices: ClassInstanceRef<VertexBuffer>,
    #[field(private)]
    indices: ClassInstanceRef<IndexBuffer>,
    #[field(private)]
    appearance: ClassInstanceRef<Appearance>,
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

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Node", "<init>", "()V", ()).await?;
        if vertices.is_null() || submesh.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "vertices or submesh").await);
        }
        jvm.put_field(
            &this,
            "javax/microedition/m3g/Mesh",
            "vertices",
            "Ljavax/microedition/m3g/VertexBuffer;",
            vertices,
        )
        .await?;
        jvm.put_field(
            &this,
            "javax/microedition/m3g/Mesh",
            "indices",
            "Ljavax/microedition/m3g/IndexBuffer;",
            submesh,
        )
        .await?;
        jvm.put_field(
            &this,
            "javax/microedition/m3g/Mesh",
            "appearance",
            "Ljavax/microedition/m3g/Appearance;",
            appearance,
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

        if index != 0 {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "submesh").await);
        }
        jvm.put_field(
            &this,
            "javax/microedition/m3g/Mesh",
            "appearance",
            "Ljavax/microedition/m3g/Appearance;",
            appearance,
        )
        .await
    }
}
