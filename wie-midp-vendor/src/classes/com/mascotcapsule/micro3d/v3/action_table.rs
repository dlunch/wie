use alloc::vec::Vec;

use bytemuck::cast_slice;
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_jvm_support::WieJvmContext;
use wie_micro3d::mtra::{Animation, Frame};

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
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, name: ClassInstanceRef<String>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.ActionTable::<init>({this:?}, {name:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        let bytes = super::resource(jvm, &name).await?;
        if Animation::parse(&bytes).is_none() {
            return Err(jvm.exception("java/lang/RuntimeException", "action data").await);
        }
        let mtra = jvm.instantiate_array("B", bytes.len()).await?;
        jvm.store_array(&mtra, 0, cast_slice::<u8, i8>(&bytes).iter().copied()).await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/ActionTable", "mtra", "[B", mtra).await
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
        let action = animation
            .as_ref()
            .zip(usize::try_from(idx).ok())
            .and_then(|(animation, idx)| animation.actions.get(idx));
        let Some(action) = action else {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "idx").await);
        };
        // The maximum frame value, in setPosture's units (programming manual §4.3.2).
        Ok(Frame::new(action.frame_count).0)
    }

    /// The parsed actions, or None after dispose.
    pub async fn animation(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Option<Animation>> {
        let mtra: ClassInstanceRef<Array<i8>> = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/ActionTable", "mtra", "[B").await?;
        if mtra.is_null() {
            return Ok(None);
        }
        let bytes: Vec<i8> = jvm.load_array(&mtra, 0, jvm.array_length(&mtra).await?).await?;
        Ok(Animation::parse(cast_slice(&bytes)))
    }
}
