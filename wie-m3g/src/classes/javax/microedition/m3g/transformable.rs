use alloc::vec::Vec;

use glam::{Mat4, Quat, Vec3, Vec4};
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::m3g::Transform;

// abstract class javax.microedition.m3g.Transformable
#[java_class(
    name = "javax/microedition/m3g/Transformable",
    extends = "javax/microedition/m3g/Object3D",
    public,
    abstract
)]
pub struct Transformable {
    #[field(private)]
    translation: ClassInstanceRef<Array<f32>>,
    #[field(private)]
    scale: ClassInstanceRef<Array<f32>>,
    #[field(private)]
    orientation: ClassInstanceRef<Array<f32>>,
    #[field(private)]
    matrix: ClassInstanceRef<Array<f32>>,
}

#[java_methods]
impl Transformable {
    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transformable::<init>({this:?})");

        jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await
    }

    #[method(public)]
    async fn set_translation(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, tx: f32, ty: f32, tz: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transformable::setTranslation({this:?}, {tx}, {ty}, {tz})");

        let xyz = jvm.instantiate_array("F", 3).await?;
        jvm.store_array(&xyz, 0, [tx, ty, tz]).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Transformable", "translation", "[F", xyz)
            .await
    }

    #[method(public)]
    async fn set_orientation(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, angle: f32, ax: f32, ay: f32, az: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transformable::setOrientation({this:?}, {angle}, {ax}, {ay}, {az})");

        let rotation = Transform::rotation(jvm, angle, Vec3::new(ax, ay, az)).await?;
        let quat = jvm.instantiate_array("F", 4).await?;
        jvm.store_array(&quat, 0, rotation.to_array()).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Transformable", "orientation", "[F", quat)
            .await
    }

    #[method(public)]
    async fn set_transform(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, transform: ClassInstanceRef<Transform>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transformable::setTransform({this:?}, {transform:?})");

        if transform.is_null() {
            return jvm
                .put_field(
                    &this,
                    "javax/microedition/m3g/Transformable",
                    "matrix",
                    "[F",
                    ClassInstanceRef::<Array<f32>>::new(None),
                )
                .await;
        }
        let array: ClassInstanceRef<Array<f32>> = jvm.get_field(&transform, "javax/microedition/m3g/Transform", "matrix", "[F").await?;
        let matrix = Transform::matrix(jvm, &array).await?;
        if jvm.is_instance(&**this, "javax/microedition/m3g/Node") && matrix.row(3) != Vec4::W {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "non-affine transform").await);
        }
        let copy = jvm.instantiate_array("F", 16).await?;
        jvm.store_array(&copy, 0, matrix.transpose().to_cols_array()).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Transformable", "matrix", "[F", copy).await
    }

    #[method(public)]
    async fn translate(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, tx: f32, ty: f32, tz: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transformable::translate({this:?}, {tx}, {ty}, {tz})");

        let array: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/Transformable", "translation", "[F").await?;
        let mut value = Vec3::new(tx, ty, tz);
        if !array.is_null() {
            let previous: Vec<f32> = jvm.load_array(&array, 0, 3).await?;
            value += Vec3::from_slice(&previous);
        }
        jvm.invoke_virtual(
            &this,
            "javax/microedition/m3g/Transformable",
            "setTranslation",
            "(FFF)V",
            (value.x, value.y, value.z),
        )
        .await
    }

    #[method(public)]
    async fn get_translation(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, xyz: ClassInstanceRef<Array<f32>>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transformable::getTranslation({this:?}, {xyz:?})");

        if xyz.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "xyz").await);
        }
        if jvm.array_length(&xyz).await? < 3 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "xyz length").await);
        }
        let array: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/Transformable", "translation", "[F").await?;
        if array.is_null() {
            return jvm.store_array(&xyz, 0, [0.0f32; 3]).await;
        }
        let values: Vec<f32> = jvm.load_array(&array, 0, 3).await?;
        jvm.store_array(&xyz, 0, values).await
    }

    #[method(public)]
    async fn scale(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, sx: f32, sy: f32, sz: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transformable::scale({this:?}, {sx}, {sy}, {sz})");

        let array: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/Transformable", "scale", "[F").await?;
        let mut value = Vec3::new(sx, sy, sz);
        if !array.is_null() {
            let values: Vec<f32> = jvm.load_array(&array, 0, 3).await?;
            value *= Vec3::from_slice(&values);
        }
        jvm.invoke_virtual(
            &this,
            "javax/microedition/m3g/Transformable",
            "setScale",
            "(FFF)V",
            (value.x, value.y, value.z),
        )
        .await
    }

    #[method(public)]
    async fn set_scale(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, sx: f32, sy: f32, sz: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transformable::setScale({this:?}, {sx}, {sy}, {sz})");

        let xyz = jvm.instantiate_array("F", 3).await?;
        jvm.store_array(&xyz, 0, [sx, sy, sz]).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Transformable", "scale", "[F", xyz).await
    }

    #[method(public)]
    async fn post_rotate(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, angle: f32, ax: f32, ay: f32, az: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transformable::postRotate({this:?}, {angle}, {ax}, {ay}, {az})");

        Self::rotate(jvm, &this, angle, Vec3::new(ax, ay, az), false).await
    }

    #[method(public)]
    async fn pre_rotate(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, angle: f32, ax: f32, ay: f32, az: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transformable::preRotate({this:?}, {angle}, {ax}, {ay}, {az})");

        Self::rotate(jvm, &this, angle, Vec3::new(ax, ay, az), true).await
    }

    async fn rotate(jvm: &Jvm, this: &ClassInstanceRef<Self>, angle: f32, axis: Vec3, pre: bool) -> JvmResult<()> {
        let orientation: ClassInstanceRef<Array<f32>> = jvm.get_field(this, "javax/microedition/m3g/Transformable", "orientation", "[F").await?;
        if orientation.is_null() {
            return jvm
                .invoke_virtual(
                    this,
                    "javax/microedition/m3g/Transformable",
                    "setOrientation",
                    "(FFFF)V",
                    (angle, axis.x, axis.y, axis.z),
                )
                .await;
        }
        let rotation = Transform::rotation(jvm, angle, axis).await?;
        let prev: Vec<f32> = jvm.load_array(&orientation, 0, 4).await?;
        let prev = Quat::from_slice(&prev);
        let result = if pre { rotation * prev } else { prev * rotation };
        jvm.store_array(&orientation, 0, result.normalize().to_array()).await
    }

    pub async fn composite<T: Sync>(jvm: &Jvm, this: &ClassInstanceRef<T>) -> JvmResult<Mat4> {
        let translation: ClassInstanceRef<Array<f32>> = jvm.get_field(this, "javax/microedition/m3g/Transformable", "translation", "[F").await?;
        let orientation: ClassInstanceRef<Array<f32>> = jvm.get_field(this, "javax/microedition/m3g/Transformable", "orientation", "[F").await?;
        let matrix: ClassInstanceRef<Array<f32>> = jvm.get_field(this, "javax/microedition/m3g/Transformable", "matrix", "[F").await?;
        let mut result = Mat4::IDENTITY;
        if !translation.is_null() {
            let xyz: Vec<f32> = jvm.load_array(&translation, 0, 3).await?;
            result = Mat4::from_translation(Vec3::from_slice(&xyz));
        }
        if !orientation.is_null() {
            let rotation: Vec<f32> = jvm.load_array(&orientation, 0, 4).await?;
            result *= Mat4::from_quat(Quat::from_slice(&rotation));
        }
        let scale: ClassInstanceRef<Array<f32>> = jvm.get_field(this, "javax/microedition/m3g/Transformable", "scale", "[F").await?;
        if !scale.is_null() {
            let scale: Vec<f32> = jvm.load_array(&scale, 0, 3).await?;
            result *= Mat4::from_scale(Vec3::from_slice(&scale));
        }
        if !matrix.is_null() {
            result *= Transform::matrix(jvm, &matrix).await?;
        }
        Ok(result)
    }

    #[method(public)]
    async fn get_orientation(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        angle_axis: ClassInstanceRef<Array<f32>>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transformable::getOrientation({this:?}, {angle_axis:?})");

        if angle_axis.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "angleAxis").await);
        }
        if jvm.array_length(&angle_axis).await? < 4 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "angleAxis length").await);
        }
        let array: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/Transformable", "orientation", "[F").await?;
        let rotation = if array.is_null() {
            Quat::IDENTITY
        } else {
            let values: Vec<f32> = jvm.load_array(&array, 0, 4).await?;
            Quat::from_slice(&values)
        };
        let (axis, angle) = rotation.to_axis_angle();
        jvm.store_array(&angle_axis, 0, [angle.to_degrees(), axis.x, axis.y, axis.z]).await
    }

    #[method(public)]
    async fn get_scale(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, xyz: ClassInstanceRef<Array<f32>>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transformable::getScale({this:?}, {xyz:?})");

        if xyz.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "scale").await);
        }
        if jvm.array_length(&xyz).await? < 3 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "scale length").await);
        }
        let scale: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/Transformable", "scale", "[F").await?;
        if scale.is_null() {
            return jvm.store_array(&xyz, 0, [1.0f32; 3]).await;
        }
        let values: Vec<f32> = jvm.load_array(&scale, 0, 3).await?;
        jvm.store_array(&xyz, 0, values).await
    }

    #[method(public)]
    async fn get_transform(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, transform: ClassInstanceRef<Transform>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transformable::getTransform({this:?}, {transform:?})");

        if transform.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "transform").await);
        }
        let matrix: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/Transformable", "matrix", "[F").await?;
        if matrix.is_null() {
            return jvm
                .invoke_virtual(&transform, "javax/microedition/m3g/Transform", "setIdentity", "()V", ())
                .await;
        }
        jvm.invoke_virtual(&transform, "javax/microedition/m3g/Transform", "set", "([F)V", (matrix,))
            .await
    }

    #[method(public)]
    async fn get_composite_transform(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        transform: ClassInstanceRef<Transform>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transformable::getCompositeTransform({this:?}, {transform:?})");

        if transform.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "transform").await);
        }
        let matrix = Self::composite(jvm, &this).await?;
        let output: ClassInstanceRef<Array<f32>> = jvm.get_field(&transform, "javax/microedition/m3g/Transform", "matrix", "[F").await?;
        jvm.store_array(&output, 0, matrix.transpose().to_cols_array()).await
    }
}
