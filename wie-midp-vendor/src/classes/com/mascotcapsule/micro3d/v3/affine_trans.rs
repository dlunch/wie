use bytemuck::Zeroable;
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
    // Row by row; the fourth column is the translation.
    const ELEMENTS: [[&str; 4]; 3] = [["m00", "m01", "m02", "m03"], ["m10", "m11", "m12", "m13"], ["m20", "m21", "m22", "m23"]];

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
        let mut affine = Affine::zeroed();
        for (row, names) in affine.rows.iter_mut().zip(Self::ELEMENTS) {
            for (element, name) in row.rotation.iter_mut().zip(names) {
                *element = Fixed(jvm.get_field(this, "com/mascotcapsule/micro3d/v3/AffineTrans", name, "I").await?);
            }
            row.translation = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/AffineTrans", names[3], "I").await?;
        }
        Ok(affine)
    }

    async fn set_affine(jvm: &Jvm, this: &ClassInstanceRef<Self>, affine: Affine) -> JvmResult<()> {
        for (AffineRow { rotation, translation }, names) in affine.rows.into_iter().zip(Self::ELEMENTS) {
            for (element, name) in rotation.into_iter().zip(names) {
                jvm.put_field(this, "com/mascotcapsule/micro3d/v3/AffineTrans", name, "I", element.0)
                    .await?;
            }
            jvm.put_field(this, "com/mascotcapsule/micro3d/v3/AffineTrans", names[3], "I", translation)
                .await?;
        }
        Ok(())
    }
}
