use alloc::{collections::BTreeMap, sync::Arc, vec, vec::Vec};

use glam::{Mat4, Vec2, Vec3, Vec4};
use jvm::{Array, ClassInstance, ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::{lang::Object, util::Hashtable};

use wie_backend::{
    canvas::{ArgbPixel, Clip, Color, PixelType},
    render::{
        fragment::{BlendFactor, FragmentState},
        lighting::Light as RenderLight,
        target::Target,
        texture::{TEXTURE_UNITS, Texture},
        vertex::{self, Vertex, VertexState},
    },
};
use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::{Graphics, Image};

use crate::{
    classes::javax::microedition::m3g::{
        Appearance, Background, Camera, CompositingMode, Fog, Group, Image2D, IndexBuffer, Light, Material, Mesh, MorphingMesh, Node, PolygonMode,
        RayIntersection, SkinnedMesh, Sprite3D, Texture2D, Transform, Transformable, TriangleStripArray, VertexBuffer, World,
    },
    geometry::{Ray, SpriteQuad, ViewPick},
};

struct Submesh {
    mesh: Option<ClassInstanceRef<Mesh>>,
    index: usize,
    buffer: ClassInstanceRef<VertexBuffer>,
    indices: ClassInstanceRef<IndexBuffer>,
}

enum Geometry {
    Submesh(Submesh),
    Sprite(ClassInstanceRef<Sprite3D>),
}

struct Visible {
    geometry: Geometry,
    appearance: ClassInstanceRef<Appearance>,
    model: Mat4,
    scope: i32,
    alpha: f32,
}

enum Traversal {
    Render,
    Pick,
}

struct BoundSurface {
    image: ClassInstanceRef<Image>,
    format: i32,
    lcdui_clip: Option<Clip>,
    origin_x: i32,
    origin_y: i32,
}

struct DrawContext {
    view: Mat4,
    projection: Mat4,
    viewport: Vec2,
    lights: Vec<(i32, RenderLight)>,
    images: BTreeMap<usize, Arc<[Color]>>,
}

struct Draw {
    layer: i32,
    /// Eye-space depth for blended draws; None for opaque draws.
    distance: Option<f32>,
    vertex_state: VertexState,
    vertices: Vec<Vertex>,
    triangles: Vec<[usize; 3]>,
    fragment_state: FragmentState,
}

// class javax.microedition.m3g.Graphics3D
#[java_class(name = "javax/microedition/m3g/Graphics3D", public)]
pub struct Graphics3D {
    #[field(public, static, final)]
    ANTIALIAS: i32,
    #[field(public, static, final)]
    DITHER: i32,
    #[field(public, static, final)]
    TRUE_COLOR: i32,
    #[field(public, static, final)]
    OVERWRITE: i32,
    #[field(private, static, final)]
    instance: ClassInstanceRef<Graphics3D>,
    #[field(private)]
    target: ClassInstanceRef<Object>,
    #[field(private)]
    hints: i32,
    #[field(private)]
    image: ClassInstanceRef<Image>,
    #[field(private)]
    format: i32,
    #[field(private)]
    depth: ClassInstanceRef<Array<f32>>,
    #[field(private)]
    near: f32,
    #[field(private)]
    far: f32,
    #[field(private)]
    camera: ClassInstanceRef<Camera>,
    #[field(private)]
    cameraTransform: ClassInstanceRef<Array<f32>>,
    #[field(private)]
    lights: ClassInstanceRef<Array<Light>>,
    #[field(private)]
    lightTransforms: ClassInstanceRef<Array<f32>>,
    #[field(private)]
    clipX: i32,
    #[field(private)]
    clipY: i32,
    #[field(private)]
    clipWidth: i32,
    #[field(private)]
    clipHeight: i32,
    #[field(private)]
    originX: i32,
    #[field(private)]
    originY: i32,
    #[field(private)]
    viewportX: i32,
    #[field(private)]
    viewportY: i32,
    #[field(private)]
    viewportWidth: i32,
    #[field(private)]
    viewportHeight: i32,
}

#[java_methods]
impl Graphics3D {
    const ANTIALIAS: i32 = 2;
    const DITHER: i32 = 4;
    const TRUE_COLOR: i32 = 8;
    const OVERWRITE: i32 = 16;
    const MAX_VIEWPORT: i32 = 4096;
    const MAX_LIGHTS: usize = 8;
    pub const MAX_TRANSFORMS_PER_VERTEX: usize = 4;

    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::<clinit>()");

        jvm.put_static_field("javax/microedition/m3g/Graphics3D", "ANTIALIAS", "I", Self::ANTIALIAS)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Graphics3D", "DITHER", "I", Self::DITHER)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Graphics3D", "TRUE_COLOR", "I", Self::TRUE_COLOR)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/Graphics3D", "OVERWRITE", "I", Self::OVERWRITE)
            .await?;
        let instance = jvm.new_class("javax/microedition/m3g/Graphics3D", "()V", ()).await?;
        jvm.put_static_field(
            "javax/microedition/m3g/Graphics3D",
            "instance",
            "Ljavax/microedition/m3g/Graphics3D;",
            instance,
        )
        .await
    }

    #[method(constructor, private)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "far", "F", 1.0f32).await?;
        let matrix = jvm.instantiate_array("F", 16).await?;
        jvm.store_array(&matrix, 0, Mat4::IDENTITY.to_cols_array()).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "cameraTransform", "[F", matrix)
            .await?;
        Self::store_lights(jvm, &this, &[]).await
    }

    #[method(public, static, final)]
    async fn get_instance(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Graphics3D>> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::getInstance()");

        jvm.get_static_field("javax/microedition/m3g/Graphics3D", "instance", "Ljavax/microedition/m3g/Graphics3D;")
            .await
    }

    #[method(public, static, final)]
    async fn get_properties(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<ClassInstanceRef<Hashtable>> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::getProperties()");

        let table = jvm.new_class("java/util/Hashtable", "()V", ()).await?;
        let yes = jvm.new_class("java/lang/Boolean", "(Z)V", (true,)).await?;
        let no = jvm.new_class("java/lang/Boolean", "(Z)V", (false,)).await?;
        let viewport = jvm.new_class("java/lang/Integer", "(I)V", (Self::MAX_VIEWPORT,)).await?;
        Self::property(jvm, &table, "supportAntialiasing", no.clone()).await?;
        Self::property(jvm, &table, "supportTrueColor", no.clone()).await?;
        Self::property(jvm, &table, "supportDithering", no.clone()).await?;
        Self::property(jvm, &table, "supportMipmapping", no).await?;
        Self::property(jvm, &table, "supportPerspectiveCorrection", yes.clone()).await?;
        Self::property(jvm, &table, "supportLocalCameraLighting", yes).await?;
        let lights = jvm.new_class("java/lang/Integer", "(I)V", (Self::MAX_LIGHTS as i32,)).await?;
        Self::property(jvm, &table, "maxLights", lights).await?;
        Self::property(jvm, &table, "maxViewportWidth", viewport.clone()).await?;
        Self::property(jvm, &table, "maxViewportHeight", viewport.clone()).await?;
        Self::property(jvm, &table, "maxViewportDimension", viewport).await?;
        let texture = jvm.new_class("java/lang/Integer", "(I)V", (Texture2D::MAX_DIMENSION,)).await?;
        Self::property(jvm, &table, "maxTextureDimension", texture).await?;
        let crop = jvm.new_class("java/lang/Integer", "(I)V", (Sprite3D::MAX_CROP,)).await?;
        Self::property(jvm, &table, "maxSpriteCropDimension", crop).await?;
        let transforms = jvm
            .new_class("java/lang/Integer", "(I)V", (Self::MAX_TRANSFORMS_PER_VERTEX as i32,))
            .await?;
        Self::property(jvm, &table, "maxTransformsPerVertex", transforms).await?;
        let units = jvm.new_class("java/lang/Integer", "(I)V", (TEXTURE_UNITS as i32,)).await?;
        Self::property(jvm, &table, "numTextureUnits", units).await?;
        Ok(table.into())
    }

    async fn property(jvm: &Jvm, table: &Arc<dyn ClassInstance>, name: &str, value: Arc<dyn ClassInstance>) -> JvmResult<()> {
        let key = JavaLangString::from_rust_string(jvm, name).await?;
        let _: ClassInstanceRef<Object> = jvm
            .invoke_virtual(
                table,
                "java/util/Hashtable",
                "put",
                "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                (key, value),
            )
            .await?;
        Ok(())
    }

    #[method(public, synchronized)]
    async fn set_viewport(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32, width: i32, height: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::setViewport({this:?}, {x}, {y}, {width}, {height})");

        if !(1..=Self::MAX_VIEWPORT).contains(&width) || !(1..=Self::MAX_VIEWPORT).contains(&height) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "viewport dimensions").await);
        }
        let origin_x: i32 = jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "originX", "I").await?;
        let origin_y: i32 = jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "originY", "I").await?;
        Self::store_viewport(
            jvm,
            &this,
            Clip {
                x: x.saturating_add(origin_x),
                y: y.saturating_add(origin_y),
                width: width as u32,
                height: height as u32,
            },
        )
        .await
    }

    async fn store_viewport(jvm: &Jvm, this: &ClassInstanceRef<Self>, viewport: Clip) -> JvmResult<()> {
        jvm.put_field(this, "javax/microedition/m3g/Graphics3D", "viewportX", "I", viewport.x)
            .await?;
        jvm.put_field(this, "javax/microedition/m3g/Graphics3D", "viewportY", "I", viewport.y)
            .await?;
        jvm.put_field(this, "javax/microedition/m3g/Graphics3D", "viewportWidth", "I", viewport.width as i32)
            .await?;
        jvm.put_field(this, "javax/microedition/m3g/Graphics3D", "viewportHeight", "I", viewport.height as i32)
            .await
    }

    #[method(public, synchronized)]
    async fn bind_target(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, target: ClassInstanceRef<Object>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::bindTarget({this:?}, {target:?})");

        jvm.invoke_virtual(
            &this,
            "javax/microedition/m3g/Graphics3D",
            "bindTarget",
            "(Ljava/lang/Object;ZI)V",
            (target, true, 0),
        )
        .await
    }

    #[method(public, synchronized, name = "bindTarget")]
    async fn bind_target_with_hints(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        target: ClassInstanceRef<Object>,
        depth_buffer: bool,
        hints: i32,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::bindTarget({this:?}, {target:?}, {depth_buffer}, {hints})");

        if hints & !(Self::ANTIALIAS | Self::DITHER | Self::TRUE_COLOR | Self::OVERWRITE) != 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "rendering hints").await);
        }
        if target.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "target").await);
        }
        let bound: ClassInstanceRef<Image> = jvm
            .get_field(&this, "javax/microedition/m3g/Graphics3D", "image", "Ljavax/microedition/lcdui/Image;")
            .await?;
        if !bound.is_null() {
            return Err(jvm.exception("java/lang/IllegalStateException", "target already bound").await);
        }
        let surface = if jvm.is_instance(&**target, "javax/microedition/lcdui/Graphics") {
            let mut graphics = ClassInstanceRef::<Graphics>::from(target.instance.clone());
            // LCDUI keeps its clip in absolute coordinates, including the translation at bind time.
            let clip = Graphics::clip(jvm, &graphics).await?;
            BoundSurface {
                image: Graphics::image(jvm, &mut graphics).await?,
                format: Image2D::RGB,
                lcdui_clip: Some(clip),
                origin_x: jvm.get_field(&graphics, "javax/microedition/lcdui/Graphics", "translateX", "I").await?,
                origin_y: jvm.get_field(&graphics, "javax/microedition/lcdui/Graphics", "translateY", "I").await?,
            }
        } else if jvm.is_instance(&**target, "javax/microedition/m3g/Image2D") {
            let image = ClassInstanceRef::<Image2D>::from(target.instance.clone());
            let (format, storage) = Image2D::storage(jvm, &image).await?;
            if !matches!(format, Image2D::RGB | Image2D::RGBA)
                || !jvm.get_field::<bool>(&image, "javax/microedition/m3g/Image2D", "mutable", "Z").await?
            {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "unsupported image target").await);
            }
            BoundSurface {
                image: storage,
                format,
                lcdui_clip: None,
                origin_x: 0,
                origin_y: 0,
            }
        } else {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "target type").await);
        };
        let pixels = Image::pixel_buffer(jvm, &surface.image).await?;
        if pixels.width > Self::MAX_VIEWPORT || pixels.height > Self::MAX_VIEWPORT {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "target dimensions").await);
        }
        let bounds = Clip {
            x: 0,
            y: 0,
            width: pixels.width as u32,
            height: pixels.height as u32,
        };
        let viewport = surface.lcdui_clip.unwrap_or(bounds);
        let clip = viewport.intersect(&bounds);
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "originX", "I", surface.origin_x)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "originY", "I", surface.origin_y)
            .await?;
        Self::store_viewport(jvm, &this, viewport).await?;
        if depth_buffer {
            let len = (clip.width * clip.height) as usize;
            let depth = jvm.instantiate_array("F", len).await?;
            // Initial depth is unspecified. Use the default clear value for immediate draws without a clear.
            jvm.store_array(&depth, 0, vec![1.0f32; len]).await?;
            jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "depth", "[F", depth).await?;
        }
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "clipX", "I", clip.x).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "clipY", "I", clip.y).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "clipWidth", "I", clip.width as i32)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "clipHeight", "I", clip.height as i32)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "target", "Ljava/lang/Object;", target)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "hints", "I", hints).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "format", "I", surface.format)
            .await?;
        jvm.put_field(
            &this,
            "javax/microedition/m3g/Graphics3D",
            "image",
            "Ljavax/microedition/lcdui/Image;",
            surface.image,
        )
        .await
    }

    #[method(public, synchronized)]
    async fn release_target(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::releaseTarget({this:?})");

        jvm.put_field(
            &this,
            "javax/microedition/m3g/Graphics3D",
            "target",
            "Ljava/lang/Object;",
            ClassInstanceRef::<Object>::new(None),
        )
        .await?;

        jvm.put_field(
            &this,
            "javax/microedition/m3g/Graphics3D",
            "image",
            "Ljavax/microedition/lcdui/Image;",
            ClassInstanceRef::<Image>::new(None),
        )
        .await?;
        jvm.put_field(
            &this,
            "javax/microedition/m3g/Graphics3D",
            "depth",
            "[F",
            ClassInstanceRef::<Array<f32>>::new(None),
        )
        .await
    }

    #[method(public, synchronized)]
    async fn set_depth_range(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, near: f32, far: f32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::setDepthRange({this:?}, {near}, {far})");

        if !(0.0..=1.0).contains(&near) || !(0.0..=1.0).contains(&far) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "depth range").await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "near", "F", near).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "far", "F", far).await
    }

    #[method(public, synchronized)]
    async fn set_camera(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        camera: ClassInstanceRef<Camera>,
        transform: ClassInstanceRef<Transform>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::setCamera({this:?}, {camera:?}, {transform:?})");

        Self::store_camera(jvm, &this, camera, Transform::value(jvm, &transform).await?).await
    }

    async fn store_camera(jvm: &Jvm, this: &ClassInstanceRef<Self>, camera: ClassInstanceRef<Camera>, pose: Mat4) -> JvmResult<()> {
        if pose.determinant() == 0.0 {
            return Err(jvm.exception("java/lang/ArithmeticException", "singular camera transform").await);
        }
        let matrix: ClassInstanceRef<Array<f32>> = jvm.get_field(this, "javax/microedition/m3g/Graphics3D", "cameraTransform", "[F").await?;
        jvm.store_array(&matrix, 0, pose.transpose().to_cols_array()).await?;
        jvm.put_field(
            this,
            "javax/microedition/m3g/Graphics3D",
            "camera",
            "Ljavax/microedition/m3g/Camera;",
            camera,
        )
        .await
    }

    #[method(public, synchronized)]
    async fn add_light(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        light: ClassInstanceRef<Light>,
        transform: ClassInstanceRef<Transform>,
    ) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::addLight({this:?}, {light:?}, {transform:?})");

        if light.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "light").await);
        }
        let mut lights = Self::lights(jvm, &this).await?;
        let index = lights.len();
        lights.push((light, Transform::value(jvm, &transform).await?));
        Self::store_lights(jvm, &this, &lights).await?;
        Ok(index as i32)
    }

    #[method(public, synchronized)]
    async fn set_light(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        index: i32,
        light: ClassInstanceRef<Light>,
        transform: ClassInstanceRef<Transform>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::setLight({this:?}, {index}, {light:?}, {transform:?})");

        let lights: ClassInstanceRef<Array<Light>> = jvm
            .get_field(&this, "javax/microedition/m3g/Graphics3D", "lights", "[Ljavax/microedition/m3g/Light;")
            .await?;
        if index as usize >= jvm.array_length(&lights).await? {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "light index").await);
        }
        let transforms: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "lightTransforms", "[F").await?;
        let pose = Transform::value(jvm, &transform).await?;
        jvm.store_array(&transforms, index as usize * 16, pose.transpose().to_cols_array())
            .await?;
        jvm.store_array(&lights, index as usize, [light]).await
    }

    #[method(public, synchronized)]
    async fn reset_lights(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::resetLights({this:?})");

        Self::store_lights(jvm, &this, &[]).await
    }

    async fn store_lights(jvm: &Jvm, this: &ClassInstanceRef<Self>, lights: &[(ClassInstanceRef<Light>, Mat4)]) -> JvmResult<()> {
        let nodes = jvm.instantiate_array("Ljavax/microedition/m3g/Light;", lights.len()).await?;
        let transforms = jvm.instantiate_array("F", 16 * lights.len()).await?;
        jvm.store_array(&nodes, 0, lights.iter().map(|(light, _)| light.clone())).await?;
        jvm.store_array(&transforms, 0, lights.iter().flat_map(|(_, pose)| pose.transpose().to_cols_array()))
            .await?;
        jvm.put_field(
            this,
            "javax/microedition/m3g/Graphics3D",
            "lights",
            "[Ljavax/microedition/m3g/Light;",
            nodes,
        )
        .await?;
        jvm.put_field(this, "javax/microedition/m3g/Graphics3D", "lightTransforms", "[F", transforms)
            .await
    }

    async fn lights(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Vec<(ClassInstanceRef<Light>, Mat4)>> {
        let nodes: ClassInstanceRef<Array<Light>> = jvm
            .get_field(this, "javax/microedition/m3g/Graphics3D", "lights", "[Ljavax/microedition/m3g/Light;")
            .await?;
        let transforms: ClassInstanceRef<Array<f32>> = jvm.get_field(this, "javax/microedition/m3g/Graphics3D", "lightTransforms", "[F").await?;
        let count = jvm.array_length(&nodes).await?;
        let lights = jvm.load_array(&nodes, 0, count).await?;
        let values: Vec<f32> = jvm.load_array(&transforms, 0, count * 16).await?;
        Ok(lights
            .into_iter()
            .zip(values.as_chunks::<16>().0.iter().map(|m| Mat4::from_cols_array(m).transpose()))
            .collect())
    }

    #[method(public, synchronized)]
    async fn clear(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, background: ClassInstanceRef<Background>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::clear({this:?}, {background:?})");

        let image = Self::target_image(jvm, &this).await?;
        Self::draw(jvm, &this, image, Some((background, "java/lang/IllegalArgumentException")), Vec::new()).await
    }

    async fn target_image(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Image>> {
        let image: ClassInstanceRef<Image> = jvm
            .get_field(this, "javax/microedition/m3g/Graphics3D", "image", "Ljavax/microedition/lcdui/Image;")
            .await?;
        if image.is_null() {
            return Err(jvm.exception("java/lang/IllegalStateException", "no target").await);
        }
        Ok(image)
    }

    #[method(public, synchronized)]
    async fn render(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, world: ClassInstanceRef<World>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::render({this:?}, {world:?})");

        if world.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "world").await);
        }
        let image = Self::target_image(jvm, &this).await?;
        let camera: ClassInstanceRef<Camera> = jvm
            .get_field(&world, "javax/microedition/m3g/World", "camera", "Ljavax/microedition/m3g/Camera;")
            .await?;
        if camera.is_null() {
            return Err(jvm.exception("java/lang/IllegalStateException", "no active camera").await);
        }
        let Some(pose) = Node::to_ancestor(jvm, ClassInstanceRef::from(camera.instance.clone()), world.identity()).await? else {
            return Err(jvm.exception("java/lang/IllegalStateException", "camera outside world").await);
        };
        Self::store_camera(jvm, &this, camera.clone(), pose).await?;
        let background = jvm
            .get_field(
                &world,
                "javax/microedition/m3g/World",
                "background",
                "Ljavax/microedition/m3g/Background;",
            )
            .await?;
        let mut lights = Vec::new();
        let visibles = Self::collect(
            jvm,
            ClassInstanceRef::from(world.instance),
            Mat4::IDENTITY,
            Traversal::Render,
            Some(&mut lights),
        )
        .await?;
        Self::store_lights(jvm, &this, &lights).await?;
        let draws = Self::prepare_draws(jvm, &this, camera, pose.inverse(), lights, visibles).await?;
        Self::draw(jvm, &this, image, Some((background, "java/lang/IllegalStateException")), draws).await
    }

    #[method(public, synchronized, name = "render")]
    async fn render_node(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        node: ClassInstanceRef<Node>,
        transform: ClassInstanceRef<Transform>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::render({this:?}, {node:?}, {transform:?})");

        if node.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "node").await);
        }
        if !jvm.is_instance(&**node, "javax/microedition/m3g/Group")
            && !jvm.is_instance(&**node, "javax/microedition/m3g/Mesh")
            && !jvm.is_instance(&**node, "javax/microedition/m3g/Sprite3D")
        {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "node type").await);
        }
        let visibles = Self::collect(jvm, node, Transform::value(jvm, &transform).await?, Traversal::Render, None).await?;
        Self::immediate(jvm, &this, visibles).await
    }

    #[method(public, synchronized, name = "render")]
    async fn render_submesh(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        vertices: ClassInstanceRef<VertexBuffer>,
        triangles: ClassInstanceRef<IndexBuffer>,
        appearance: ClassInstanceRef<Appearance>,
        transform: ClassInstanceRef<Transform>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::render({this:?}, {vertices:?}, {triangles:?}, {appearance:?}, {transform:?})");

        jvm.invoke_virtual(
            &this,
            "javax/microedition/m3g/Graphics3D",
            "render",
            "(Ljavax/microedition/m3g/VertexBuffer;Ljavax/microedition/m3g/IndexBuffer;Ljavax/microedition/m3g/Appearance;Ljavax/microedition/m3g/Transform;I)V",
            (vertices, triangles, appearance, transform, -1),
        ).await
    }

    #[allow(clippy::too_many_arguments)]
    #[method(public, synchronized, name = "render")]
    async fn render_scoped(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        vertices: ClassInstanceRef<VertexBuffer>,
        triangles: ClassInstanceRef<IndexBuffer>,
        appearance: ClassInstanceRef<Appearance>,
        transform: ClassInstanceRef<Transform>,
        scope: i32,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::render({this:?}, {vertices:?}, {triangles:?}, {appearance:?}, {transform:?}, {scope})");

        if vertices.is_null() || triangles.is_null() || appearance.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "submesh").await);
        }
        let visible = Visible {
            geometry: Geometry::Submesh(Submesh {
                mesh: None,
                index: 0,
                buffer: vertices,
                indices: triangles,
            }),
            appearance,
            model: Transform::value(jvm, &transform).await?,
            scope,
            alpha: 1.0,
        };
        Self::immediate(jvm, &this, vec![visible]).await
    }

    async fn immediate(jvm: &Jvm, this: &ClassInstanceRef<Self>, visibles: Vec<Visible>) -> JvmResult<()> {
        let image = Self::target_image(jvm, this).await?;
        let camera: ClassInstanceRef<Camera> = jvm
            .get_field(this, "javax/microedition/m3g/Graphics3D", "camera", "Ljavax/microedition/m3g/Camera;")
            .await?;
        if camera.is_null() {
            return Err(jvm.exception("java/lang/IllegalStateException", "no current camera").await);
        }
        let matrix: ClassInstanceRef<Array<f32>> = jvm.get_field(this, "javax/microedition/m3g/Graphics3D", "cameraTransform", "[F").await?;
        let view = Transform::matrix(jvm, &matrix).await?.inverse();
        let draws = Self::prepare_draws(jvm, this, camera, view, Self::lights(jvm, this).await?, visibles).await?;
        Self::draw(jvm, this, image, None, draws).await
    }

    /// `background` carries the exception class for a background image whose format differs
    /// from the target, which clear() and render(World) report differently.
    async fn draw(
        jvm: &Jvm,
        this: &ClassInstanceRef<Self>,
        image: ClassInstanceRef<Image>,
        background: Option<(ClassInstanceRef<Background>, &str)>,
        mut draws: Vec<Draw>,
    ) -> JvmResult<()> {
        // Within a layer, opaque draws come first, then blended draws back to front.
        draws.sort_by(|a, b| {
            a.layer.cmp(&b.layer).then_with(|| match (a.distance, b.distance) {
                (Some(a), Some(b)) => b.total_cmp(&a),
                _ => a.distance.is_some().cmp(&b.distance.is_some()),
            })
        });
        let clip = Clip {
            x: jvm.get_field(this, "javax/microedition/m3g/Graphics3D", "clipX", "I").await?,
            y: jvm.get_field(this, "javax/microedition/m3g/Graphics3D", "clipY", "I").await?,
            width: jvm.get_field::<i32>(this, "javax/microedition/m3g/Graphics3D", "clipWidth", "I").await? as u32,
            height: jvm.get_field::<i32>(this, "javax/microedition/m3g/Graphics3D", "clipHeight", "I").await? as u32,
        };
        let viewport = Clip {
            x: jvm.get_field(this, "javax/microedition/m3g/Graphics3D", "viewportX", "I").await?,
            y: jvm.get_field(this, "javax/microedition/m3g/Graphics3D", "viewportY", "I").await?,
            width: jvm
                .get_field::<i32>(this, "javax/microedition/m3g/Graphics3D", "viewportWidth", "I")
                .await? as u32,
            height: jvm
                .get_field::<i32>(this, "javax/microedition/m3g/Graphics3D", "viewportHeight", "I")
                .await? as u32,
        };
        let format: i32 = jvm.get_field(this, "javax/microedition/m3g/Graphics3D", "format", "I").await?;
        let mut canvas = Image::canvas(jvm, &image).await?;
        let array: ClassInstanceRef<Array<f32>> = jvm.get_field(this, "javax/microedition/m3g/Graphics3D", "depth", "[F").await?;
        let mut depth: Option<Vec<f32>> = if array.is_null() {
            None
        } else {
            Some(jvm.load_array(&array, 0, jvm.array_length(&array).await?).await?)
        };
        let mut target = Target::new(&mut *canvas, depth.as_deref_mut(), format == Image2D::RGBA, viewport, clip);
        target.depth_range = (
            jvm.get_field(this, "javax/microedition/m3g/Graphics3D", "near", "F").await?,
            jvm.get_field(this, "javax/microedition/m3g/Graphics3D", "far", "F").await?,
        );
        if let Some((background, format_error)) = background {
            Background::clear(jvm, &background, &mut target, viewport, format, format_error).await?;
        }
        for draw in draws {
            vertex::draw(&mut target, &draw.vertices, &draw.triangles, &draw.vertex_state, &draw.fragment_state);
        }
        if let Some(depth) = depth {
            jvm.store_array(&array, 0, depth).await?;
        }
        Ok(())
    }

    async fn collect(
        jvm: &Jvm,
        root: ClassInstanceRef<Node>,
        model: Mat4,
        traversal: Traversal,
        mut lights: Option<&mut Vec<(ClassInstanceRef<Light>, Mat4)>>,
    ) -> JvmResult<Vec<Visible>> {
        let root_id = root.identity();
        let flag = match traversal {
            Traversal::Render => "rendering",
            Traversal::Pick => "picking",
        };
        let mut stack = vec![(root, model, 1.0f32)];
        let mut visibles = Vec::new();
        while let Some((node, parent, alpha)) = stack.pop() {
            if !jvm.get_field::<bool>(&node, "javax/microedition/m3g/Node", flag, "Z").await? {
                continue;
            }
            let alpha = match traversal {
                Traversal::Render => alpha * jvm.get_field::<f32>(&node, "javax/microedition/m3g/Node", "alpha", "F").await?,
                Traversal::Pick => 1.0,
            };
            let model = if node.identity() == root_id {
                parent
            } else {
                parent * Transformable::composite(jvm, &node).await?
            };
            if jvm.is_instance(&**node, "javax/microedition/m3g/Group") {
                let group = ClassInstanceRef::<Group>::from(node.instance);
                for child in Group::children(jvm, &group).await?.into_iter().rev() {
                    stack.push((child, model, alpha));
                }
                continue;
            }
            if jvm.is_instance(&**node, "javax/microedition/m3g/SkinnedMesh") {
                let skeleton = jvm
                    .get_field(&node, "javax/microedition/m3g/SkinnedMesh", "skeleton", "Ljavax/microedition/m3g/Group;")
                    .await?;
                stack.push((skeleton, model, alpha));
            }
            if jvm.is_instance(&**node, "javax/microedition/m3g/Light") {
                if let Some(lights) = &mut lights {
                    lights.push((ClassInstanceRef::from(node.instance), model));
                }
                continue;
            }
            let scope = jvm.get_field(&node, "javax/microedition/m3g/Node", "scope", "I").await?;
            if jvm.is_instance(&**node, "javax/microedition/m3g/Sprite3D") {
                let appearance: ClassInstanceRef<Appearance> = jvm
                    .get_field(
                        &node,
                        "javax/microedition/m3g/Sprite3D",
                        "appearance",
                        "Ljavax/microedition/m3g/Appearance;",
                    )
                    .await?;
                if !appearance.is_null() {
                    visibles.push(Visible {
                        geometry: Geometry::Sprite(ClassInstanceRef::from(node.instance)),
                        appearance,
                        model,
                        scope,
                        alpha,
                    });
                }
                continue;
            }
            if !jvm.is_instance(&**node, "javax/microedition/m3g/Mesh") {
                continue;
            }
            let mesh = ClassInstanceRef::<Mesh>::from(node.instance);
            let buffer: ClassInstanceRef<VertexBuffer> = jvm
                .get_field(&mesh, "javax/microedition/m3g/Mesh", "vertices", "Ljavax/microedition/m3g/VertexBuffer;")
                .await?;
            let appearances: ClassInstanceRef<Array<Appearance>> = jvm
                .get_field(
                    &mesh,
                    "javax/microedition/m3g/Mesh",
                    "appearances",
                    "[Ljavax/microedition/m3g/Appearance;",
                )
                .await?;
            let indices: ClassInstanceRef<Array<IndexBuffer>> = jvm
                .get_field(&mesh, "javax/microedition/m3g/Mesh", "indices", "[Ljavax/microedition/m3g/IndexBuffer;")
                .await?;
            let count = jvm.array_length(&indices).await?;
            let appearances: Vec<ClassInstanceRef<Appearance>> = jvm.load_array(&appearances, 0, count).await?;
            let indices: Vec<ClassInstanceRef<IndexBuffer>> = jvm.load_array(&indices, 0, count).await?;
            for (index, (appearance, indices)) in appearances.into_iter().zip(indices).enumerate() {
                if !appearance.is_null() {
                    visibles.push(Visible {
                        geometry: Geometry::Submesh(Submesh {
                            mesh: Some(mesh.clone()),
                            index,
                            buffer: buffer.clone(),
                            indices,
                        }),
                        appearance,
                        model,
                        scope,
                        alpha,
                    });
                }
            }
        }
        Ok(visibles)
    }

    async fn prepare_draws(
        jvm: &Jvm,
        this: &ClassInstanceRef<Self>,
        camera: ClassInstanceRef<Camera>,
        view: Mat4,
        lights: Vec<(ClassInstanceRef<Light>, Mat4)>,
        visibles: Vec<Visible>,
    ) -> JvmResult<Vec<Draw>> {
        let Some(projection) = Camera::projection(jvm, &camera).await? else {
            return Ok(Vec::new());
        };
        let scope: i32 = jvm.get_field(&camera, "javax/microedition/m3g/Node", "scope", "I").await?;
        let mut context = DrawContext {
            view,
            projection,
            viewport: Vec2::new(
                jvm.get_field::<i32>(this, "javax/microedition/m3g/Graphics3D", "viewportWidth", "I")
                    .await? as f32,
                jvm.get_field::<i32>(this, "javax/microedition/m3g/Graphics3D", "viewportHeight", "I")
                    .await? as f32,
            ),
            lights: Vec::new(),
            images: BTreeMap::new(),
        };
        for (light, pose) in lights {
            if light.is_null() || !jvm.get_field::<bool>(&light, "javax/microedition/m3g/Node", "rendering", "Z").await? {
                continue;
            }
            let mask = jvm.get_field(&light, "javax/microedition/m3g/Node", "scope", "I").await?;
            context.lights.push((mask, Light::light(jvm, &light, view * pose).await?));
        }
        let mut draws = Vec::new();
        for visible in visibles {
            if visible.scope & scope == 0 {
                continue;
            }
            if let Some(draw) = Self::prepare(jvm, &visible, &mut context).await? {
                draws.push(draw);
            }
        }
        Ok(draws)
    }

    async fn compositing(jvm: &Jvm, appearance: &ClassInstanceRef<Appearance>) -> JvmResult<FragmentState> {
        let mode: ClassInstanceRef<CompositingMode> = jvm
            .get_field(
                appearance,
                "javax/microedition/m3g/Appearance",
                "mode",
                "Ljavax/microedition/m3g/CompositingMode;",
            )
            .await?;
        CompositingMode::state(jvm, &mode).await
    }

    async fn prepare(jvm: &Jvm, visible: &Visible, context: &mut DrawContext) -> JvmResult<Option<Draw>> {
        let appearance = &visible.appearance;
        let mut fragment_state = Self::compositing(jvm, appearance).await?;
        let layer = jvm.get_field(appearance, "javax/microedition/m3g/Appearance", "layer", "I").await?;
        let model_view = context.view * visible.model;
        let mut vertex_state = VertexState {
            model_view,
            projection: context.projection,
            ..Default::default()
        };
        let fog: ClassInstanceRef<Fog> = jvm
            .get_field(appearance, "javax/microedition/m3g/Appearance", "fog", "Ljavax/microedition/m3g/Fog;")
            .await?;
        if !fog.is_null() {
            fragment_state.fog = Some(Fog::fog(jvm, &fog).await?);
        }
        let blended = fragment_state.blend != (BlendFactor::One, BlendFactor::Zero);
        match &visible.geometry {
            Geometry::Sprite(sprite) => {
                let Some((quad, texture)) =
                    Self::sprite(jvm, sprite, model_view, context.projection, Some(context.viewport), &mut context.images).await?
                else {
                    return Ok(None);
                };
                fragment_state.textures[0] = Some(texture);
                let vertices = quad.vertices(visible.alpha);
                // XY is already projected. Keep eye Z for fog and use the origin's constant depth for clipping and testing.
                vertex_state.model_view = Mat4::IDENTITY;
                vertex_state.projection = Mat4::from_cols(Vec4::X, Vec4::Y, Vec4::ZERO, Vec4::new(0.0, 0.0, quad.depth, 1.0));
                Ok(Some(Draw {
                    layer,
                    distance: blended.then_some(-quad.eye_z),
                    vertex_state,
                    vertices,
                    triangles: vec![[0, 1, 2], [2, 1, 3]],
                    fragment_state,
                }))
            }
            Geometry::Submesh(part) => {
                let material: ClassInstanceRef<Material> = jvm
                    .get_field(
                        appearance,
                        "javax/microedition/m3g/Appearance",
                        "material",
                        "Ljavax/microedition/m3g/Material;",
                    )
                    .await?;
                if !material.is_null() {
                    let mut material = Material::material(jvm, &material).await?;
                    material.diffuse.w *= visible.alpha;
                    vertex_state.material = Some(material);
                    vertex_state.lights = context
                        .lights
                        .iter()
                        .filter(|(mask, _)| mask & visible.scope != 0)
                        .take(Self::MAX_LIGHTS)
                        .map(|(_, light)| *light)
                        .collect();
                }
                let (vertices, triangles) =
                    Self::vertices(jvm, visible, part, &mut vertex_state, &mut fragment_state, Some(&mut context.images)).await?;
                let distance = blended.then(|| {
                    let center = vertices.iter().map(|v| v.position).sum::<Vec4>() / vertices.len() as f32;
                    -(model_view * center).z
                });
                Ok(Some(Draw {
                    layer,
                    distance,
                    vertex_state,
                    vertices,
                    triangles,
                    fragment_state,
                }))
            }
        }
    }

    /// `images` is None when picking: a hit needs positions, normals, culling and texture
    /// coordinates, but no colours or texture images.
    async fn vertices(
        jvm: &Jvm,
        visible: &Visible,
        part: &Submesh,
        vertex_state: &mut VertexState,
        fragment_state: &mut FragmentState,
        mut images: Option<&mut BTreeMap<usize, Arc<[Color]>>>,
    ) -> JvmResult<(Vec<Vertex>, Vec<[usize; 3]>)> {
        let buffer = &part.buffer;
        let appearance = &visible.appearance;
        let rendering = images.is_some();
        let targets = if let Some(mesh) = &part.mesh
            && jvm.is_instance(&***mesh, "javax/microedition/m3g/MorphingMesh")
        {
            MorphingMesh::targets(jvm, mesh, buffer).await?
        } else {
            Vec::new()
        };
        let Some(positions) = VertexBuffer::attribute(jvm, buffer, VertexBuffer::POSITION, &targets).await? else {
            return Err(jvm.exception("java/lang/IllegalStateException", "missing positions").await);
        };
        let triangles = TriangleStripArray::triangles(jvm, &part.indices, Some(positions.len())).await?;
        let polygon: ClassInstanceRef<PolygonMode> = jvm
            .get_field(
                appearance,
                "javax/microedition/m3g/Appearance",
                "polygonMode",
                "Ljavax/microedition/m3g/PolygonMode;",
            )
            .await?;
        if !polygon.is_null() {
            PolygonMode::apply(jvm, &polygon, vertex_state, fragment_state).await?;
        }
        let (default_color, colors) = if rendering {
            let argb: i32 = jvm.get_field(buffer, "javax/microedition/m3g/VertexBuffer", "defaultColor", "I").await?;
            let color = Vec4::from(ArgbPixel::to_color(argb as u32));
            let morphed = targets.iter().fold(color, |value, target| value + target.weight * (target.color - color));
            (morphed, VertexBuffer::colors(jvm, buffer, &targets).await?)
        } else {
            (Vec4::ONE, None)
        };
        let normals = if !rendering || vertex_state.material.is_some() {
            VertexBuffer::attribute(jvm, buffer, VertexBuffer::NORMAL, &targets).await?
        } else {
            None
        };
        let mut vertices: Vec<_> = positions
            .into_iter()
            .enumerate()
            .map(|(i, position)| {
                let mut color = colors.as_ref().map_or(default_color, |v| v[i]);
                color.w *= visible.alpha;
                Vertex {
                    position: position.extend(1.0),
                    color,
                    normal: normals.as_ref().map_or(Vec3::Z, |v| v[i]),
                    tex_coords: [Vec3::Z; TEXTURE_UNITS],
                }
            })
            .collect();
        if let Some(mesh) = &part.mesh
            && jvm.is_instance(&***mesh, "javax/microedition/m3g/SkinnedMesh")
        {
            SkinnedMesh::skin(jvm, mesh, &mut vertices).await?;
        }
        let textures: ClassInstanceRef<Array<Texture2D>> = jvm
            .get_field(
                appearance,
                "javax/microedition/m3g/Appearance",
                "textures",
                "[Ljavax/microedition/m3g/Texture2D;",
            )
            .await?;
        let units: Vec<ClassInstanceRef<Texture2D>> = jvm.load_array(&textures, 0, TEXTURE_UNITS).await?;
        for (unit, texture) in units.iter().enumerate() {
            if texture.is_null() {
                continue;
            }
            if let Some(images) = &mut images {
                fragment_state.textures[unit] = Some(Texture2D::texture(jvm, texture, images).await?);
            }
            // VertexBuffer leaves missing coordinates undefined. Sample the origin on that unit.
            let Some(coords) = VertexBuffer::attribute(jvm, buffer, unit, &targets).await? else {
                continue;
            };
            let transform = Transformable::composite(jvm, texture).await?;
            for (vertex, coord) in vertices.iter_mut().zip(coords) {
                let uv = transform * coord.extend(1.0);
                vertex.tex_coords[unit] = Vec3::new(uv.x, uv.y, uv.w);
            }
        }
        Ok((vertices, triangles))
    }

    async fn sprite(
        jvm: &Jvm,
        sprite: &ClassInstanceRef<Sprite3D>,
        model_view: Mat4,
        projection: Mat4,
        viewport: Option<Vec2>,
        images: &mut BTreeMap<usize, Arc<[Color]>>,
    ) -> JvmResult<Option<(SpriteQuad, Texture)>> {
        let viewport = if jvm.get_field::<bool>(sprite, "javax/microedition/m3g/Sprite3D", "scaled", "Z").await? {
            None
        } else if viewport.is_some() {
            viewport
        } else {
            return Ok(None);
        };
        let x: i32 = jvm.get_field(sprite, "javax/microedition/m3g/Sprite3D", "cropX", "I").await?;
        let y: i32 = jvm.get_field(sprite, "javax/microedition/m3g/Sprite3D", "cropY", "I").await?;
        let width: i32 = jvm.get_field(sprite, "javax/microedition/m3g/Sprite3D", "cropWidth", "I").await?;
        let height: i32 = jvm.get_field(sprite, "javax/microedition/m3g/Sprite3D", "cropHeight", "I").await?;
        let image = jvm
            .get_field(sprite, "javax/microedition/m3g/Sprite3D", "image", "Ljavax/microedition/m3g/Image2D;")
            .await?;
        let texture = Image2D::texture(jvm, &image, images).await?;
        let size = Vec2::new(texture.width as f32, texture.height as f32);
        let quad = SpriteQuad::project(
            model_view,
            projection,
            viewport,
            Vec2::new(x as f32, y as f32),
            Vec2::new(width as f32, height as f32),
            size,
        );
        Ok(quad.map(|quad| (quad, texture)))
    }

    pub async fn pick(
        jvm: &Jvm,
        root: ClassInstanceRef<Node>,
        scope: i32,
        ray: Ray,
        view: Option<ViewPick>,
        ri: ClassInstanceRef<RayIntersection>,
    ) -> JvmResult<bool> {
        let mut limit = f32::INFINITY;
        let mut closest = None;
        let mut images = BTreeMap::new();
        for visible in Self::collect(jvm, root, Mat4::IDENTITY, Traversal::Pick, None).await? {
            if visible.scope & scope == 0 {
                continue;
            }
            let (node, hit) = match &visible.geometry {
                Geometry::Submesh(part) => {
                    let Some(mesh) = &part.mesh else { continue };
                    let mut fragment_state = FragmentState::default();
                    let (vertices, triangles) = Self::vertices(jvm, &visible, part, &mut VertexState::default(), &mut fragment_state, None).await?;
                    let Some(hit) = ray.intersect(visible.model, &vertices, &triangles, &fragment_state, part.index, limit) else {
                        continue;
                    };
                    (mesh.instance.clone(), hit)
                }
                Geometry::Sprite(sprite) => {
                    let Some(view) = &view else { continue };
                    let Some((quad, texture)) = Self::sprite(jvm, sprite, view.view * visible.model, view.projection, None, &mut images).await?
                    else {
                        continue;
                    };
                    let mode = Self::compositing(jvm, &visible.appearance).await?;
                    let Some(hit) = quad.pick(&ray, view, &texture, mode.alpha_threshold) else {
                        continue;
                    };
                    if !(0.0..limit).contains(&hit.distance) {
                        continue;
                    }
                    (sprite.instance.clone(), hit)
                }
            };
            limit = hit.distance;
            closest = Some((ClassInstanceRef::from(node), hit));
        }
        let Some((node, hit)) = closest else { return Ok(false) };
        if !ri.is_null() {
            RayIntersection::store(jvm, &ri, node, &ray, hit).await?;
        }
        Ok(true)
    }

    #[method(public, synchronized)]
    async fn get_target(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Object>> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::getTarget({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "target", "Ljava/lang/Object;")
            .await
    }

    #[method(public, synchronized)]
    async fn get_hints(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::getHints({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "hints", "I").await
    }

    #[method(public, synchronized)]
    async fn is_depth_buffer_enabled(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::isDepthBufferEnabled({this:?})");

        let depth: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "depth", "[F").await?;
        Ok(!depth.is_null())
    }

    #[method(public, synchronized)]
    async fn get_viewport_x(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::getViewportX({this:?})");

        let x: i32 = jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "viewportX", "I").await?;
        let origin: i32 = jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "originX", "I").await?;
        Ok(x.saturating_sub(origin))
    }

    #[method(public, synchronized)]
    async fn get_viewport_y(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::getViewportY({this:?})");

        let y: i32 = jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "viewportY", "I").await?;
        let origin: i32 = jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "originY", "I").await?;
        Ok(y.saturating_sub(origin))
    }

    #[method(public, synchronized)]
    async fn get_viewport_width(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::getViewportWidth({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "viewportWidth", "I").await
    }

    #[method(public, synchronized)]
    async fn get_viewport_height(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::getViewportHeight({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "viewportHeight", "I").await
    }

    #[method(public, synchronized)]
    async fn get_depth_range_near(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::getDepthRangeNear({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "near", "F").await
    }

    #[method(public, synchronized)]
    async fn get_depth_range_far(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<f32> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::getDepthRangeFar({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "far", "F").await
    }

    #[method(public, synchronized)]
    async fn get_camera(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        transform: ClassInstanceRef<Transform>,
    ) -> JvmResult<ClassInstanceRef<Camera>> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::getCamera({this:?}, {transform:?})");

        if !transform.is_null() {
            let matrix: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "cameraTransform", "[F").await?;
            let _: () = jvm
                .invoke_virtual(&transform, "javax/microedition/m3g/Transform", "set", "([F)V", (matrix,))
                .await?;
        }
        jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "camera", "Ljavax/microedition/m3g/Camera;")
            .await
    }

    #[method(public, synchronized)]
    async fn get_light_count(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::getLightCount({this:?})");

        let lights: ClassInstanceRef<Array<Light>> = jvm
            .get_field(&this, "javax/microedition/m3g/Graphics3D", "lights", "[Ljavax/microedition/m3g/Light;")
            .await?;
        Ok(jvm.array_length(&lights).await? as i32)
    }

    #[method(public, synchronized)]
    async fn get_light(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        index: i32,
        transform: ClassInstanceRef<Transform>,
    ) -> JvmResult<ClassInstanceRef<Light>> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::getLight({this:?}, {index}, {transform:?})");

        let lights: ClassInstanceRef<Array<Light>> = jvm
            .get_field(&this, "javax/microedition/m3g/Graphics3D", "lights", "[Ljavax/microedition/m3g/Light;")
            .await?;
        if index as usize >= jvm.array_length(&lights).await? {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "light index").await);
        }
        if !transform.is_null() {
            let transforms: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "lightTransforms", "[F").await?;
            let matrix: Vec<f32> = jvm.load_array(&transforms, index as usize * 16, 16).await?;
            let output: ClassInstanceRef<Array<f32>> = jvm.get_field(&transform, "javax/microedition/m3g/Transform", "matrix", "[F").await?;
            jvm.store_array(&output, 0, matrix).await?;
        }
        Ok(jvm.load_array(&lights, index as usize, 1).await?.remove(0))
    }
}
