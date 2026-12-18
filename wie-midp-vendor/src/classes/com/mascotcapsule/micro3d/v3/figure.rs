use alloc::vec::Vec;

use glam::DAffine3;
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;
use wie_micro3d::{
    mbac::{Model, PatternMask},
    mtra::Frame,
    pose::pose,
};

use crate::classes::com::mascotcapsule::micro3d::v3::{ActionTable, Texture};

// class com.mascotcapsule.micro3d.v3.Figure
#[java_class(name = "com/mascotcapsule/micro3d/v3/Figure", public)]
pub struct Figure {
    // The MBAC file; null after dispose.
    #[field(private)]
    mbac: ClassInstanceRef<Array<i8>>,
    // Texture k is drawn on the faces of the model's texture index k; null until set.
    #[field(private)]
    textures: ClassInstanceRef<Array<Texture>>,
    // The last setPosture arguments, posed when rendered; actionTable is null for the bind pose.
    #[field(private)]
    actionTable: ClassInstanceRef<ActionTable>,
    #[field(private)]
    action: i32,
    #[field(private)]
    frame: i32,
}

#[java_methods]
impl Figure {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, b: ClassInstanceRef<Array<i8>>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Figure::<init>({this:?}, {b:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        let Some(bytes) = super::bytes(jvm, &b).await? else {
            return Err(jvm.exception("java/lang/NullPointerException", "b").await);
        };
        if Model::parse(&bytes).is_none() {
            return Err(jvm.exception("java/lang/RuntimeException", "model data").await);
        }
        // A copy: later changes to the caller's array do not reach the loaded data.
        let mbac = super::byte_array(jvm, &bytes).await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Figure", "mbac", "[B", mbac).await
    }

    #[method(constructor, public)]
    async fn init_with_resource(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, name: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Figure::<init>({this:?}, {name:?})");

        let bytes = super::resource(jvm, &name).await?;
        let b = super::byte_array(jvm, &bytes).await?;
        jvm.invoke_special(&this, "com/mascotcapsule/micro3d/v3/Figure", "<init>", "([B)V", (b,))
            .await
    }

    #[method(public, final)]
    async fn dispose(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Figure::dispose({this:?})");

        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/Figure",
            "mbac",
            "[B",
            ClassInstanceRef::<Array<i8>>::new(None),
        )
        .await
    }

    #[method(public, final)]
    async fn get_texture(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Texture>> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Figure::getTexture({this:?})");

        let textures = Self::textures(jvm, &this).await?;
        Ok(textures.into_iter().next().unwrap_or(ClassInstanceRef::new(None)))
    }

    #[method(public, final)]
    async fn set_texture(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, t: ClassInstanceRef<Texture>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Figure::setTexture({this:?}, {t:?})");

        let textures = jvm.instantiate_array("Lcom/mascotcapsule/micro3d/v3/Texture;", 1).await?;
        jvm.store_array(&textures, 0, [t]).await?;
        jvm.invoke_virtual(
            &this,
            "com/mascotcapsule/micro3d/v3/Figure",
            "setTexture",
            "([Lcom/mascotcapsule/micro3d/v3/Texture;)V",
            (textures,),
        )
        .await
    }

    #[method(public, final, name = "setTexture")]
    async fn set_textures(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, t: ClassInstanceRef<Array<Texture>>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Figure::setTexture({this:?}, {t:?})");

        if t.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "t").await);
        }
        let textures: Vec<ClassInstanceRef<Texture>> = jvm.load_array(&t, 0, jvm.array_length(&t).await?).await?;
        for texture in &textures {
            if texture.is_null() {
                return Err(jvm.exception("java/lang/NullPointerException", "t").await);
            }
            if !Texture::is_for_model(jvm, texture).await? {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "environment map").await);
            }
        }
        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/Figure",
            "textures",
            "[Lcom/mascotcapsule/micro3d/v3/Texture;",
            t,
        )
        .await
    }

    #[method(public, final)]
    async fn set_posture(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        act: ClassInstanceRef<ActionTable>,
        action: i32,
        frame: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Figure::setPosture({this:?}, {act:?}, {action}, {frame:#x})");

        if act.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "act").await);
        }
        let animation = ActionTable::animation(jvm, &act).await?;
        if animation.as_ref().and_then(|animation| animation.action(action)).is_none() {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "action").await);
        }
        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/Figure",
            "actionTable",
            "Lcom/mascotcapsule/micro3d/v3/ActionTable;",
            act,
        )
        .await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Figure", "action", "I", action).await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Figure", "frame", "I", frame).await
    }

    /// The model with its bones posed and the patterns its action shows, or None after dispose; a disposed action
    /// table gives the bind pose and the base pattern.
    pub async fn posed_model(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Option<(Model, Vec<DAffine3>, PatternMask)>> {
        let Some(model) = Self::model(jvm, this).await? else {
            return Ok(None);
        };
        let act: ClassInstanceRef<ActionTable> = jvm
            .get_field(
                this,
                "com/mascotcapsule/micro3d/v3/Figure",
                "actionTable",
                "Lcom/mascotcapsule/micro3d/v3/ActionTable;",
            )
            .await?;
        let animation = if act.is_null() { None } else { ActionTable::animation(jvm, &act).await? };
        let action: i32 = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Figure", "action", "I").await?;
        let frame: i32 = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Figure", "frame", "I").await?;
        let action = animation.as_ref().and_then(|animation| animation.action(action));
        let posture = pose(&model.bones, action, Frame(frame));
        let patterns = action.map_or(PatternMask::BASE, |action| action.patterns(Frame(frame)));
        Ok(Some((model, posture, patterns)))
    }

    /// The textures of the model's texture indices; empty until set.
    pub async fn textures(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Vec<ClassInstanceRef<Texture>>> {
        let textures: ClassInstanceRef<Array<Texture>> = jvm
            .get_field(
                this,
                "com/mascotcapsule/micro3d/v3/Figure",
                "textures",
                "[Lcom/mascotcapsule/micro3d/v3/Texture;",
            )
            .await?;
        if textures.is_null() {
            return Ok(Vec::new());
        }
        jvm.load_array(&textures, 0, jvm.array_length(&textures).await?).await
    }

    async fn model(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Option<Model>> {
        let mbac = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Figure", "mbac", "[B").await?;
        Ok(super::bytes(jvm, &mbac).await?.and_then(|mbac| Model::parse(&mbac)))
    }
}
