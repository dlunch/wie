use alloc::vec::Vec;

use glam::{Mat4, dcamera::rh::proj::opengl};
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::m3g::Transform;

// class javax.microedition.m3g.Camera
#[java_class(name = "javax/microedition/m3g/Camera", extends = "javax/microedition/m3g/Node", public)]
pub struct Camera {
    #[field(public, static, final)]
    GENERIC: i32,
    #[field(public, static, final)]
    PARALLEL: i32,
    #[field(public, static, final)]
    PERSPECTIVE: i32,
    #[field(private)]
    kind: i32,
    #[field(private)]
    params: ClassInstanceRef<Array<f32>>,
}

#[java_methods]
impl Camera {
    pub const GENERIC: i32 = 48;
    pub const PARALLEL: i32 = 49;
    pub const PERSPECTIVE: i32 = 50;
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Camera::<clinit>()");

        jvm.put_static_field("javax/microedition/m3g/Camera", "GENERIC", "I", Self::GENERIC)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Camera", "PARALLEL", "I", Self::PARALLEL)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Camera", "PERSPECTIVE", "I", Self::PERSPECTIVE)
            .await?;
        Ok(())
    }

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Camera::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Node", "<init>", "()V", ()).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Camera", "kind", "I", Self::GENERIC).await
    }

    #[method(public)]
    async fn set_perspective(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        fovy: f32,
        aspect_ratio: f32,
        near: f32,
        far: f32,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Camera::setPerspective({this:?}, {fovy}, {aspect_ratio}, {near}, {far})");

        if fovy <= 0.0 || fovy >= 180.0 || aspect_ratio <= 0.0 || near <= 0.0 || far <= 0.0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "perspective parameters").await);
        }
        Self::set_projection(jvm, &this, Self::PERSPECTIVE, &[fovy, aspect_ratio, near, far]).await
    }

    #[method(public)]
    async fn set_generic(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, transform: ClassInstanceRef<Transform>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Camera::setGeneric({this:?}, {transform:?})");

        if transform.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "transform").await);
        }
        let matrix: ClassInstanceRef<Array<f32>> = jvm.get_field(&transform, "javax/microedition/m3g/Transform", "matrix", "[F").await?;
        let values: Vec<f32> = jvm.load_array(&matrix, 0, 16).await?;
        Self::set_projection(jvm, &this, Self::GENERIC, &values).await
    }

    #[method(public)]
    async fn set_parallel(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        height: f32,
        aspect_ratio: f32,
        near: f32,
        far: f32,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Camera::setParallel({this:?}, {height}, {aspect_ratio}, {near}, {far})");

        if height <= 0.0 || aspect_ratio <= 0.0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "parallel parameters").await);
        }
        Self::set_projection(jvm, &this, Self::PARALLEL, &[height, aspect_ratio, near, far]).await
    }

    async fn set_projection(jvm: &Jvm, this: &ClassInstanceRef<Self>, kind: i32, values: &[f32]) -> JvmResult<()> {
        let params = jvm.instantiate_array("F", values.len()).await?;
        jvm.store_array(&params, 0, values.iter().copied()).await?;
        jvm.put_field(this, "javax/microedition/m3g/Camera", "kind", "I", kind).await?;
        jvm.put_field(this, "javax/microedition/m3g/Camera", "params", "[F", params).await
    }

    pub async fn projection(jvm: &Jvm, camera: &ClassInstanceRef<Self>) -> JvmResult<Option<Mat4>> {
        let params: ClassInstanceRef<Array<f32>> = jvm.get_field(camera, "javax/microedition/m3g/Camera", "params", "[F").await?;
        if params.is_null() {
            return Ok(Some(Mat4::IDENTITY));
        }
        let kind: i32 = jvm.get_field(camera, "javax/microedition/m3g/Camera", "kind", "I").await?;
        if kind == Self::GENERIC {
            return Ok(Some(Transform::matrix(jvm, &params).await?));
        }
        let p: Vec<f32> = jvm.load_array(&params, 0, 4).await?;
        let (fovy_or_height, aspect_ratio, near, far) = (p[0] as f64, p[1] as f64, p[2] as f64, p[3] as f64);
        if near == far {
            return Ok(None);
        }
        if kind == Self::PARALLEL {
            let y = fovy_or_height * 0.5;
            let x = y * aspect_ratio;
            return Ok(Some(opengl::orthographic(-x, x, -y, y, near, far).as_mat4()));
        }
        // Build in double precision so 2 * near * far can exceed f32::MAX before division.
        Ok(Some(opengl::perspective(fovy_or_height.to_radians(), aspect_ratio, near, far).as_mat4()))
    }

    #[method(public, name = "getProjection")]
    async fn get_projection_transform(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        transform: ClassInstanceRef<Transform>,
    ) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Camera::getProjection({this:?}, {transform:?})");

        let Some(projection) = Self::projection(jvm, &this).await? else {
            return Err(jvm.exception("java/lang/ArithmeticException", "equal clipping distances").await);
        };
        if !transform.is_null() {
            let array: ClassInstanceRef<Array<f32>> = jvm.get_field(&transform, "javax/microedition/m3g/Transform", "matrix", "[F").await?;
            jvm.store_array(&array, 0, projection.to_rows_array()).await?;
        }
        jvm.get_field(&this, "javax/microedition/m3g/Camera", "kind", "I").await
    }

    #[method(public)]
    async fn get_projection(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, params: ClassInstanceRef<Array<f32>>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Camera::getProjection({this:?}, {params:?})");

        let kind: i32 = jvm.get_field(&this, "javax/microedition/m3g/Camera", "kind", "I").await?;
        if !params.is_null() {
            if jvm.array_length(&params).await? < 4 {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "projection length").await);
            }
            if kind != Self::GENERIC {
                let data: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/Camera", "params", "[F").await?;
                let values: Vec<f32> = jvm.load_array(&data, 0, 4).await?;
                jvm.store_array(&params, 0, values).await?;
            }
        }
        Ok(kind)
    }
}
