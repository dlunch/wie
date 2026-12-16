use alloc::vec::Vec;
use core::slice;

use bytemuck::{Zeroable, cast_slice_mut};
use glam::{DAffine3, DMat3};
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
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

    #[method(constructor, public)]
    async fn init_with_rows(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, a: ClassInstanceRef<Array<Array<i32>>>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::<init>({this:?}, {a:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.invoke_virtual(&this, "com/mascotcapsule/micro3d/v3/AffineTrans", "set", "([[I)V", (a,))
            .await
    }

    #[method(public, final)]
    async fn set(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, a: ClassInstanceRef<AffineTrans>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::set({this:?}, {a:?})");

        let affine = Self::affine(jvm, &a).await?;
        Self::set_affine(jvm, &this, affine).await
    }

    #[allow(clippy::too_many_arguments)]
    #[method(public, final, name = "set")]
    async fn set_components(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        m00: i32,
        m01: i32,
        m02: i32,
        m03: i32,
        m10: i32,
        m11: i32,
        m12: i32,
        m13: i32,
        m20: i32,
        m21: i32,
        m22: i32,
        m23: i32,
    ) -> JvmResult<()> {
        tracing::debug!(
            "com.mascotcapsule.micro3d.v3.AffineTrans::set({this:?}, {m00}, {m01}, {m02}, {m03}, {m10}, {m11}, {m12}, {m13}, {m20}, {m21}, {m22}, {m23})"
        );

        let affine = Affine {
            rows: [
                AffineRow {
                    rotation: [Fixed(m00), Fixed(m01), Fixed(m02)],
                    translation: m03,
                },
                AffineRow {
                    rotation: [Fixed(m10), Fixed(m11), Fixed(m12)],
                    translation: m13,
                },
                AffineRow {
                    rotation: [Fixed(m20), Fixed(m21), Fixed(m22)],
                    translation: m23,
                },
            ],
        };
        Self::set_affine(jvm, &this, affine).await
    }

    #[method(public, final, name = "set")]
    async fn set_elements(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, a: ClassInstanceRef<Array<i32>>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::set({this:?}, {a:?})");

        if a.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "a").await);
        }
        let mut affine = Affine::zeroed();
        let elements: &mut [i32] = cast_slice_mut(affine.rows.as_mut_slice());
        if jvm.array_length(&a).await? < elements.len() {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "a").await);
        }
        elements.copy_from_slice(&jvm.load_array(&a, 0, elements.len()).await?);
        Self::set_affine(jvm, &this, affine).await
    }

    #[method(public, final, name = "set")]
    async fn set_rows(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, a: ClassInstanceRef<Array<Array<i32>>>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::set({this:?}, {a:?})");

        if a.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "a").await);
        }
        let mut affine = Affine::zeroed();
        if jvm.array_length(&a).await? < affine.rows.len() {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "a").await);
        }
        let arrays: Vec<ClassInstanceRef<Array<i32>>> = jvm.load_array(&a, 0, affine.rows.len()).await?;
        for (row, array) in affine.rows.iter_mut().zip(&arrays) {
            if array.is_null() {
                return Err(jvm.exception("java/lang/NullPointerException", "a").await);
            }
            let elements: &mut [i32] = cast_slice_mut(slice::from_mut(row));
            if jvm.array_length(array).await? < elements.len() {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "a").await);
            }
            elements.copy_from_slice(&jvm.load_array(array, 0, elements.len()).await?);
        }
        Self::set_affine(jvm, &this, affine).await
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
    async fn set_rotation_x(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, r: i32) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::setRotationX({this:?}, {r})");

        jvm.invoke_virtual(&this, "com/mascotcapsule/micro3d/v3/AffineTrans", "rotationX", "(I)V", (r,))
            .await
    }

    #[method(public, final)]
    async fn set_rotation_y(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, r: i32) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::setRotationY({this:?}, {r})");

        jvm.invoke_virtual(&this, "com/mascotcapsule/micro3d/v3/AffineTrans", "rotationY", "(I)V", (r,))
            .await
    }

    #[method(public, final)]
    async fn multiply(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, a: ClassInstanceRef<AffineTrans>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::multiply({this:?}, {a:?})");

        jvm.invoke_virtual(
            &this,
            "com/mascotcapsule/micro3d/v3/AffineTrans",
            "mul",
            "(Lcom/mascotcapsule/micro3d/v3/AffineTrans;)V",
            (a,),
        )
        .await
    }

    #[method(public, final, name = "multiply")]
    async fn multiply_pair(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        a1: ClassInstanceRef<AffineTrans>,
        a2: ClassInstanceRef<AffineTrans>,
    ) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::multiply({this:?}, {a1:?}, {a2:?})");

        jvm.invoke_virtual(
            &this,
            "com/mascotcapsule/micro3d/v3/AffineTrans",
            "mul",
            "(Lcom/mascotcapsule/micro3d/v3/AffineTrans;Lcom/mascotcapsule/micro3d/v3/AffineTrans;)V",
            (a1, a2),
        )
        .await
    }

    #[method(public, final)]
    async fn transform(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        v: ClassInstanceRef<Vector3D>,
    ) -> JvmResult<ClassInstanceRef<Vector3D>> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::transform({this:?}, {v:?})");

        let point = Self::affine(jvm, &this).await?.transform(Vector3D::vector(jvm, &v).await?);
        Ok(jvm
            .new_class("com/mascotcapsule/micro3d/v3/Vector3D", "(III)V", (point.x, point.y, point.z))
            .await?
            .into())
    }

    #[method(public, final)]
    async fn trans_point(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        v: ClassInstanceRef<Vector3D>,
    ) -> JvmResult<ClassInstanceRef<Vector3D>> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::transPoint({this:?}, {v:?})");

        jvm.invoke_virtual(
            &this,
            "com/mascotcapsule/micro3d/v3/AffineTrans",
            "transform",
            "(Lcom/mascotcapsule/micro3d/v3/Vector3D;)Lcom/mascotcapsule/micro3d/v3/Vector3D;",
            (v,),
        )
        .await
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

    #[method(public, final)]
    async fn set_view_trans(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        pos: ClassInstanceRef<Vector3D>,
        look: ClassInstanceRef<Vector3D>,
        up: ClassInstanceRef<Vector3D>,
    ) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.AffineTrans::setViewTrans({this:?}, {pos:?}, {look:?}, {up:?})");

        jvm.invoke_virtual(
            &this,
            "com/mascotcapsule/micro3d/v3/AffineTrans",
            "lookAt",
            "(Lcom/mascotcapsule/micro3d/v3/Vector3D;Lcom/mascotcapsule/micro3d/v3/Vector3D;Lcom/mascotcapsule/micro3d/v3/Vector3D;)V",
            (pos, look, up),
        )
        .await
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

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use jvm::{Array, ClassInstanceRef};
    use test_utils::run_jvm_test;

    use crate::classes::com::mascotcapsule::micro3d::v3::Vector3D;

    #[test]
    fn rows_constructor_sets_the_matrix_row_by_row() {
        run_jvm_test(Box::new([crate::get_protos().into()]), |jvm| async move {
            let rows = jvm.instantiate_array("[I", 3).await?;
            for (index, row) in [[2048, 0, 0, 10], [0, 2048, 0, 20], [0, 0, 2048, 30]].into_iter().enumerate() {
                let array = jvm.instantiate_array("I", 4).await?;
                jvm.store_array(&array, 0, row).await?;
                jvm.store_array(&rows, index, [array]).await?;
            }
            let trans = jvm
                .new_class(
                    "com/mascotcapsule/micro3d/v3/AffineTrans",
                    "([[I)V",
                    (ClassInstanceRef::<Array<Array<i32>>>::from(rows),),
                )
                .await?;
            let point = jvm.new_class("com/mascotcapsule/micro3d/v3/Vector3D", "(III)V", (1, -1, 3)).await?;

            let transformed: ClassInstanceRef<Vector3D> = jvm
                .invoke_virtual(
                    &trans,
                    "com/mascotcapsule/micro3d/v3/AffineTrans",
                    "transform",
                    "(Lcom/mascotcapsule/micro3d/v3/Vector3D;)Lcom/mascotcapsule/micro3d/v3/Vector3D;",
                    (point,),
                )
                .await?;
            assert_eq!(Vector3D::vector(&jvm, &transformed).await?.to_array(), [11, 20, 32]);
            Ok(())
        })
        .unwrap();
    }
}
