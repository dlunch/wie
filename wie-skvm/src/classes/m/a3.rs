use bytemuck::{Zeroable, cast, cast_slice_mut};
use glam::DAffine3;
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_micro3d::fixed::{Affine, AffineRow, Fixed};

use crate::classes::m::V3;

// class m.A3
#[java_class(name = "m/A3", public)]
pub struct A3 {
    // The 12 elements of an `Affine`, row by row.
    #[field(public)]
    mat: ClassInstanceRef<Array<i32>>,
}

#[java_methods]
impl A3 {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("m.A3::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        let mat = jvm.instantiate_array("I", size_of::<Affine>() / size_of::<i32>()).await?;
        jvm.put_field(&this, "m/A3", "mat", "[I", mat).await
    }

    #[method(public)]
    async fn set(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, a: ClassInstanceRef<A3>) -> JvmResult<()> {
        tracing::debug!("m.A3::set({this:?}, {a:?})");

        let affine = Self::affine(jvm, &a).await?;
        Self::set_affine(jvm, &this, affine).await
    }

    #[allow(clippy::too_many_arguments)]
    #[method(public, name = "set")]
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
        tracing::debug!("m.A3::set({this:?}, {m00}, {m01}, {m02}, {m03}, {m10}, {m11}, {m12}, {m13}, {m20}, {m21}, {m22}, {m23})");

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

    #[method(public)]
    async fn ident(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("m.A3::ident({this:?})");

        Self::set_affine(jvm, &this, Affine::from(DAffine3::IDENTITY)).await
    }

    #[method(public)]
    async fn trans(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        source: ClassInstanceRef<V3>,
        destination: ClassInstanceRef<V3>,
    ) -> JvmResult<()> {
        tracing::debug!("m.A3::trans({this:?}, {source:?}, {destination:?})");

        let point = Self::affine(jvm, &this).await?.transform(V3::vector(jvm, &source).await?);
        V3::set_vector(jvm, &destination, point).await
    }

    #[method(public)]
    async fn mul(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, a: ClassInstanceRef<A3>, b: ClassInstanceRef<A3>) -> JvmResult<()> {
        tracing::debug!("m.A3::mul({this:?}, {a:?}, {b:?})");

        let product = Self::affine(jvm, &a).await?.multiply(Self::affine(jvm, &b).await?);
        Self::set_affine(jvm, &this, product).await
    }

    pub async fn affine(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Affine> {
        if this.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "affine transform").await);
        }
        let mat: ClassInstanceRef<Array<i32>> = jvm.get_field(this, "m/A3", "mat", "[I").await?;
        let mut affine = Affine::zeroed();
        let elements: &mut [i32] = cast_slice_mut(affine.rows.as_mut_slice());
        elements.copy_from_slice(&jvm.load_array(&mat, 0, elements.len()).await?);
        Ok(affine)
    }

    pub async fn set_affine(jvm: &Jvm, this: &ClassInstanceRef<Self>, affine: Affine) -> JvmResult<()> {
        if this.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "affine transform").await);
        }
        let mat: ClassInstanceRef<Array<i32>> = jvm.get_field(this, "m/A3", "mat", "[I").await?;
        jvm.store_array(&mat, 0, cast::<Affine, [i32; 12]>(affine)).await
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use bytemuck::cast;
    use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
    use test_utils::run_jvm_test;
    use wie_micro3d::fixed::Affine;

    use super::A3;

    async fn matrix(jvm: &Jvm, rows: [[i32; 4]; 3]) -> JvmResult<ClassInstanceRef<A3>> {
        let matrix = jvm.new_class("m/A3", "()V", ()).await?.into();
        A3::set_affine(jvm, &matrix, cast::<_, Affine>(rows)).await?;
        Ok(matrix)
    }

    #[test]
    fn mul_accepts_this_as_either_operand() {
        run_jvm_test(Box::new([crate::get_protos().into()]), |jvm| async move {
            // A quarter turn about z and a move by (10, 20, 30); the turn is applied last in the product.
            let turn = [[0, -4096, 0, 0], [4096, 0, 0, 0], [0, 0, 4096, 0]];
            let shift = [[4096, 0, 0, 10], [0, 4096, 0, 20], [0, 0, 4096, 30]];
            let product = [[0, -4096, 0, -20], [4096, 0, 0, 10], [0, 0, 4096, 30]];

            let left = matrix(&jvm, turn).await?;
            let right = matrix(&jvm, shift).await?;
            let _: () = jvm.invoke_virtual(&left, "m/A3", "mul", "(Lm/A3;Lm/A3;)V", (left.clone(), right)).await?;
            assert_eq!(cast::<_, [[i32; 4]; 3]>(A3::affine(&jvm, &left).await?), product);

            let left = matrix(&jvm, turn).await?;
            let right = matrix(&jvm, shift).await?;
            let _: () = jvm
                .invoke_virtual(&right, "m/A3", "mul", "(Lm/A3;Lm/A3;)V", (left, right.clone()))
                .await?;
            assert_eq!(cast::<_, [[i32; 4]; 3]>(A3::affine(&jvm, &right).await?), product);
            Ok(())
        })
        .unwrap();
    }
}
