use alloc::vec::Vec;

use glam::{Mat4, Quat, Vec3};
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class javax.microedition.m3g.Transform
#[java_class(name = "javax/microedition/m3g/Transform", public)]
pub struct Transform {
    #[field(private)]
    matrix: ClassInstanceRef<Array<f32>>,
}

#[java_methods]
impl Transform {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transform::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        let matrix = jvm.instantiate_array("F", 16).await?;
        jvm.store_array(&matrix, 0, Mat4::IDENTITY.to_cols_array()).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Transform", "matrix", "[F", matrix).await
    }

    #[method(public)]
    async fn post_translate(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, tx: f32, ty: f32, tz: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transform::postTranslate({this:?}, {tx}, {ty}, {tz})");

        Self::post_multiply(jvm, &this, Mat4::from_translation(Vec3::new(tx, ty, tz))).await
    }

    #[method(public)]
    async fn post_scale(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, sx: f32, sy: f32, sz: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transform::postScale({this:?}, {sx}, {sy}, {sz})");

        Self::post_multiply(jvm, &this, Mat4::from_scale(Vec3::new(sx, sy, sz))).await
    }

    #[method(public)]
    async fn post_rotate(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, angle: f32, ax: f32, ay: f32, az: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transform::postRotate({this:?}, {angle}, {ax}, {ay}, {az})");

        let rotation = Self::rotation(jvm, angle, Vec3::new(ax, ay, az)).await?;
        Self::post_multiply(jvm, &this, Mat4::from_quat(rotation)).await
    }

    pub async fn rotation(jvm: &Jvm, angle: f32, axis: Vec3) -> JvmResult<Quat> {
        if angle == 0.0 {
            return Ok(Quat::IDENTITY);
        }
        if axis == Vec3::ZERO {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "zero rotation axis").await);
        }
        Ok(Quat::from_axis_angle(axis.normalize(), angle.to_radians()))
    }

    pub async fn matrix(jvm: &Jvm, array: &ClassInstanceRef<Array<f32>>) -> JvmResult<Mat4> {
        let values: Vec<f32> = jvm.load_array(array, 0, 16).await?;
        // Java stores the rows consecutively.
        Ok(Mat4::from_cols_slice(&values).transpose())
    }

    async fn post_multiply(jvm: &Jvm, this: &ClassInstanceRef<Self>, rhs: Mat4) -> JvmResult<()> {
        let array: ClassInstanceRef<Array<f32>> = jvm.get_field(this, "javax/microedition/m3g/Transform", "matrix", "[F").await?;
        let matrix = Self::matrix(jvm, &array).await? * rhs;
        jvm.store_array(&array, 0, matrix.transpose().to_cols_array()).await
    }

    #[method(public)]
    async fn set(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, values: ClassInstanceRef<Array<f32>>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transform::set({this:?}, {values:?})");

        if values.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "matrix").await);
        }
        if jvm.array_length(&values).await? < 16 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "matrix length").await);
        }
        let array: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/Transform", "matrix", "[F").await?;
        let data: Vec<f32> = jvm.load_array(&values, 0, 16).await?;
        jvm.store_array(&array, 0, data).await
    }

    #[method(public)]
    async fn get(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, matrix: ClassInstanceRef<Array<f32>>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Transform::get({this:?}, {matrix:?})");

        if matrix.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "matrix").await);
        }
        if jvm.array_length(&matrix).await? < 16 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "matrix length").await);
        }
        let array: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/Transform", "matrix", "[F").await?;
        let values: Vec<f32> = jvm.load_array(&array, 0, 16).await?;
        jvm.store_array(&matrix, 0, values).await
    }
}
