use alloc::vec::Vec;

use glam::Vec4;
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_m3g_core::animation::{Interpolation, Keyframes, RepeatMode};

// class javax.microedition.m3g.KeyframeSequence
#[java_class(name = "javax/microedition/m3g/KeyframeSequence", extends = "javax/microedition/m3g/Object3D", public)]
pub struct KeyframeSequence {
    #[field(public, static, final)]
    LINEAR: i32,
    #[field(public, static, final)]
    SLERP: i32,
    #[field(public, static, final)]
    SPLINE: i32,
    #[field(public, static, final)]
    SQUAD: i32,
    #[field(public, static, final)]
    STEP: i32,
    #[field(public, static, final)]
    CONSTANT: i32,
    #[field(public, static, final)]
    LOOP: i32,
    #[field(private)]
    components: i32,
    #[field(private)]
    interpolation: i32,
    #[field(private)]
    repeatMode: i32,
    #[field(private)]
    first: i32,
    #[field(private)]
    last: i32,
    #[field(private)]
    duration: i32,
    #[field(private)]
    times: ClassInstanceRef<Array<i32>>,
    #[field(private)]
    values: ClassInstanceRef<Array<f32>>,
}

#[java_methods]
impl KeyframeSequence {
    pub const LINEAR: i32 = Interpolation::Linear as i32;
    pub const SLERP: i32 = Interpolation::Slerp as i32;
    pub const SPLINE: i32 = Interpolation::Spline as i32;
    pub const SQUAD: i32 = Interpolation::Squad as i32;
    pub const STEP: i32 = Interpolation::Step as i32;
    pub const CONSTANT: i32 = RepeatMode::Constant as i32;
    pub const LOOP: i32 = RepeatMode::Loop as i32;

    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.KeyframeSequence::<clinit>()");

