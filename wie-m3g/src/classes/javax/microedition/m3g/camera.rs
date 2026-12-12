use alloc::vec::Vec;

use glam::{Mat4, dcamera::rh::proj::opengl};
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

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
    perspective: ClassInstanceRef<Array<f32>>,
}

#[java_methods]
impl Camera {
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Camera::<clinit>()");

        jvm.put_static_field("javax/microedition/m3g/Camera", "GENERIC", "I", 48).await?;
        jvm.put_static_field("javax/microedition/m3g/Camera", "PARALLEL", "I", 49).await?;
        jvm.put_static_field("javax/microedition/m3g/Camera", "PERSPECTIVE", "I", 50).await?;
        Ok(())
    }

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Camera::<init>({this:?})");

        jvm.invoke_special(&this, "javax/microedition/m3g/Node", "<init>", "()V", ()).await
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
        let params = jvm.instantiate_array("F", 4).await?;
        jvm.store_array(&params, 0, [fovy, aspect_ratio, near, far]).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Camera", "perspective", "[F", params).await
    }

    pub async fn projection(jvm: &Jvm, camera: &ClassInstanceRef<Self>) -> JvmResult<Option<Mat4>> {
        let params: ClassInstanceRef<Array<f32>> = jvm.get_field(camera, "javax/microedition/m3g/Camera", "perspective", "[F").await?;
        if params.is_null() {
            return Ok(Some(Mat4::IDENTITY));
        }
        let p: Vec<f32> = jvm.load_array(&params, 0, 4).await?;
        if p[2] == p[3] {
            return Ok(None);
        }
        // Build in double precision so 2 * near * far can exceed f32::MAX before division.
        Ok(Some(
            opengl::perspective((p[0] as f64).to_radians(), p[1] as f64, p[2] as f64, p[3] as f64).as_mat4(),
        ))
    }
}
