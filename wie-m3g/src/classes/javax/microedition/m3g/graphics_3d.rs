use alloc::{collections::BTreeMap, sync::Arc, vec, vec::Vec};

use glam::{Mat4, Vec3, Vec4};
use jvm::{Array, ClassInstance, ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaLangString};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::{lang::Object, util::Hashtable};

use wie_backend::{
    canvas::{ArgbPixel, Clip, Color, PixelType},
    render::{
        fragment::{BlendFactor, FragmentState},
        lighting::Light as RenderLight,
        target::Target,
        texture::TEXTURE_UNITS,
        vertex::{self, Vertex, VertexState},
    },
};
use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::{Graphics, Image};

use crate::classes::javax::microedition::m3g::{
    Appearance, Background, Camera, CompositingMode, Fog, Group, Image2D, IndexBuffer, Light, Material, Mesh, Node, PolygonMode, SkinnedMesh,
    Texture2D, Transformable, TriangleStripArray, VertexBuffer, World,
};

struct VisibleMesh {
    mesh: ClassInstanceRef<Mesh>,
    model_view: Mat4,
    scope: i32,
    alpha: f32,
}

struct DrawContext {
    projection: Mat4,
    lights: Vec<(i32, RenderLight)>,
    images: BTreeMap<usize, Arc<[Color]>>,
}

struct Draw {
    layer: i32,
    distance: Option<f32>,
    vertex: VertexState,
    vertices: Vec<Vertex>,
    triangles: Vec<[usize; 3]>,
    state: FragmentState,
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
    image: ClassInstanceRef<Image>,
    #[field(private)]
    format: i32,
    #[field(private)]
    depth: ClassInstanceRef<Array<f32>>,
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
    const MAX_VIEWPORT: i32 = 4096;
    const MAX_LIGHTS: usize = 8;
    pub const MAX_TRANSFORMS_PER_VERTEX: usize = 4;

    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::<clinit>()");

        jvm.put_static_field("javax/microedition/m3g/Graphics3D", "ANTIALIAS", "I", 2).await?;
        jvm.put_static_field("javax/microedition/m3g/Graphics3D", "DITHER", "I", 4).await?;
        jvm.put_static_field("javax/microedition/m3g/Graphics3D", "TRUE_COLOR", "I", 8).await?;
        jvm.put_static_field("javax/microedition/m3g/Graphics3D", "OVERWRITE", "I", 16).await?;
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

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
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
        Self::property(
            jvm,
            &table,
            "maxLights",
            jvm.new_class("java/lang/Integer", "(I)V", (Self::MAX_LIGHTS as i32,)).await?,
        )
        .await?;
        Self::property(jvm, &table, "maxViewportWidth", viewport.clone()).await?;
        Self::property(jvm, &table, "maxViewportHeight", viewport.clone()).await?;
        Self::property(jvm, &table, "maxViewportDimension", viewport).await?;
        Self::property(
            jvm,
            &table,
            "maxTextureDimension",
            jvm.new_class("java/lang/Integer", "(I)V", (Texture2D::MAX_DIMENSION,)).await?,
        )
        .await?;
        Self::property(
            jvm,
            &table,
            "maxSpriteCropDimension",
            jvm.new_class("java/lang/Integer", "(I)V", (256,)).await?,
        )
        .await?;
        Self::property(
            jvm,
            &table,
            "maxTransformsPerVertex",
            jvm.new_class("java/lang/Integer", "(I)V", (Self::MAX_TRANSFORMS_PER_VERTEX as i32,))
                .await?,
        )
        .await?;
        Self::property(
            jvm,
            &table,
            "numTextureUnits",
            jvm.new_class("java/lang/Integer", "(I)V", (TEXTURE_UNITS as i32,)).await?,
        )
        .await?;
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

