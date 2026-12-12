use alloc::vec::Vec;

use glam::Vec3;
use jvm::{Array, ArrayElement, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;

// class javax.microedition.m3g.VertexArray
#[java_class(name = "javax/microedition/m3g/VertexArray", extends = "javax/microedition/m3g/Object3D", public)]
pub struct VertexArray {
    #[field(private)]
    count: i32,
    #[field(private)]
    components: i32,
    #[field(private)]
    componentSize: i32,
    #[field(private)]
    values: ClassInstanceRef<Array<i16>>,
}

#[java_methods]
impl VertexArray {
    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        num_vertices: i32,
        num_components: i32,
        component_size: i32,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.VertexArray::<init>({this:?}, {num_vertices}, {num_components}, {component_size})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await?;
        if !(1..=65535).contains(&num_vertices) || !(2..=4).contains(&num_components) || !(1..=2).contains(&component_size) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "vertex dimensions").await);
        }
        let values = jvm.instantiate_array("S", (num_vertices * num_components) as usize).await?;
        jvm.put_field(&this, "javax/microedition/m3g/VertexArray", "count", "I", num_vertices)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/VertexArray", "components", "I", num_components)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/VertexArray", "componentSize", "I", component_size)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/VertexArray", "values", "[S", values).await
    }

    #[method(public)]
    async fn set(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        first_vertex: i32,
        num_vertices: i32,
        values: ClassInstanceRef<Array<i16>>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.VertexArray::set({this:?}, {first_vertex}, {num_vertices}, {values:?})");

        Self::set_range(jvm, &this, first_vertex, num_vertices, values).await
    }

    #[method(name = "set", public)]
    async fn set_bytes(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        first_vertex: i32,
        num_vertices: i32,
        values: ClassInstanceRef<Array<i8>>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.VertexArray::set({this:?}, {first_vertex}, {num_vertices}, {values:?})");

        Self::set_range(jvm, &this, first_vertex, num_vertices, values).await
    }

    async fn set_range<T: ArrayElement + Into<i16> + Send + Sync>(
        jvm: &Jvm,
        this: &ClassInstanceRef<Self>,
        first: i32,
        count: i32,
        values: ClassInstanceRef<Array<T>>,
    ) -> JvmResult<()> {
        let (array, offset, length) = Self::range(jvm, this, first, count, &values).await?;
        let data: Vec<T> = jvm.load_array(&values, 0, length).await?;
        jvm.store_array(&array, offset, data.into_iter().map(Into::<i16>::into)).await
    }

    async fn range<T: ArrayElement + Send + Sync>(
        jvm: &Jvm,
        this: &ClassInstanceRef<Self>,
        first: i32,
        count: i32,
        values: &ClassInstanceRef<Array<T>>,
    ) -> JvmResult<(ClassInstanceRef<Array<i16>>, usize, usize)> {
        if values.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "values").await);
        }
        let size: i32 = jvm.get_field(this, "javax/microedition/m3g/VertexArray", "componentSize", "I").await?;
        if size_of::<T>() != size as usize {
            return Err(jvm.exception("java/lang/IllegalStateException", "component size").await);
        }
        let components: i32 = jvm.get_field(this, "javax/microedition/m3g/VertexArray", "components", "I").await?;
        let total: i32 = jvm.get_field(this, "javax/microedition/m3g/VertexArray", "count", "I").await?;
        if count < 0 || count as i64 * components as i64 > jvm.array_length(values).await? as i64 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "vertex count").await);
        }
        if first < 0 || first > total - count {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "vertex range").await);
        }
        let array: ClassInstanceRef<Array<i16>> = jvm.get_field(this, "javax/microedition/m3g/VertexArray", "values", "[S").await?;
        Ok((array, (first * components) as usize, (count * components) as usize))
    }

    pub async fn decode(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Vec<Vec3>> {
        let components: i32 = jvm.get_field(this, "javax/microedition/m3g/VertexArray", "components", "I").await?;
        let array: ClassInstanceRef<Array<i16>> = jvm.get_field(this, "javax/microedition/m3g/VertexArray", "values", "[S").await?;
        let values: Vec<i16> = jvm.load_array(&array, 0, jvm.array_length(&array).await?).await?;
        Ok(values
            .chunks_exact(components as usize)
            .map(|v| Vec3::new(v[0] as f32, v[1] as f32, v.get(2).copied().unwrap_or_default() as f32))
            .collect())
    }

    #[method(public)]
    async fn get_vertex_count(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.VertexArray::getVertexCount({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/VertexArray", "count", "I").await
    }

    #[method(public)]
    async fn get_component_count(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.VertexArray::getComponentCount({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/VertexArray", "components", "I").await
    }

    #[method(public)]
    async fn get_component_type(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.VertexArray::getComponentType({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/VertexArray", "componentSize", "I").await
    }

    #[method(public)]
    async fn get(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        first: i32,
        count: i32,
        values: ClassInstanceRef<Array<i16>>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.VertexArray::get({this:?}, {first}, {count}, {values:?})");

        let (array, offset, length) = Self::range(jvm, &this, first, count, &values).await?;
        let data: Vec<i16> = jvm.load_array(&array, offset, length).await?;
        jvm.store_array(&values, 0, data).await
    }

    #[method(name = "get", public)]
    async fn get_bytes(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        first: i32,
        count: i32,
        values: ClassInstanceRef<Array<i8>>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.VertexArray::get({this:?}, {first}, {count}, {values:?})");

        let (array, offset, length) = Self::range(jvm, &this, first, count, &values).await?;
        let data: Vec<i16> = jvm.load_array(&array, offset, length).await?;
        jvm.store_array(&values, 0, data.into_iter().map(|v| v as i8)).await
    }
}
