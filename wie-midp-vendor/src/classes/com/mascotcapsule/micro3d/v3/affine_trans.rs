use glam::{DAffine3, DMat3};
use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_micro3d::fixed::{Affine, AffineRow, Angle, Fixed};

use crate::classes::com::mascotcapsule::micro3d::v3::Vector3D;

// class com.mascotcapsule.micro3d.v3.AffineTrans
#[java_class(name = "com/mascotcapsule/micro3d/v3/AffineTrans", public)]
pub struct AffineTrans {
    #[field(public)]
    m00: i32,
    #[field(public)]
    m01: i32,
    #[field(public)]
    m02: i32,
    #[field(public)]
    m03: i32,
    #[field(public)]
    m10: i32,
    #[field(public)]
    m11: i32,
    #[field(public)]
    m12: i32,
    #[field(public)]
    m13: i32,
    #[field(public)]
    m20: i32,
    #[field(public)]
    m21: i32,
    #[field(public)]
    m22: i32,
    #[field(public)]
    m23: i32,
}

#[java_methods]
impl AffineTrans {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::<init>({this:?})");

        // All elements start at 0 (AffineTrans()).
        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(public, final)]
    async fn set_identity(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::setIdentity({this:?})");

        Self::set_affine(jvm, &this, Affine::from(DAffine3::IDENTITY)).await
    }

    #[method(public, final)]
    async fn mul(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, a: ClassInstanceRef<AffineTrans>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::mul({this:?}, {a:?})");

        let product = Self::affine(jvm, &this).await?.multiply(Self::affine(jvm, &a).await?);
        Self::set_affine(jvm, &this, product).await
    }

    #[method(public, final, name = "mul")]
    async fn mul_pair(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        a1: ClassInstanceRef<AffineTrans>,
        a2: ClassInstanceRef<AffineTrans>,
    ) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::mul({this:?}, {a1:?}, {a2:?})");

        let product = Self::affine(jvm, &a1).await?.multiply(Self::affine(jvm, &a2).await?);
        Self::set_affine(jvm, &this, product).await
    }

    #[method(public, final)]
    async fn rotation_x(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, r: i32) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::rotationX({this:?}, {r})");

        let mut affine = Self::affine(jvm, &this).await?;
        affine.set_rotation(DMat3::from_rotation_x(Angle(r).radians()));
        Self::set_affine(jvm, &this, affine).await
    }

    #[method(public, final)]
    async fn rotation_y(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, r: i32) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::rotationY({this:?}, {r})");

        let mut affine = Self::affine(jvm, &this).await?;
        affine.set_rotation(DMat3::from_rotation_y(Angle(r).radians()));
        Self::set_affine(jvm, &this, affine).await
    }

    #[method(public, final)]
    async fn rotation_z(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, r: i32) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::rotationZ({this:?}, {r})");

        let mut affine = Self::affine(jvm, &this).await?;
        affine.set_rotation(DMat3::from_rotation_z(Angle(r).radians()));
        Self::set_affine(jvm, &this, affine).await
    }

    #[method(public, final)]
    async fn look_at(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        pos: ClassInstanceRef<Vector3D>,
        look: ClassInstanceRef<Vector3D>,
        up: ClassInstanceRef<Vector3D>,
    ) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::lookAt({this:?}, {pos:?}, {look:?}, {up:?})");

        // The javadoc calls `look` the reference point, the programming manual (§4.2.2) the facing direction; it is
        // taken as the direction, as the native setViewTrans does.
        let view = Affine::view(
            Vector3D::vector(jvm, &pos).await?,
            Vector3D::vector(jvm, &look).await?,
            Vector3D::vector(jvm, &up).await?,
        );
        Self::set_affine(jvm, &this, view).await
    }

    pub async fn affine(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Affine> {
        if this.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "affine transform").await);
        }
        let class = "com/mascotcapsule/micro3d/v3/AffineTrans";
        let rows = [
            AffineRow {
                rotation: [
                    Fixed(jvm.get_field(this, class, "m00", "I").await?),
                    Fixed(jvm.get_field(this, class, "m01", "I").await?),
                    Fixed(jvm.get_field(this, class, "m02", "I").await?),
                ],
                translation: jvm.get_field(this, class, "m03", "I").await?,
            },
            AffineRow {
                rotation: [
                    Fixed(jvm.get_field(this, class, "m10", "I").await?),
                    Fixed(jvm.get_field(this, class, "m11", "I").await?),
                    Fixed(jvm.get_field(this, class, "m12", "I").await?),
                ],
                translation: jvm.get_field(this, class, "m13", "I").await?,
            },
            AffineRow {
                rotation: [
                    Fixed(jvm.get_field(this, class, "m20", "I").await?),
                    Fixed(jvm.get_field(this, class, "m21", "I").await?),
                    Fixed(jvm.get_field(this, class, "m22", "I").await?),
                ],
                translation: jvm.get_field(this, class, "m23", "I").await?,
            },
        ];
        Ok(Affine { rows })
    }

    async fn set_affine(jvm: &Jvm, this: &ClassInstanceRef<Self>, affine: Affine) -> JvmResult<()> {
        let class = "com/mascotcapsule/micro3d/v3/AffineTrans";
        let [
            AffineRow {
                rotation: [m00, m01, m02],
                translation: m03,
            },
            AffineRow {
                rotation: [m10, m11, m12],
                translation: m13,
            },
            AffineRow {
                rotation: [m20, m21, m22],
                translation: m23,
            },
        ] = affine.rows;
        jvm.put_field(this, class, "m00", "I", m00.0).await?;
        jvm.put_field(this, class, "m01", "I", m01.0).await?;
        jvm.put_field(this, class, "m02", "I", m02.0).await?;
        jvm.put_field(this, class, "m03", "I", m03).await?;
        jvm.put_field(this, class, "m10", "I", m10.0).await?;
        jvm.put_field(this, class, "m11", "I", m11.0).await?;
        jvm.put_field(this, class, "m12", "I", m12.0).await?;
        jvm.put_field(this, class, "m13", "I", m13).await?;
        jvm.put_field(this, class, "m20", "I", m20.0).await?;
        jvm.put_field(this, class, "m21", "I", m21.0).await?;
        jvm.put_field(this, class, "m22", "I", m22.0).await?;
        jvm.put_field(this, class, "m23", "I", m23).await
    }
}
