use glam::Vec4;
use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::{
    canvas::{ArgbPixel, PixelType},
    render::lighting::Material as RenderMaterial,
};
use wie_jvm_support::WieJvmContext;
use wie_m3g_core::lighting::MaterialColors;

// class javax.microedition.m3g.Material
#[java_class(name = "javax/microedition/m3g/Material", extends = "javax/microedition/m3g/Object3D", public)]
pub struct Material {
    #[field(public, static, final)]
    AMBIENT: i32,
    #[field(public, static, final)]
    DIFFUSE: i32,
    #[field(public, static, final)]
    EMISSIVE: i32,
    #[field(public, static, final)]
    SPECULAR: i32,
    #[field(private)]
    ambient: i32,
    #[field(private)]
    diffuse: i32,
    #[field(private)]
    emissive: i32,
    #[field(private)]
    specular: i32,
    #[field(private)]
    shininess: f32,
    #[field(private)]
    vertexColorTracking: bool,
}

#[java_methods]
impl Material {
    pub const AMBIENT: i32 = MaterialColors::AMBIENT.bits();
    pub const DIFFUSE: i32 = MaterialColors::DIFFUSE.bits();
    pub const EMISSIVE: i32 = MaterialColors::EMISSIVE.bits();
    pub const SPECULAR: i32 = MaterialColors::SPECULAR.bits();

    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Material::<clinit>()");

        jvm.put_static_field("javax/microedition/m3g/Material", "AMBIENT", "I", Self::AMBIENT)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Material", "DIFFUSE", "I", Self::DIFFUSE)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Material", "EMISSIVE", "I", Self::EMISSIVE)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Material", "SPECULAR", "I", Self::SPECULAR)
            .await?;
        Ok(())
    }

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Material::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Material", "ambient", "I", 0x333333).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Material", "diffuse", "I", 0xffccccccu32 as i32)
            .await?;
        Ok(())
    }

    #[method(public)]
    async fn set_color(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, target: i32, argb: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Material::setColor({this:?}, {target}, {argb})");

        let Some(target) = MaterialColors::from_bits(target).filter(|target| !target.is_empty()) else {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "color target").await);
        };
        if target.contains(MaterialColors::AMBIENT) {
            jvm.put_field(&this, "javax/microedition/m3g/Material", "ambient", "I", argb & 0xffffff)
                .await?;
        }
        if target.contains(MaterialColors::DIFFUSE) {
            jvm.put_field(&this, "javax/microedition/m3g/Material", "diffuse", "I", argb).await?;
        }
        if target.contains(MaterialColors::EMISSIVE) {
            jvm.put_field(&this, "javax/microedition/m3g/Material", "emissive", "I", argb & 0xffffff)
                .await?;
        }
        if target.contains(MaterialColors::SPECULAR) {
            jvm.put_field(&this, "javax/microedition/m3g/Material", "specular", "I", argb & 0xffffff)
                .await?;
        }
        Ok(())
    }

    #[method(public)]
    async fn get_color(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, target: i32) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Material::getColor({this:?}, {target})");

        let field = match target {
            Self::AMBIENT => "ambient",
            Self::DIFFUSE => "diffuse",
            Self::EMISSIVE => "emissive",
            Self::SPECULAR => "specular",
            _ => return Err(jvm.exception("java/lang/IllegalArgumentException", "color target").await),
        };
        jvm.get_field(&this, "javax/microedition/m3g/Material", field, "I").await
    }

    #[method(public)]
    async fn set_shininess(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Material::setShininess({this:?}, {value})");

        if !(0.0..=128.0).contains(&value) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "shininess").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Material", "shininess", "F", value).await
    }

    #[method(public)]
    async fn get_shininess(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.Material::getShininess({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Material", "shininess", "F").await
    }

    #[method(public)]
    async fn set_vertex_color_tracking_enable(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: bool) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Material::setVertexColorTrackingEnable({this:?}, {value})");

        jvm.put_field(&this, "javax/microedition/m3g/Material", "vertexColorTracking", "Z", value)
            .await
    }

    #[method(public)]
    async fn is_vertex_color_tracking_enabled(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.Material::isVertexColorTrackingEnabled({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Material", "vertexColorTracking", "Z").await
    }

    pub async fn material(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<RenderMaterial> {
        let color = |value: i32| Vec4::from(ArgbPixel::to_color(value as u32));
        Ok(RenderMaterial {
            ambient: color(jvm.get_field(this, "javax/microedition/m3g/Material", "ambient", "I").await?).truncate(),
            diffuse: color(jvm.get_field(this, "javax/microedition/m3g/Material", "diffuse", "I").await?),
            emissive: color(jvm.get_field(this, "javax/microedition/m3g/Material", "emissive", "I").await?).truncate(),
            specular: color(jvm.get_field(this, "javax/microedition/m3g/Material", "specular", "I").await?).truncate(),
            shininess: jvm.get_field(this, "javax/microedition/m3g/Material", "shininess", "F").await?,
            track_color: jvm.get_field(this, "javax/microedition/m3g/Material", "vertexColorTracking", "Z").await?,
        })
    }
}
