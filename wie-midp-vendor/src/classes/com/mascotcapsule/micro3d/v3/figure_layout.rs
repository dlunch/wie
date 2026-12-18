use glam::{DAffine3, IVec2};
use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_micro3d::{
    fixed::{Angle, Fixed},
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
    // One of the PROJECTION_ constants; the last projection set wins (FigureLayout.setScale).
    #[field(private)]
    projection: i32,
    #[field(private)]
    scaleX: i32,
    #[field(private)]
    scaleY: i32,
    // The parallel projection area, or the perspective near-plane area times 4096.
    #[field(private)]
    width: i32,
    #[field(private)]
    height: i32,
    #[field(private)]
    near: i32,
    #[field(private)]
    far: i32,
    #[field(private)]
    angle: i32,
}

#[java_methods]
impl FigureLayout {
    const PROJECTION_SCALE: i32 = 0;
    const PROJECTION_PARALLEL_SIZE: i32 = 1;
    const PROJECTION_PERSPECTIVE: i32 = 2;
    const PROJECTION_PERSPECTIVE_SIZE: i32 = 3;
    // The fixed depth range of parallel projection (programming manual §4.2.1).
    const PARALLEL_NEAR: i32 = 0;
    const PARALLEL_FAR: i32 = 32767;

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.FigureLayout::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        // Parallel projection at scale 512 (FigureLayout()).
        jvm.invoke_virtual(&this, "com/mascotcapsule/micro3d/v3/FigureLayout", "setScale", "(II)V", (512, 512))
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
    async fn set_scale(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, sx: i32, sy: i32) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.FigureLayout::setScale({this:?}, {sx}, {sy})");

        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/FigureLayout",
            "projection",
            "I",
            Self::PROJECTION_SCALE,
        )
        .await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/FigureLayout", "scaleX", "I", sx)
            .await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/FigureLayout", "scaleY", "I", sy).await
    }

    #[method(public, final)]
    async fn set_parallel_size(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, w: i32, h: i32) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.FigureLayout::setParallelSize({this:?}, {w}, {h})");

        if w < 0 || h < 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "size").await);
        }
        // Inferred, not documented: a zero-sized area leaves the projection unchanged, as in the native engine.
        if w == 0 || h == 0 {
            return Ok(());
        }
        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/FigureLayout",
            "projection",
            "I",
            Self::PROJECTION_PARALLEL_SIZE,
        )
        .await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/FigureLayout", "width", "I", w).await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/FigureLayout", "height", "I", h).await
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

    #[method(public, final, name = "setPerspective")]
    async fn set_perspective_size(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        z_near: i32,
        z_far: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.FigureLayout::setPerspective({this:?}, {z_near}, {z_far}, {width}, {height})");

        if !(1..32767).contains(&z_near) || !(2..32768).contains(&z_far) || z_near >= z_far || width < 0 || height < 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "perspective").await);
        }
        // Inferred, not documented: a zero-sized area leaves the projection unchanged, as setParallelSize.
        if width == 0 || height == 0 {
            return Ok(());
        }
        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/FigureLayout",
            "projection",
            "I",
            Self::PROJECTION_PERSPECTIVE_SIZE,
        )
        .await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/FigureLayout", "near", "I", z_near)
            .await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/FigureLayout", "far", "I", z_far)
            .await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/FigureLayout", "width", "I", width)
            .await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/FigureLayout", "height", "I", height)
            .await
    }

    /// The layout for a target of `target_size` pixels, with the centre moved by `offset`.
    pub async fn layout(jvm: &Jvm, this: &ClassInstanceRef<Self>, target_size: IVec2, offset: IVec2) -> JvmResult<Layout> {
        let projection: i32 = jvm
            .get_field(this, "com/mascotcapsule/micro3d/v3/FigureLayout", "projection", "I")
            .await?;
        let projection = match projection {
            Self::PROJECTION_SCALE => Projection::OrthographicScale {
                near: Self::PARALLEL_NEAR,
                far: Self::PARALLEL_FAR,
                x: Fixed(jvm.get_field(this, "com/mascotcapsule/micro3d/v3/FigureLayout", "scaleX", "I").await?),
                y: Fixed(jvm.get_field(this, "com/mascotcapsule/micro3d/v3/FigureLayout", "scaleY", "I").await?),
            },
            Self::PROJECTION_PARALLEL_SIZE => Projection::Orthographic {
                near: Self::PARALLEL_NEAR,
                far: Self::PARALLEL_FAR,
                width: jvm.get_field(this, "com/mascotcapsule/micro3d/v3/FigureLayout", "width", "I").await?,
                height: jvm.get_field(this, "com/mascotcapsule/micro3d/v3/FigureLayout", "height", "I").await?,
            },
            Self::PROJECTION_PERSPECTIVE => Projection::Perspective {
                near: jvm.get_field(this, "com/mascotcapsule/micro3d/v3/FigureLayout", "near", "I").await?,
                far: jvm.get_field(this, "com/mascotcapsule/micro3d/v3/FigureLayout", "far", "I").await?,
                angle: Angle(jvm.get_field(this, "com/mascotcapsule/micro3d/v3/FigureLayout", "angle", "I").await?),
            },
            _ => Projection::PerspectiveSize {
                near: jvm.get_field(this, "com/mascotcapsule/micro3d/v3/FigureLayout", "near", "I").await?,
                far: jvm.get_field(this, "com/mascotcapsule/micro3d/v3/FigureLayout", "far", "I").await?,
                width: Fixed(jvm.get_field(this, "com/mascotcapsule/micro3d/v3/FigureLayout", "width", "I").await?),
                height: Fixed(jvm.get_field(this, "com/mascotcapsule/micro3d/v3/FigureLayout", "height", "I").await?),
            },
        };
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
        Ok(Layout {
            view,
            projection,
            center: IVec2::new(center_x, center_y) + offset,
            target_size,
        })
    }
}
