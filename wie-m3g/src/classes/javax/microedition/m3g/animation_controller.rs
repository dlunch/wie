use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class javax.microedition.m3g.AnimationController
#[java_class(name = "javax/microedition/m3g/AnimationController", extends = "javax/microedition/m3g/Object3D", public)]
pub struct AnimationController {
    #[field(private)]
    start: i32,
    #[field(private)]
    end: i32,
    #[field(private)]
    weight: f32,
    #[field(private)]
    speed: f32,
    #[field(private)]
    refWorldTime: i32,
    #[field(private)]
    refSequenceTime: f32,
}

#[java_methods]
impl AnimationController {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.AnimationController::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await?;
        jvm.put_field(&this, "javax/microedition/m3g/AnimationController", "weight", "F", 1.0f32)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/AnimationController", "speed", "F", 1.0f32)
            .await
    }

    #[method(public)]
    async fn set_active_interval(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, start: i32, end: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.AnimationController::setActiveInterval({this:?}, {start}, {end})");

        if start > end {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "active interval").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/AnimationController", "start", "I", start)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/AnimationController", "end", "I", end).await
    }

    #[method(public)]
    async fn get_active_interval_start(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.AnimationController::getActiveIntervalStart({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/AnimationController", "start", "I").await
    }

    #[method(public)]
    async fn get_active_interval_end(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.AnimationController::getActiveIntervalEnd({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/AnimationController", "end", "I").await
    }

    #[method(public)]
    async fn set_speed(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, speed: f32, world_time: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.AnimationController::setSpeed({this:?}, {speed}, {world_time})");

        let position = Self::position(jvm, &this, world_time).await?;
        let _: () = jvm
            .invoke_virtual(
                &this,
                "javax/microedition/m3g/AnimationController",
                "setPosition",
                "(FI)V",
                (position, world_time),
            )
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/AnimationController", "speed", "F", speed)
            .await
    }

    #[method(public)]
    async fn get_speed(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.AnimationController::getSpeed({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/AnimationController", "speed", "F").await
    }

    #[method(public)]
    async fn set_position(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, sequence_time: f32, world_time: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.AnimationController::setPosition({this:?}, {sequence_time}, {world_time})");

        jvm.put_field(&this, "javax/microedition/m3g/AnimationController", "refSequenceTime", "F", sequence_time)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/AnimationController", "refWorldTime", "I", world_time)
            .await
    }

    #[method(public)]
    async fn get_position(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, world_time: i32) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.AnimationController::getPosition({this:?}, {world_time})");

        Self::position(jvm, &this, world_time).await
    }

    pub async fn position(jvm: &Jvm, this: &ClassInstanceRef<Self>, time: i32) -> JvmResult<f32> {
        let world: i32 = jvm
            .get_field(this, "javax/microedition/m3g/AnimationController", "refWorldTime", "I")
            .await?;
        let sequence: f32 = jvm
            .get_field(this, "javax/microedition/m3g/AnimationController", "refSequenceTime", "F")
            .await?;
        let speed: f32 = jvm.get_field(this, "javax/microedition/m3g/AnimationController", "speed", "F").await?;
        Ok(sequence + speed * (i64::from(time) - i64::from(world)) as f32)
    }

    #[method(public)]
    async fn get_ref_world_time(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.AnimationController::getRefWorldTime({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/AnimationController", "refWorldTime", "I")
            .await
    }

    #[method(public)]
    async fn set_weight(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, weight: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.AnimationController::setWeight({this:?}, {weight})");

        if weight < 0.0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "weight").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/AnimationController", "weight", "F", weight)
            .await
    }

    #[method(public)]
    async fn get_weight(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.AnimationController::getWeight({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/AnimationController", "weight", "F").await
    }
}