        jvm.put_static_field("javax/microedition/m3g/KeyframeSequence", "LINEAR", "I", Self::LINEAR)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/KeyframeSequence", "SLERP", "I", Self::SLERP)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/KeyframeSequence", "SPLINE", "I", Self::SPLINE)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/KeyframeSequence", "SQUAD", "I", Self::SQUAD)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/KeyframeSequence", "STEP", "I", Self::STEP)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/KeyframeSequence", "CONSTANT", "I", Self::CONSTANT)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/KeyframeSequence", "LOOP", "I", Self::LOOP)
            .await?;
        Ok(())
    }

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, count: i32, components: i32, interpolation: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.KeyframeSequence::<init>({this:?}, {count}, {components}, {interpolation})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await?;
        if count < 1
            || components < 1
            || !(Self::LINEAR..=Self::STEP).contains(&interpolation)
            || (matches!(interpolation, Self::SLERP | Self::SQUAD) && components != 4)
        {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "keyframe sequence").await);
        }
        let times = jvm.instantiate_array("I", count as usize).await?;
        let Some(length) = count.checked_mul(components) else {
            return Err(jvm.exception("java/lang/OutOfMemoryError", "keyframe array size").await);
        };
        let values = jvm.instantiate_array("F", length as usize).await?;
        jvm.put_field(&this, "javax/microedition/m3g/KeyframeSequence", "times", "[I", times)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/KeyframeSequence", "values", "[F", values)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/KeyframeSequence", "components", "I", components)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/KeyframeSequence", "last", "I", count - 1)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/KeyframeSequence", "interpolation", "I", interpolation)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/KeyframeSequence", "repeatMode", "I", Self::CONSTANT)
            .await
    }

    #[method(public)]
    async fn get_component_count(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.KeyframeSequence::getComponentCount({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/KeyframeSequence", "components", "I").await
    }

    #[method(public)]
    async fn get_keyframe_count(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.KeyframeSequence::getKeyframeCount({this:?})");

        let times: ClassInstanceRef<Array<i32>> = jvm.get_field(&this, "javax/microedition/m3g/KeyframeSequence", "times", "[I").await?;
        Ok(jvm.array_length(&times).await? as i32)
    }

    #[method(public)]
    async fn get_interpolation_type(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.KeyframeSequence::getInterpolationType({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/KeyframeSequence", "interpolation", "I")
            .await
    }

    async fn keyframe_storage(
        jvm: &Jvm,
        this: &ClassInstanceRef<Self>,
        index: i32,
        value: &ClassInstanceRef<Array<f32>>,
    ) -> JvmResult<(ClassInstanceRef<Array<i32>>, ClassInstanceRef<Array<f32>>, usize)> {
        let times: ClassInstanceRef<Array<i32>> = jvm.get_field(this, "javax/microedition/m3g/KeyframeSequence", "times", "[I").await?;
        if index as usize >= jvm.array_length(&times).await? {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "keyframe index").await);
        }
        let components = jvm
            .get_field::<i32>(this, "javax/microedition/m3g/KeyframeSequence", "components", "I")
            .await? as usize;
        if !value.is_null() && jvm.array_length(value).await? < components {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "keyframe value").await);
        }
        let values = jvm.get_field(this, "javax/microedition/m3g/KeyframeSequence", "values", "[F").await?;
        Ok((times, values, components))
    }

    #[method(public)]
    async fn set_keyframe(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        index: i32,
        time: i32,
        value: ClassInstanceRef<Array<f32>>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.KeyframeSequence::setKeyframe({this:?}, {index}, {time}, {value:?})");

        if value.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "value").await);
        }
        if time < 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "keyframe time").await);
        }
        let (times, values, size) = Self::keyframe_storage(jvm, &this, index, &value).await?;
        let mut data: Vec<f32> = jvm.load_array(&value, 0, size).await?;
        let interpolation: i32 = jvm
            .get_field(&this, "javax/microedition/m3g/KeyframeSequence", "interpolation", "I")
            .await?;
        if matches!(interpolation, Self::SLERP | Self::SQUAD) {
            let quaternion = Vec4::from_slice(&data).normalize_or(Vec4::W);
            data.copy_from_slice(&quaternion.to_array());
        }
        jvm.store_array(&times, index as usize, [time]).await?;
        jvm.store_array(&values, index as usize * size, data).await
    }

    #[method(public)]
    async fn get_keyframe(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        index: i32,
        value: ClassInstanceRef<Array<f32>>,
    ) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.KeyframeSequence::getKeyframe({this:?}, {index}, {value:?})");

        let (times, values, size) = Self::keyframe_storage(jvm, &this, index, &value).await?;
        if !value.is_null() {
            let data: Vec<f32> = jvm.load_array(&values, index as usize * size, size).await?;
            jvm.store_array(&value, 0, data).await?;
        }
        Ok(jvm.load_array(&times, index as usize, 1).await?.remove(0))
    }

    #[method(public)]
    async fn set_valid_range(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, first: i32, last: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.KeyframeSequence::setValidRange({this:?}, {first}, {last})");

        let times: ClassInstanceRef<Array<i32>> = jvm.get_field(&this, "javax/microedition/m3g/KeyframeSequence", "times", "[I").await?;
        let count = jvm.array_length(&times).await?;
        if first as usize >= count || last as usize >= count {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "keyframe range").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/KeyframeSequence", "first", "I", first)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/KeyframeSequence", "last", "I", last).await
    }

    #[method(public)]
    async fn get_valid_range_first(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.KeyframeSequence::getValidRangeFirst({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/KeyframeSequence", "first", "I").await
    }

    #[method(public)]
    async fn get_valid_range_last(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.KeyframeSequence::getValidRangeLast({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/KeyframeSequence", "last", "I").await
    }

    #[method(public)]
    async fn set_duration(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, duration: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.KeyframeSequence::setDuration({this:?}, {duration})");

        if duration <= 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "duration").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/KeyframeSequence", "duration", "I", duration)
            .await
    }

    #[method(public)]
    async fn get_duration(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.KeyframeSequence::getDuration({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/KeyframeSequence", "duration", "I").await
    }

    #[method(public)]
    async fn set_repeat_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, mode: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.KeyframeSequence::setRepeatMode({this:?}, {mode})");

        if !matches!(mode, Self::CONSTANT | Self::LOOP) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "repeat mode").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/KeyframeSequence", "repeatMode", "I", mode)
            .await
    }

    #[method(public)]
    async fn get_repeat_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.KeyframeSequence::getRepeatMode({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/KeyframeSequence", "repeatMode", "I").await
    }

    pub async fn sample(jvm: &Jvm, this: &ClassInstanceRef<Self>, time: f32) -> JvmResult<Vec<f32>> {
        let duration: i32 = jvm.get_field(this, "javax/microedition/m3g/KeyframeSequence", "duration", "I").await?;
        let interpolation: i32 = jvm
            .get_field(this, "javax/microedition/m3g/KeyframeSequence", "interpolation", "I")
            .await?;
        let repeat: i32 = jvm.get_field(this, "javax/microedition/m3g/KeyframeSequence", "repeatMode", "I").await?;
        let (Ok(interpolation), Ok(repeat_mode)) = (Interpolation::try_from(interpolation), RepeatMode::try_from(repeat)) else {
            return Err(jvm.exception("java/lang/IllegalStateException", "keyframe sequence mode").await);
        };
        let first: i32 = jvm.get_field(this, "javax/microedition/m3g/KeyframeSequence", "first", "I").await?;
        let last: i32 = jvm.get_field(this, "javax/microedition/m3g/KeyframeSequence", "last", "I").await?;
        let components: i32 = jvm.get_field(this, "javax/microedition/m3g/KeyframeSequence", "components", "I").await?;
        let times: ClassInstanceRef<Array<i32>> = jvm.get_field(this, "javax/microedition/m3g/KeyframeSequence", "times", "[I").await?;
        let values: ClassInstanceRef<Array<f32>> = jvm.get_field(this, "javax/microedition/m3g/KeyframeSequence", "values", "[F").await?;
        let mut keyframes = Keyframes {
            interpolation,
            repeat_mode,
            duration,
            valid_first: first as usize,
            valid_last: last as usize,
            components: components as usize,
            times: jvm.load_array(&times, 0, jvm.array_length(&times).await?).await?,
            values: jvm.load_array(&values, 0, jvm.array_length(&values).await?).await?,
        };
        keyframes.restrict_to_valid_range();
        if duration == 0 || keyframes.times[keyframes.valid_last] > duration || !keyframes.times.is_sorted() {
            return Err(jvm
                .exception("java/lang/IllegalStateException", "invalid keyframe times or duration")
                .await);
        }
        Ok(keyframes.sample(time))
    }
}
