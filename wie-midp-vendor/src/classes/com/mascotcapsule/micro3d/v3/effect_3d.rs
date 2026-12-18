use bytemuck::Zeroable;
use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_micro3d::{
    fixed::{Fixed, FixedVector},
    scene::{Effect, EnvironmentAttribute},
};

use crate::classes::com::mascotcapsule::micro3d::v3::{Light, Texture};

// class com.mascotcapsule.micro3d.v3.Effect3D
#[java_class(name = "com/mascotcapsule/micro3d/v3/Effect3D", public)]
pub struct Effect3D {
    // Null for no light.
    #[field(private)]
    light: ClassInstanceRef<Light>,
    #[field(private)]
    transparency: bool,
    // Null for none.
    #[field(private)]
    sphereTexture: ClassInstanceRef<Texture>,
}

#[java_methods]
impl Effect3D {
    const NORMAL_SHADING: i32 = 0;
    const TOON_SHADING: i32 = 1;

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Effect3D::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        // Semi-transparency is enabled (Effect3D()).
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Effect3D", "transparency", "Z", true)
            .await
    }

    #[method(constructor, public)]
    async fn init_with_settings(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        light: ClassInstanceRef<Light>,
        shading: i32,
        is_enable_trans: bool,
        tex: ClassInstanceRef<Texture>,
    ) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Effect3D::<init>({this:?}, {light:?}, {shading}, {is_enable_trans}, {tex:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        let _: () = jvm
            .invoke_virtual(
                &this,
                "com/mascotcapsule/micro3d/v3/Effect3D",
                "setLight",
                "(Lcom/mascotcapsule/micro3d/v3/Light;)V",
                (light,),
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(&this, "com/mascotcapsule/micro3d/v3/Effect3D", "setShadingType", "(I)V", (shading,))
            .await?;
        let _: () = jvm
            .invoke_virtual(
                &this,
                "com/mascotcapsule/micro3d/v3/Effect3D",
                "setTransparency",
                "(Z)V",
                (is_enable_trans,),
            )
            .await?;
        jvm.invoke_virtual(
            &this,
            "com/mascotcapsule/micro3d/v3/Effect3D",
            "setSphereTexture",
            "(Lcom/mascotcapsule/micro3d/v3/Texture;)V",
            (tex,),
        )
        .await
    }

    #[method(public, final)]
    async fn set_shading_type(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, shading: i32) -> JvmResult<()> {
        tracing::warn!("stub com.mascotcapsule.micro3d.v3.Effect3D::setShadingType({this:?}, {shading})");

        if !matches!(shading, Self::NORMAL_SHADING | Self::TOON_SHADING) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "shading").await);
        }
        Ok(())
    }

    #[method(public, final)]
    async fn set_shading(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, shading: i32) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Effect3D::setShading({this:?}, {shading})");

        jvm.invoke_virtual(&this, "com/mascotcapsule/micro3d/v3/Effect3D", "setShadingType", "(I)V", (shading,))
            .await
    }

    #[method(public, final)]
    async fn set_transparency(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, is_enable: bool) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Effect3D::setTransparency({this:?}, {is_enable})");

        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Effect3D", "transparency", "Z", is_enable)
            .await
    }

    #[method(public, final)]
    async fn set_semi_transparent_enabled(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, is_enable: bool) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Effect3D::setSemiTransparentEnabled({this:?}, {is_enable})");

        jvm.invoke_virtual(&this, "com/mascotcapsule/micro3d/v3/Effect3D", "setTransparency", "(Z)V", (is_enable,))
            .await
    }

    #[method(public, final)]
    async fn get_sphere_texture(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Texture>> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Effect3D::getSphereTexture({this:?})");

        jvm.get_field(
            &this,
            "com/mascotcapsule/micro3d/v3/Effect3D",
            "sphereTexture",
            "Lcom/mascotcapsule/micro3d/v3/Texture;",
        )
        .await
    }

    #[method(public, final)]
    async fn set_sphere_texture(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, tex: ClassInstanceRef<Texture>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Effect3D::setSphereTexture({this:?}, {tex:?})");

        if !tex.is_null() && Texture::is_for_model(jvm, &tex).await? {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "model texture").await);
        }
        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/Effect3D",
            "sphereTexture",
            "Lcom/mascotcapsule/micro3d/v3/Texture;",
            tex,
        )
        .await
    }

    #[method(public, final)]
    async fn set_sphere_map(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, tex: ClassInstanceRef<Texture>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Effect3D::setSphereMap({this:?}, {tex:?})");

        jvm.invoke_virtual(
            &this,
            "com/mascotcapsule/micro3d/v3/Effect3D",
            "setSphereTexture",
            "(Lcom/mascotcapsule/micro3d/v3/Texture;)V",
            (tex,),
        )
        .await
    }

    #[method(public, final)]
    async fn set_light(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, light: ClassInstanceRef<Light>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Effect3D::setLight({this:?}, {light:?})");

        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/Effect3D",
            "light",
            "Lcom/mascotcapsule/micro3d/v3/Light;",
            light,
        )
        .await
    }

    /// The effect without a sphere texture handle, which the caller assigns.
    pub async fn effect(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Effect> {
        let transparency: bool = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Effect3D", "transparency", "Z").await?;
        let light: ClassInstanceRef<Light> = jvm
            .get_field(
                this,
                "com/mascotcapsule/micro3d/v3/Effect3D",
                "light",
                "Lcom/mascotcapsule/micro3d/v3/Light;",
            )
            .await?;
        let lit = !light.is_null();
        // Without a light nothing is lit, so the light terms are unused.
        let (ambient, light) = if lit {
            (Light::ambient(jvm, &light).await?, Light::vector(jvm, &light).await?)
        } else {
            (Fixed(0), FixedVector::zeroed())
        };
        let sphere_texture: ClassInstanceRef<Texture> = jvm
            .get_field(
                this,
                "com/mascotcapsule/micro3d/v3/Effect3D",
                "sphereTexture",
                "Lcom/mascotcapsule/micro3d/v3/Texture;",
            )
            .await?;
        let mut attribute = EnvironmentAttribute::empty();
        attribute.set(EnvironmentAttribute::LIGHTING, lit);
        attribute.set(EnvironmentAttribute::SPHERE_MAP, !sphere_texture.is_null());
        attribute.set(EnvironmentAttribute::SEMI_TRANSPARENT, transparency);
        Ok(Effect {
            attribute,
            ambient,
            light,
            sphere_texture: None,
        })
    }
}
