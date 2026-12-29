use alloc::vec::Vec;

use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::render::texture::TEXTURE_UNITS;
use wie_jvm_support::WieJvmContext;
use wie_m3g_core::geometry::{Hit, Ray};

use crate::classes::javax::microedition::m3g::Node;

// class javax.microedition.m3g.RayIntersection
#[java_class(name = "javax/microedition/m3g/RayIntersection", public)]
pub struct RayIntersection {
    #[field(private)]
    intersected: ClassInstanceRef<Node>,
    #[field(private)]
    submesh: i32,
    #[field(private)]
    distance: f32,
    #[field(private)]
    ray: ClassInstanceRef<Array<f32>>,
    #[field(private)]
    normalX: f32,
    #[field(private)]
    normalY: f32,
    #[field(private)]
    normalZ: f32,
    #[field(private)]
    coordinates: ClassInstanceRef<Array<f32>>,
}

#[java_methods]
impl RayIntersection {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.RayIntersection::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        let ray = jvm.instantiate_array("F", 6).await?;
        jvm.store_array(&ray, 5, [1.0f32]).await?;
        jvm.put_field(&this, "javax/microedition/m3g/RayIntersection", "ray", "[F", ray).await?;
        jvm.put_field(&this, "javax/microedition/m3g/RayIntersection", "normalZ", "F", 1.0f32)
            .await?;
        let coords = jvm.instantiate_array("F", 2 * TEXTURE_UNITS).await?;
        jvm.put_field(&this, "javax/microedition/m3g/RayIntersection", "coordinates", "[F", coords)
            .await
    }

    pub async fn store(jvm: &Jvm, this: &ClassInstanceRef<Self>, node: ClassInstanceRef<Node>, ray: &Ray, hit: Hit) -> JvmResult<()> {
        jvm.put_field(
            this,
            "javax/microedition/m3g/RayIntersection",
            "intersected",
            "Ljavax/microedition/m3g/Node;",
            node,
        )
        .await?;
        jvm.put_field(this, "javax/microedition/m3g/RayIntersection", "submesh", "I", hit.submesh as i32)
            .await?;
        jvm.put_field(this, "javax/microedition/m3g/RayIntersection", "distance", "F", hit.distance)
            .await?;
        jvm.put_field(this, "javax/microedition/m3g/RayIntersection", "normalX", "F", hit.normal.x)
            .await?;
        jvm.put_field(this, "javax/microedition/m3g/RayIntersection", "normalY", "F", hit.normal.y)
            .await?;
        jvm.put_field(this, "javax/microedition/m3g/RayIntersection", "normalZ", "F", hit.normal.z)
            .await?;
        let array: ClassInstanceRef<Array<f32>> = jvm.get_field(this, "javax/microedition/m3g/RayIntersection", "ray", "[F").await?;
        jvm.store_array(&array, 0, ray.origin.to_array().into_iter().chain(ray.direction.to_array()))
            .await?;
        let coords: ClassInstanceRef<Array<f32>> = jvm.get_field(this, "javax/microedition/m3g/RayIntersection", "coordinates", "[F").await?;
        jvm.store_array(&coords, 0, hit.tex_coords.into_iter().flat_map(|uv| uv.to_array())).await
    }

    #[method(public)]
    async fn get_intersected(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Node>> {
        tracing::debug!("javax.microedition.m3g.RayIntersection::getIntersected({this:?})");

        jvm.get_field(
            &this,
            "javax/microedition/m3g/RayIntersection",
            "intersected",
            "Ljavax/microedition/m3g/Node;",
        )
        .await
    }

    #[method(public)]
    async fn get_ray(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, ray: ClassInstanceRef<Array<f32>>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.RayIntersection::getRay({this:?}, {ray:?})");

        if ray.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "ray").await);
        }
        if jvm.array_length(&ray).await? < 6 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "ray length").await);
        }
        let array: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/RayIntersection", "ray", "[F").await?;
        let values: Vec<f32> = jvm.load_array(&array, 0, 6).await?;
        jvm.store_array(&ray, 0, values).await
    }

    #[method(public)]
    async fn get_distance(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.RayIntersection::getDistance({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/RayIntersection", "distance", "F").await
    }

    #[method(public)]
    async fn get_submesh_index(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.RayIntersection::getSubmeshIndex({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/RayIntersection", "submesh", "I").await
    }

    #[method(public)]
    async fn get_texture_s(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, index: i32) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.RayIntersection::getTextureS({this:?}, {index})");

        Self::coordinate(jvm, &this, index, 0).await
    }

    #[method(public)]
    async fn get_texture_t(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, index: i32) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.RayIntersection::getTextureT({this:?}, {index})");

        Self::coordinate(jvm, &this, index, 1).await
    }

    async fn coordinate(jvm: &Jvm, this: &ClassInstanceRef<Self>, index: i32, axis: usize) -> JvmResult<f32> {
        if index as usize >= TEXTURE_UNITS {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "texture unit").await);
        }
        let coords: ClassInstanceRef<Array<f32>> = jvm.get_field(this, "javax/microedition/m3g/RayIntersection", "coordinates", "[F").await?;
        let values: Vec<f32> = jvm.load_array(&coords, 2 * index as usize + axis, 1).await?;
        Ok(values[0])
    }

    #[method(public)]
    async fn get_normal_x(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.RayIntersection::getNormalX({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/RayIntersection", "normalX", "F").await
    }

    #[method(public)]
    async fn get_normal_y(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.RayIntersection::getNormalY({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/RayIntersection", "normalY", "F").await
    }

    #[method(public)]
    async fn get_normal_z(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.RayIntersection::getNormalZ({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/RayIntersection", "normalZ", "F").await
    }
}