        if target.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "target").await);
        }
        let bound: ClassInstanceRef<Image> = jvm
            .get_field(&this, "javax/microedition/m3g/Graphics3D", "image", "Ljavax/microedition/lcdui/Image;")
            .await?;
        if !bound.is_null() {
            return Err(jvm.exception("java/lang/IllegalStateException", "target already bound").await);
        }
        let (image, format, clip, origin_x, origin_y) = if jvm.is_instance(&**target, "javax/microedition/lcdui/Graphics") {
            let mut graphics = ClassInstanceRef::<Graphics>::from(target.instance);
            // LCDUI keeps its clip in absolute coordinates, including the translation at bind time.
            let clip = Graphics::clip(jvm, &graphics).await?;
            (
                Graphics::image(jvm, &mut graphics).await?,
                Image2D::RGB,
                Some(clip),
                jvm.get_field::<i32>(&graphics, "javax/microedition/lcdui/Graphics", "translateX", "I")
                    .await?,
                jvm.get_field::<i32>(&graphics, "javax/microedition/lcdui/Graphics", "translateY", "I")
                    .await?,
            )
        } else if jvm.is_instance(&**target, "javax/microedition/m3g/Image2D") {
            let image = ClassInstanceRef::<Image2D>::from(target.instance);
            let (format, storage) = Image2D::storage(jvm, &image).await?;
            if !matches!(format, Image2D::RGB | Image2D::RGBA)
                || !jvm.get_field::<bool>(&image, "javax/microedition/m3g/Image2D", "mutable", "Z").await?
            {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "unsupported image target").await);
            }
            (storage, format, None, 0, 0)
        } else {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "target type").await);
        };
        let pixels = Image::pixel_buffer(jvm, &image).await?;
        if pixels.width > Self::MAX_VIEWPORT || pixels.height > Self::MAX_VIEWPORT {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "target dimensions").await);
        }
        let clip = clip.unwrap_or(Clip {
            x: 0,
            y: 0,
            width: pixels.width as u32,
            height: pixels.height as u32,
        });
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "originX", "I", origin_x)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "originY", "I", origin_y)
            .await?;
        Self::store_viewport(jvm, &this, clip).await?;
        let depth = jvm.instantiate_array("F", (pixels.width * pixels.height) as usize).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "depth", "[F", depth).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "clipX", "I", clip.x).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "clipY", "I", clip.y).await?;
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "clipWidth", "I", clip.width as i32)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "clipHeight", "I", clip.height as i32)
            .await?;
        jvm.put_field(&this, "javax/microedition/m3g/Graphics3D", "format", "I", format).await?;
        jvm.put_field(
            &this,
            "javax/microedition/m3g/Graphics3D",
            "image",
            "Ljavax/microedition/lcdui/Image;",
            image,
        )
        .await
    }

    #[method(public, synchronized)]
    async fn release_target(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::releaseTarget({this:?})");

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
    async fn render(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, world: ClassInstanceRef<World>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Graphics3D::render({this:?}, {world:?})");

        if world.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "world").await);
        }
        let image: ClassInstanceRef<Image> = jvm
            .get_field(&this, "javax/microedition/m3g/Graphics3D", "image", "Ljavax/microedition/lcdui/Image;")
            .await?;
        if image.is_null() {
            return Err(jvm.exception("java/lang/IllegalStateException", "no target").await);
        }
        let camera: ClassInstanceRef<Camera> = jvm
            .get_field(&world, "javax/microedition/m3g/World", "camera", "Ljavax/microedition/m3g/Camera;")
            .await?;
        if camera.is_null() {
            return Err(jvm.exception("java/lang/IllegalStateException", "no active camera").await);
        }
        let pose = Self::camera_pose(jvm, &camera, &world).await?;
        let background: ClassInstanceRef<Background> = jvm
            .get_field(
                &world,
                "javax/microedition/m3g/World",
                "background",
                "Ljavax/microedition/m3g/Background;",
            )
            .await?;
        let projection = Camera::projection(jvm, &camera).await?;
        let mut draws = if let Some(projection) = projection {
            let scope: i32 = jvm.get_field(&camera, "javax/microedition/m3g/Node", "scope", "I").await?;
            Self::collect(jvm, world, pose.inverse(), projection, scope).await?
        } else {
            Vec::new()
        };
        draws.sort_by(|a, b| {
            a.layer.cmp(&b.layer).then_with(|| match (a.distance, b.distance) {
                (Some(a), Some(b)) => b.total_cmp(&a),
                _ => a.distance.is_some().cmp(&b.distance.is_some()),
            })
        });
        let clip = Clip {
            x: jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "clipX", "I").await?,
            y: jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "clipY", "I").await?,
            width: jvm.get_field::<i32>(&this, "javax/microedition/m3g/Graphics3D", "clipWidth", "I").await? as u32,
            height: jvm
                .get_field::<i32>(&this, "javax/microedition/m3g/Graphics3D", "clipHeight", "I")
                .await? as u32,
        };
        let viewport = Clip {
            x: jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "viewportX", "I").await?,
            y: jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "viewportY", "I").await?,
            width: jvm
                .get_field::<i32>(&this, "javax/microedition/m3g/Graphics3D", "viewportWidth", "I")
                .await? as u32,
            height: jvm
                .get_field::<i32>(&this, "javax/microedition/m3g/Graphics3D", "viewportHeight", "I")
                .await? as u32,
        };
        let format: i32 = jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "format", "I").await?;
        let mut canvas = Image::canvas(jvm, &image).await?;
        let array: ClassInstanceRef<Array<f32>> = jvm.get_field(&this, "javax/microedition/m3g/Graphics3D", "depth", "[F").await?;
        let mut depth: Vec<f32> = jvm.load_array(&array, 0, jvm.array_length(&array).await?).await?;
        let mut target = Target::new(&mut *canvas, &mut depth, format == Image2D::RGBA, viewport, clip);
        Background::clear(jvm, &background, &mut target, viewport, format).await?;
        for draw in draws {
            vertex::draw(&mut target, &draw.vertices, &draw.triangles, &draw.vertex, &draw.state);
        }
        jvm.store_array(&array, 0, depth).await
    }

    async fn camera_pose(jvm: &Jvm, camera: &ClassInstanceRef<Camera>, world: &ClassInstanceRef<World>) -> JvmResult<Mat4> {
        let Some(pose) = Node::to_ancestor(jvm, ClassInstanceRef::from(camera.instance.clone()), world.identity()).await? else {
            return Err(jvm.exception("java/lang/IllegalStateException", "camera outside world").await);
        };
        if pose.determinant() == 0.0 {
            return Err(jvm.exception("java/lang/ArithmeticException", "singular camera transform").await);
        }
        Ok(pose)
    }

    async fn collect(jvm: &Jvm, world: ClassInstanceRef<World>, view: Mat4, projection: Mat4, scope: i32) -> JvmResult<Vec<Draw>> {
        let root = ClassInstanceRef::<Node>::from(world.instance);
        let mut stack = vec![(root, view, 1.0f32)];
        let mut meshes = Vec::new();
        let mut lights = Vec::new();
        while let Some((node, parent, alpha)) = stack.pop() {
            if !jvm.get_field::<bool>(&node, "javax/microedition/m3g/Node", "rendering", "Z").await? {
                continue;
            }
            let alpha = alpha * jvm.get_field::<f32>(&node, "javax/microedition/m3g/Node", "alpha", "F").await?;
            let model_view = if jvm.is_instance(&**node, "javax/microedition/m3g/World") {
                parent
            } else {
                parent * Transformable::composite(jvm, &node).await?
            };
            if jvm.is_instance(&**node, "javax/microedition/m3g/Group") {
                let group = ClassInstanceRef::<Group>::from(node.instance);
                for child in Group::children(jvm, &group).await?.into_iter().rev() {
                    stack.push((child, model_view, alpha));
                }
                continue;
            }
            if jvm.is_instance(&**node, "javax/microedition/m3g/SkinnedMesh") {
                let skeleton = jvm
                    .get_field(&node, "javax/microedition/m3g/SkinnedMesh", "skeleton", "Ljavax/microedition/m3g/Group;")
                    .await?;
                stack.push((skeleton, model_view, alpha));
            }
            let node_scope: i32 = jvm.get_field(&node, "javax/microedition/m3g/Node", "scope", "I").await?;
            if jvm.is_instance(&**node, "javax/microedition/m3g/Light") {
                let light = ClassInstanceRef::<Light>::from(node.instance);
                lights.push((node_scope, Light::light(jvm, &light, model_view).await?));
            } else if node_scope & scope != 0 && jvm.is_instance(&**node, "javax/microedition/m3g/Mesh") {
                meshes.push(VisibleMesh {
                    mesh: ClassInstanceRef::from(node.instance),
                    model_view,
                    scope: node_scope,
                    alpha,
                });
            }
        }
        // A light can follow the meshes it illuminates in traversal order.
        let mut draws = Vec::new();
        let mut context = DrawContext {
            projection,
            lights,
            images: BTreeMap::new(),
        };
        for visible in meshes {
            let mesh = &visible.mesh;
            let buffer: ClassInstanceRef<VertexBuffer> = jvm
                .get_field(mesh, "javax/microedition/m3g/Mesh", "vertices", "Ljavax/microedition/m3g/VertexBuffer;")
                .await?;
            let appearances: ClassInstanceRef<Array<Appearance>> = jvm
                .get_field(mesh, "javax/microedition/m3g/Mesh", "appearances", "[Ljavax/microedition/m3g/Appearance;")
                .await?;
            let indices: ClassInstanceRef<Array<IndexBuffer>> = jvm
                .get_field(mesh, "javax/microedition/m3g/Mesh", "indices", "[Ljavax/microedition/m3g/IndexBuffer;")
                .await?;
            let count = jvm.array_length(&indices).await?;
            let appearances: Vec<ClassInstanceRef<Appearance>> = jvm.load_array(&appearances, 0, count).await?;
            let indices: Vec<ClassInstanceRef<IndexBuffer>> = jvm.load_array(&indices, 0, count).await?;
            for (appearance, index) in appearances.iter().zip(&indices) {
                if !appearance.is_null() {
                    let draw = Self::prepare(jvm, &buffer, index, appearance, &visible, &mut context).await?;
                    draws.push(draw);
                }
            }
        }
        Ok(draws)
    }

    async fn prepare(
        jvm: &Jvm,
        buffer: &ClassInstanceRef<VertexBuffer>,
        indices: &ClassInstanceRef<IndexBuffer>,
        appearance: &ClassInstanceRef<Appearance>,
        visible: &VisibleMesh,
        context: &mut DrawContext,
    ) -> JvmResult<Draw> {
        let Some(positions) = VertexBuffer::attribute(jvm, buffer, VertexBuffer::POSITION).await? else {
            return Err(jvm.exception("java/lang/IllegalStateException", "missing positions").await);
        };
        let triangles = TriangleStripArray::triangles(jvm, indices, positions.len()).await?;
        let layer = jvm.get_field(appearance, "javax/microedition/m3g/Appearance", "layer", "I").await?;
        let mode: ClassInstanceRef<CompositingMode> = jvm
            .get_field(
                appearance,
                "javax/microedition/m3g/Appearance",
                "mode",
                "Ljavax/microedition/m3g/CompositingMode;",
            )
            .await?;
        let mut state = CompositingMode::state(jvm, &mode).await?;
        let model_view = visible.model_view;
        let mut vertex = VertexState {
            model_view,
            projection: context.projection,
            ..Default::default()
        };
        let polygon: ClassInstanceRef<PolygonMode> = jvm
            .get_field(
                appearance,
                "javax/microedition/m3g/Appearance",
                "polygonMode",
                "Ljavax/microedition/m3g/PolygonMode;",
            )
            .await?;
        if !polygon.is_null() {
            PolygonMode::apply(jvm, &polygon, &mut vertex, &mut state).await?;
        }
        let fog: ClassInstanceRef<Fog> = jvm
            .get_field(appearance, "javax/microedition/m3g/Appearance", "fog", "Ljavax/microedition/m3g/Fog;")
            .await?;
        if !fog.is_null() {
            state.fog = Some(Fog::fog(jvm, &fog).await?);
        }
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
            vertex.material = Some(material);
            vertex.lights = context
                .lights
                .iter()
                .filter(|(mask, _)| mask & visible.scope != 0)
                .take(Self::MAX_LIGHTS)
                .map(|(_, light)| *light)
                .collect();
        }
        let distance = (state.blend != (BlendFactor::One, BlendFactor::Zero)).then(|| {
            let center = positions.iter().copied().sum::<Vec3>() / positions.len() as f32;
            -model_view.transform_point3(center).z
        });
        let argb: i32 = jvm.get_field(buffer, "javax/microedition/m3g/VertexBuffer", "defaultColor", "I").await?;
        let color = Vec4::from(ArgbPixel::to_color(argb as u32));
        let colors = VertexBuffer::colors(jvm, buffer).await?;
        let normals = if vertex.material.is_some() {
            VertexBuffer::attribute(jvm, buffer, VertexBuffer::NORMAL).await?
        } else {
            None
        };
        let mut vertices: Vec<_> = positions
            .into_iter()
            .enumerate()
            .map(|(i, position)| {
                let mut color = colors.as_ref().map_or(color, |v| v[i]);
                color.w *= visible.alpha;
                Vertex {
                    position: position.extend(1.0),
                    color,
                    normal: normals.as_ref().map_or(Vec3::Z, |v| v[i]),
                    tex_coords: [Vec3::Z; TEXTURE_UNITS],
                }
            })
            .collect();
        if jvm.is_instance(&**visible.mesh, "javax/microedition/m3g/SkinnedMesh") {
            SkinnedMesh::skin(jvm, &visible.mesh, &mut vertices).await?;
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
            state.textures[unit] = Some(Texture2D::texture(jvm, texture, &mut context.images).await?);
            // VertexBuffer leaves missing coordinates undefined. Sample the origin on that unit.
            let Some(coords) = VertexBuffer::attribute(jvm, buffer, unit).await? else {
                continue;
            };
            let transform = Transformable::composite(jvm, texture).await?;
            for (vertex, coord) in vertices.iter_mut().zip(coords) {
                let uv = transform * coord.extend(1.0);
                vertex.tex_coords[unit] = Vec3::new(uv.x, uv.y, uv.w);
            }
        }
        Ok(Draw {
            layer,
            distance,
            vertex,
            vertices,
            triangles,
            state,
        })
    }
}
