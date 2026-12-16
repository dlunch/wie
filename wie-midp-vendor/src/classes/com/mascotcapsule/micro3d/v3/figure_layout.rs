use glam::DAffine3;
use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_micro3d::{
    fixed::Angle,
    scene::{Layout, Projection},
};

use crate::classes::com::mascotcapsule::micro3d::v3::AffineTrans;

// class com.mascotcapsule.micro3d.v3.FigureLayout
#[java_class(name = "com/mascotcapsule/micro3d/v3/FigureLayout", public)]
pub struct FigureLayout {
    #[field(private)]
    affineTrans: ClassInstanceRef<AffineTrans>,
    #[field(private)]
    centerX: i32,
    #[field(private)]
    centerY: i32,
    // PROJECTION_PARALLEL or PROJECTION_PERSPECTIVE; the last projection set wins (FigureLayout.setScale).
    #[field(private)]
    projection: i32,
    #[field(private)]
    near: i32,
    #[field(private)]
    far: i32,
    #[field(private)]
    angle: i32,
}

#[java_methods]
impl FigureLayout {
    const PROJECTION_PARALLEL: i32 = 0;
    const PROJECTION_PERSPECTIVE: i32 = 1;

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.FigureLayout::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        // No transform, parallel projection at scale 512, centre (0, 0) (FigureLayout()).
        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/FigureLayout",
            "projection",
            "I",
            Self::PROJECTION_PARALLEL,
        )
        .await
    }

    #[method(public, final)]
    async fn set_affine_trans(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, trans: ClassInstanceRef<AffineTrans>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.FigureLayout::setAffineTrans({this:?}, {trans:?})");

        // The layout keeps the reference, so later changes to the transform apply to later renders.
        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/FigureLayout",
            "affineTrans",
            "Lcom/mascotcapsule/micro3d/v3/AffineTrans;",
            trans,
        )
        .await
    }

    #[method(public, final)]
    async fn set_center(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, cx: i32, cy: i32) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.FigureLayout::setCenter({this:?}, {cx}, {cy})");

        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/FigureLayout", "centerX", "I", cx)
            .await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/FigureLayout", "centerY", "I", cy)
            .await
    }

    #[method(public, final)]
    async fn set_perspective(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, z_near: i32, z_far: i32, angle: i32) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.FigureLayout::setPerspective({this:?}, {z_near}, {z_far}, {angle})");

        if !(1..32767).contains(&z_near) || !(2..32768).contains(&z_far) || z_near >= z_far || !(1..2048).contains(&angle) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "perspective").await);
        }
        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/FigureLayout",
            "projection",
            "I",
            Self::PROJECTION_PERSPECTIVE,
        )
        .await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/FigureLayout", "near", "I", z_near)
            .await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/FigureLayout", "far", "I", z_far)
            .await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/FigureLayout", "angle", "I", angle)
            .await
    }

    /// The layout for a target of `target_size` pixels, with the centre moved by `offset`; None for a projection the
    /// engine does not draw.
    pub async fn layout(jvm: &Jvm, this: &ClassInstanceRef<Self>, target_size: (u32, u32), offset: (i32, i32)) -> JvmResult<Option<Layout>> {
        let projection: i32 = jvm
            .get_field(this, "com/mascotcapsule/micro3d/v3/FigureLayout", "projection", "I")
            .await?;
        if projection == Self::PROJECTION_PARALLEL {
            tracing::warn!("Unsupported parallel projection");
            return Ok(None);
        }
        let trans: ClassInstanceRef<AffineTrans> = jvm
            .get_field(
                this,
                "com/mascotcapsule/micro3d/v3/FigureLayout",
                "affineTrans",
                "Lcom/mascotcapsule/micro3d/v3/AffineTrans;",
            )
            .await?;
        // A null transform is no transformation (FigureLayout.setAffineTrans).
        let view = if trans.is_null() {
            DAffine3::IDENTITY
        } else {
            AffineTrans::affine(jvm, &trans).await?.into()
        };
        let center_x: i32 = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/FigureLayout", "centerX", "I").await?;
        let center_y: i32 = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/FigureLayout", "centerY", "I").await?;
        Ok(Some(Layout {
            view,
            projection: Projection::Perspective {
                near: jvm.get_field(this, "com/mascotcapsule/micro3d/v3/FigureLayout", "near", "I").await?,
                far: jvm.get_field(this, "com/mascotcapsule/micro3d/v3/FigureLayout", "far", "I").await?,
                angle: Angle(jvm.get_field(this, "com/mascotcapsule/micro3d/v3/FigureLayout", "angle", "I").await?),
            },
            center: (center_x + offset.0, center_y + offset.1),
            target_size,
        }))
    }
}
