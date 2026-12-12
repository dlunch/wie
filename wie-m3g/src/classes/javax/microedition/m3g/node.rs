use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::m3g::Group;

// abstract class javax.microedition.m3g.Node
#[java_class(name = "javax/microedition/m3g/Node", extends = "javax/microedition/m3g/Transformable", public, abstract)]
pub struct Node {
    #[field(public, static, final)]
    NONE: i32,
    #[field(public, static, final)]
    ORIGIN: i32,
    #[field(public, static, final)]
    X_AXIS: i32,
    #[field(public, static, final)]
    Y_AXIS: i32,
    #[field(public, static, final)]
    Z_AXIS: i32,
    #[field(private)]
    parent: ClassInstanceRef<Group>,
    #[field(private)]
    rendering: bool,
    #[field(private)]
    alpha: f32,
    #[field(private)]
    scope: i32,
    #[field(private)]
    picking: bool,
    #[field(private)]
    zTarget: i32,
    #[field(private)]
    yTarget: i32,
    #[field(private)]
    zRef: ClassInstanceRef<Node>,
    #[field(private)]
    yRef: ClassInstanceRef<Node>,
}

#[java_methods]
impl Node {
    const NONE: i32 = 144;
    const Z_AXIS: i32 = 148;
    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Node::<clinit>()");

        jvm.put_static_field("javax/microedition/m3g/Node", "NONE", "I", Self::NONE).await?;
        jvm.put_static_field("javax/microedition/m3g/Node", "ORIGIN", "I", 145).await?;
        jvm.put_static_field("javax/microedition/m3g/Node", "X_AXIS", "I", 146).await?;
        jvm.put_static_field("javax/microedition/m3g/Node", "Y_AXIS", "I", 147).await?;
        jvm.put_static_field("javax/microedition/m3g/Node", "Z_AXIS", "I", Self::Z_AXIS).await?;
        Ok(())
    }

    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Node::<init>({this:?})");

        let _: () = jvm
            .invoke_special(&this, "javax/microedition/m3g/Transformable", "<init>", "()V", ())
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Node", "picking", "Z", true).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Node", "zTarget", "I", Self::NONE).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Node", "yTarget", "I", Self::NONE).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Node", "rendering", "Z", true).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Node", "alpha", "F", 1.0f32).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Node", "scope", "I", -1).await
    }

    #[method(public)]
    async fn set_rendering_enable(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, enable: bool) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Node::setRenderingEnable({this:?}, {enable})");

        jvm.put_field(&this, "javax/microedition/m3g/Node", "rendering", "Z", enable).await
    }

    #[method(public)]
    async fn set_alpha_factor(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, alpha: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Node::setAlphaFactor({this:?}, {alpha})");

        if !(0.0..=1.0).contains(&alpha) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "alpha factor").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Node", "alpha", "F", alpha).await
    }

    #[method(public)]
    async fn set_scope(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, scope: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Node::setScope({this:?}, {scope})");

        jvm.put_field(&this, "javax/microedition/m3g/Node", "scope", "I", scope).await
    }

    #[method(public)]
    async fn set_picking_enable(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: bool) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Node::setPickingEnable({this:?}, {value})");

        jvm.put_field(&this, "javax/microedition/m3g/Node", "picking", "Z", value).await
    }

    #[method(public)]
    async fn is_picking_enabled(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.Node::isPickingEnabled({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Node", "picking", "Z").await
    }

    #[method(public)]
    async fn set_alignment(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        z_ref: ClassInstanceRef<Node>,
        z_target: i32,
        y_ref: ClassInstanceRef<Node>,
        y_target: i32,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Node::setAlignment({this:?}, {z_ref:?}, {z_target}, {y_ref:?}, {y_target})");

        let z = z_ref.instance.as_ref().map(|node| node.identity());
        let y = y_ref.instance.as_ref().map(|node| node.identity());
        if !(Self::NONE..=Self::Z_AXIS).contains(&z_target)
            || !(Self::NONE..=Self::Z_AXIS).contains(&y_target)
            || z == Some(this.identity())
            || y == Some(this.identity())
            || (z == y && z_target == y_target && z_target != Self::NONE)
        {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "alignment").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Node", "zTarget", "I", z_target).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Node", "yTarget", "I", y_target).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Node", "zRef", "Ljavax/microedition/m3g/Node;", z_ref)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Node", "yRef", "Ljavax/microedition/m3g/Node;", y_ref)
            .await
    }
}
