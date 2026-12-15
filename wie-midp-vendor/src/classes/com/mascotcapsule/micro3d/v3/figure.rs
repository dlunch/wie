use alloc::vec::Vec;

use bytemuck::{cast_slice, pod_collect_to_vec};
use glam::DAffine3;
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;
use wie_micro3d::{fixed::Affine, mbac::Model, mtra::Frame, pose::pose};

use crate::classes::com::mascotcapsule::micro3d::v3::{ActionTable, Texture};

// class com.mascotcapsule.micro3d.v3.Figure
#[java_class(name = "com/mascotcapsule/micro3d/v3/Figure", public)]
pub struct Figure {
    // The MBAC file; null after dispose.
    #[field(private)]
    mbac: ClassInstanceRef<Array<i8>>,
    #[field(private)]
    texture: ClassInstanceRef<Texture>,
    // The bones' transforms from the last setPosture, as the ints of `Affine`s; null for the bind pose.
    #[field(private)]
    posture: ClassInstanceRef<Array<i32>>,
}

#[java_methods]
impl Figure {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, name: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Figure::<init>({this:?}, {name:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        let bytes = super::resource(jvm, &name).await?;
        if Model::parse(&bytes).is_none() {
            return Err(jvm.exception("java/lang/RuntimeException", "model data").await);
        }
        let mbac = jvm.instantiate_array("B", bytes.len()).await?;
        jvm.store_array(&mbac, 0, cast_slice::<u8, i8>(&bytes).iter().copied()).await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Figure", "mbac", "[B", mbac).await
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
    async fn set_texture(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, t: ClassInstanceRef<Texture>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Figure::setTexture({this:?}, {t:?})");

        if t.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "texture").await);
        }
        let is_for_model: bool = jvm.get_field(&t, "com/mascotcapsule/micro3d/v3/Texture", "isForModel", "Z").await?;
        if !is_for_model {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "environment map").await);
        }
        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/Figure",
            "texture",
            "Lcom/mascotcapsule/micro3d/v3/Texture;",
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
        let action = animation
            .as_ref()
            .zip(usize::try_from(action).ok())
            .and_then(|(animation, action)| animation.actions.get(action));
        let Some(action) = action else {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "action").await);
        };
        let Some(model) = Self::model(jvm, &this).await? else {
            return Ok(());
        };
        // The pose is computed now, so later changes to the action table do not move the figure.
        let posture: Vec<Affine> = pose(&model.bones, Some(action), Frame(frame)).into_iter().map(Affine::from).collect();
        let ints: &[i32] = cast_slice(&posture);
        let array = jvm.instantiate_array("I", ints.len()).await?;
        jvm.store_array(&array, 0, ints.iter().copied()).await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Figure", "posture", "[I", array).await
    }

    /// The model with its bones posed and the texture set for it, or None after dispose.
    pub async fn posed_model(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Option<(Model, Vec<DAffine3>, ClassInstanceRef<Texture>)>> {
        let Some(model) = Self::model(jvm, this).await? else {
            return Ok(None);
        };
        let posture: ClassInstanceRef<Array<i32>> = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Figure", "posture", "[I").await?;
        let posture = if posture.is_null() {
            pose(&model.bones, None, Frame(0))
        } else {
            let ints: Vec<i32> = jvm.load_array(&posture, 0, jvm.array_length(&posture).await?).await?;
            pod_collect_to_vec::<_, Affine>(&ints).into_iter().map(DAffine3::from).collect()
        };
        let texture = jvm
            .get_field(
                this,
                "com/mascotcapsule/micro3d/v3/Figure",
                "texture",
                "Lcom/mascotcapsule/micro3d/v3/Texture;",
            )
            .await?;
        Ok(Some((model, posture, texture)))
    }

    async fn model(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Option<Model>> {
        let mbac: ClassInstanceRef<Array<i8>> = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Figure", "mbac", "[B").await?;
        if mbac.is_null() {
            return Ok(None);
        }
        let bytes: Vec<i8> = jvm.load_array(&mbac, 0, jvm.array_length(&mbac).await?).await?;
        Ok(Model::parse(cast_slice(&bytes)))
    }
}
