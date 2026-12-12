use alloc::vec::Vec;

use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::m3g::IndexBuffer;

enum Indices {
    First(i32),
    Explicit(ClassInstanceRef<Array<i32>>),
}

// class javax.microedition.m3g.TriangleStripArray
#[java_class(
    name = "javax/microedition/m3g/TriangleStripArray",
    extends = "javax/microedition/m3g/IndexBuffer",
    public
)]
pub struct TriangleStripArray {
    #[field(private)]
    indices: ClassInstanceRef<Array<i32>>,
    #[field(private)]
    stripLengths: ClassInstanceRef<Array<i32>>,
}

#[java_methods]
impl TriangleStripArray {
    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        indices: ClassInstanceRef<Array<i32>>,
        strip_lengths: ClassInstanceRef<Array<i32>>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.TriangleStripArray::<init>({this:?}, {indices:?}, {strip_lengths:?})");

        if indices.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "indices").await);
        }
        Self::initialize(jvm, this, Indices::Explicit(indices), strip_lengths).await
    }

    #[method(constructor, public)]
    async fn init_sequential(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        first_index: i32,
        strip_lengths: ClassInstanceRef<Array<i32>>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.TriangleStripArray::<init>({this:?}, {first_index}, {strip_lengths:?})");

        Self::initialize(jvm, this, Indices::First(first_index), strip_lengths).await
    }

    async fn initialize(jvm: &Jvm, this: ClassInstanceRef<Self>, indices: Indices, strip_lengths: ClassInstanceRef<Array<i32>>) -> JvmResult<()> {
        let _: () = jvm
            .invoke_special(&this, "javax/microedition/m3g/IndexBuffer", "<init>", "()V", ())
            .await?;
        if strip_lengths.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "strip lengths").await);
        }
        let lengths: Vec<i32> = jvm.load_array(&strip_lengths, 0, jvm.array_length(&strip_lengths).await?).await?;
        if lengths.is_empty() || lengths.iter().any(|&n| n < 3) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "strip lengths").await);
        }
        let count: i64 = lengths.iter().map(|&n| n as i64).sum();
        let values = match indices {
            Indices::First(first) => {
                if first < 0 || first as i64 + count > 65535 {
                    return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "vertex range").await);
                }
                (first..first + count as i32).collect()
            }
            Indices::Explicit(indices) => {
                let length = jvm.array_length(&indices).await?;
                if count > length as i64 {
                    return Err(jvm.exception("java/lang/IllegalArgumentException", "too few indices").await);
                }
                let mut values: Vec<i32> = jvm.load_array(&indices, 0, length).await?;
                if values.iter().any(|&i| !(0..=65535).contains(&i)) {
                    return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "vertex index").await);
                }
                values.truncate(count as usize);
                values
            }
        };
        let copy = jvm.instantiate_array("I", values.len()).await?;
        jvm.store_array(&copy, 0, values).await?;
        let strips = jvm.instantiate_array("I", lengths.len()).await?;
        jvm.store_array(&strips, 0, lengths).await?;
        jvm.put_field(&this, "javax/microedition/m3g/TriangleStripArray", "indices", "[I", copy)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/TriangleStripArray", "stripLengths", "[I", strips)
            .await
    }

    pub async fn triangles(jvm: &Jvm, this: &ClassInstanceRef<IndexBuffer>, vertex_count: Option<usize>) -> JvmResult<Vec<[usize; 3]>> {
        let indices: ClassInstanceRef<Array<i32>> = jvm.get_field(this, "javax/microedition/m3g/TriangleStripArray", "indices", "[I").await?;
        let lengths: ClassInstanceRef<Array<i32>> = jvm
            .get_field(this, "javax/microedition/m3g/TriangleStripArray", "stripLengths", "[I")
            .await?;
        let values: Vec<i32> = jvm.load_array(&indices, 0, jvm.array_length(&indices).await?).await?;
        if let Some(count) = vertex_count
            && values.iter().any(|&index| index as usize >= count)
        {
            return Err(jvm.exception("java/lang/IllegalStateException", "vertex index").await);
        }
        let lengths: Vec<i32> = jvm.load_array(&lengths, 0, jvm.array_length(&lengths).await?).await?;
        let mut triangles = Vec::new();
        let mut offset = 0;
        for length in lengths {
            let end = offset + length as usize;
            for (i, window) in values[offset..end].windows(3).enumerate() {
                let mut triangle = [window[0] as usize, window[1] as usize, window[2] as usize];
                if i % 2 == 1 {
                    triangle.swap(0, 1);
                }
                triangles.push(triangle);
            }
            offset = end;
        }
        Ok(triangles)
    }
}
