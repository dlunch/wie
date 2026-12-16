use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;
use wie_micro3d::mtra::Animation;

// class com.mascotcapsule.micro3d.v3.ActionTable
#[java_class(name = "com/mascotcapsule/micro3d/v3/ActionTable", public)]
pub struct ActionTable {
    // The MTRA file; null after dispose.
    #[field(private)]
    mtra: ClassInstanceRef<Array<i8>>,
}

#[java_methods]
impl ActionTable {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, b: ClassInstanceRef<Array<i8>>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.ActionTable::<init>({this:?}, {b:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        let Some(bytes) = super::bytes(jvm, &b).await? else {
            return Err(jvm.exception("java/lang/NullPointerException", "b").await);
        };
        if Animation::parse(&bytes).is_none() {
            return Err(jvm.exception("java/lang/RuntimeException", "action data").await);
        }
        // A copy: later changes to the caller's array do not reach the loaded data.
        let mtra = super::byte_array(jvm, &bytes).await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/ActionTable", "mtra", "[B", mtra).await
    }

    #[method(constructor, public)]
    async fn init_with_resource(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, name: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.ActionTable::<init>({this:?}, {name:?})");

        let bytes = super::resource(jvm, &name).await?;
        let b = super::byte_array(jvm, &bytes).await?;
        jvm.invoke_special(&this, "com/mascotcapsule/micro3d/v3/ActionTable", "<init>", "([B)V", (b,))
            .await
    }

    #[method(public, final)]
    async fn dispose(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.ActionTable::dispose({this:?})");

        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/ActionTable",
            "mtra",
            "[B",
            ClassInstanceRef::<Array<i8>>::new(None),
        )
        .await
    }

    #[method(public, final)]
    async fn get_num_frames(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, idx: i32) -> JvmResult<i32> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.ActionTable::getNumFrames({this:?}, {idx})");

        let animation = Self::animation(jvm, &this).await?;
        let Some(action) = animation.as_ref().and_then(|animation| animation.action(idx)) else {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "idx").await);
        };
        Ok(action.last_frame.0)
    }

    #[method(public, final)]
    async fn get_num_actions(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.ActionTable::getNumActions({this:?})");

        let animation = Self::animation(jvm, &this).await?;
        Ok(animation.map_or(0, |animation| animation.actions.len() as i32))
    }

    #[method(public, final)]
    async fn get_num_frame(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, idx: i32) -> JvmResult<i32> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.ActionTable::getNumFrame({this:?}, {idx})");

        jvm.invoke_virtual(&this, "com/mascotcapsule/micro3d/v3/ActionTable", "getNumFrames", "(I)I", (idx,))
            .await
    }

    /// The parsed actions, or None after dispose.
    pub async fn animation(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Option<Animation>> {
        let mtra = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/ActionTable", "mtra", "[B").await?;
        Ok(super::bytes(jvm, &mtra).await?.and_then(|mtra| Animation::parse(&mtra)))
    }
}
