//! Retained-mode M3G scene loading and rendering for the supported JSR-184 objects.

mod render;
mod scene;

use alloc::{boxed::Box, format, string::String as RustString, vec::Vec};

use jvm::{
    Array, ClassInstanceRef, JavaValue, Jvm, Result,
    runtime::{JavaIoInputStream, JavaLangString},
};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::{Object as JavaObject, String};
use wie_backend::canvas::Image as BackendImage;
use wie_jvm_support::{JvmSupport, WieJavaClassProto, WieJvmContext};

use super::lcdui::{Graphics, Image};
use render::{Overrides, Viewport};
use scene::{Compose, Data, Scene};

const OBJECT: &str = "javax/microedition/m3g/Object3D";
const OBJECT_TYPE: &str = "Ljavax/microedition/m3g/Object3D;";
const OBJECT_ARRAY: &str = "[Ljavax/microedition/m3g/Object3D;";
const IMAGE: &str = "javax/microedition/m3g/Image2D";
const IMAGE_TYPE: &str = "Ljavax/microedition/m3g/Image2D;";
const TEXTURE: &str = "javax/microedition/m3g/Texture2D";
const TEXTURE_TYPE: &str = "Ljavax/microedition/m3g/Texture2D;";
const MESH: &str = "javax/microedition/m3g/Mesh";
const WORLD: &str = "javax/microedition/m3g/World";
const APPEARANCE: &str = "javax/microedition/m3g/Appearance";
const APPEARANCE_TYPE: &str = "Ljavax/microedition/m3g/Appearance;";
const APPEARANCE_ARRAY: &str = "[Ljavax/microedition/m3g/Appearance;";
const COMPOSITING: &str = "javax/microedition/m3g/CompositingMode";
const COMPOSITING_TYPE: &str = "Ljavax/microedition/m3g/CompositingMode;";
const TRACK: &str = "javax/microedition/m3g/AnimationTrack";
const TRACK_TYPE: &str = "Ljavax/microedition/m3g/AnimationTrack;";
const TRACK_ARRAY: &str = "[Ljavax/microedition/m3g/AnimationTrack;";
const CONTROLLER: &str = "javax/microedition/m3g/AnimationController";
const CONTROLLER_TYPE: &str = "Ljavax/microedition/m3g/AnimationController;";
const KEYFRAMES: &str = "javax/microedition/m3g/KeyframeSequence";
const KEYFRAMES_TYPE: &str = "Ljavax/microedition/m3g/KeyframeSequence;";
const GRAPHICS_3D: &str = "javax/microedition/m3g/Graphics3D";
const GRAPHICS_3D_TYPE: &str = "Ljavax/microedition/m3g/Graphics3D;";
const MIDP_GRAPHICS_TYPE: &str = "Ljavax/microedition/lcdui/Graphics;";
const MIDP_IMAGE: &str = "javax/microedition/lcdui/Image";
const MIDP_IMAGE_TYPE: &str = "Ljavax/microedition/lcdui/Image;";

pub fn get_protos() -> [WieJavaClassProto; 15] {
    [
        Object3D::as_proto(),
        Transformable::as_proto(),
        Node::as_proto(),
        Group::as_proto(),
        World::as_proto(),
        Mesh::as_proto(),
        Image2D::as_proto(),
        Texture2D::as_proto(),
        Appearance::as_proto(),
        CompositingMode::as_proto(),
        AnimationTrack::as_proto(),
        AnimationController::as_proto(),
        KeyframeSequence::as_proto(),
        Loader::as_proto(),
        Graphics3D::as_proto(),
    ]
}

type ObjectRef = ClassInstanceRef<Object3D>;

async fn array<T>(jvm: &Jvm, descriptor: &str, values: Vec<T>) -> Result<ClassInstanceRef<Array<T>>>
where
    T: Into<JavaValue> + Send + Sync,
{
    let mut target = jvm.instantiate_array(descriptor, values.len()).await?;
    jvm.store_array(&mut target, 0, values).await?;
    Ok(target.into())
}

async fn elements<T>(jvm: &Jvm, values: &ClassInstanceRef<Array<T>>) -> Result<Vec<T>>
where
    T: From<JavaValue> + Send + Sync,
{
    if values.is_null() {
        Ok(Vec::new())
    } else {
        jvm.load_array(values, 0, jvm.array_length(values).await?).await
    }
}

fn cast<T, U>(value: &ClassInstanceRef<T>) -> ClassInstanceRef<U> {
    ClassInstanceRef::new(value.instance.clone())
}

#[java_class(name = "javax/microedition/m3g/Object3D", public, abstract)]
pub struct Object3D {
    #[field(private)]
    userId: i32,
    #[field(private)]
    time: i32,
    #[field(private)]
    tracks: ClassInstanceRef<Array<ClassInstanceRef<AnimationTrack>>>,
}

#[java_methods]
impl Object3D {
    #[method(public)]
    async fn find(jvm: &Jvm, _: &mut WieJvmContext, this: ObjectRef, id: i32) -> Result<ObjectRef> {
        if jvm.get_field::<i32>(&this, OBJECT, "userId", "I").await? == id {
            return Ok(this);
        }
        if jvm.is_instance(&**this, WORLD) {
            let objects = jvm.get_field(&this, WORLD, "objects", OBJECT_ARRAY).await?;
            for object in elements::<ObjectRef>(jvm, &objects).await? {
                if !object.is_null() && jvm.get_field::<i32>(&object, OBJECT, "userId", "I").await? == id {
                    return Ok(object);
                }
            }
        }
        Ok(ClassInstanceRef::new(None))
    }

    #[method(public)]
    async fn animate(jvm: &Jvm, _: &mut WieJvmContext, mut this: ObjectRef, time: i32) -> Result<i32> {
        jvm.put_field(&mut this, OBJECT, "time", "I", time).await?;
        Ok(1)
    }

    #[method(public)]
    async fn get_animation_track_count(jvm: &Jvm, _: &mut WieJvmContext, this: ObjectRef) -> Result<i32> {
        let tracks: ClassInstanceRef<Array<ClassInstanceRef<AnimationTrack>>> = jvm.get_field(&this, OBJECT, "tracks", TRACK_ARRAY).await?;
        Ok(if tracks.is_null() { 0 } else { jvm.array_length(&tracks).await? as i32 })
    }

    #[method(public)]
    async fn get_animation_track(jvm: &Jvm, _: &mut WieJvmContext, this: ObjectRef, index: i32) -> Result<ClassInstanceRef<AnimationTrack>> {
        let tracks: ClassInstanceRef<Array<ClassInstanceRef<AnimationTrack>>> = jvm.get_field(&this, OBJECT, "tracks", TRACK_ARRAY).await?;
        get_element(jvm, &tracks, index).await
    }
}

async fn get_element<T>(jvm: &Jvm, values: &ClassInstanceRef<Array<ClassInstanceRef<T>>>, index: i32) -> Result<ClassInstanceRef<T>>
where
    T: Send + Sync,
{
    if index < 0 || values.is_null() || index as usize >= jvm.array_length(values).await? {
        return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "M3G object index").await);
    }
    Ok(jvm.load_array(values, index as usize, 1).await?.remove(0))
}

#[java_class(
    name = "javax/microedition/m3g/Transformable",
    extends = "javax/microedition/m3g/Object3D",
    public,
    abstract
)]
pub struct Transformable;
#[java_methods]
impl Transformable {}

#[java_class(name = "javax/microedition/m3g/Node", extends = "javax/microedition/m3g/Transformable", public, abstract)]
pub struct Node;
#[java_methods]
impl Node {}

#[java_class(name = "javax/microedition/m3g/Group", extends = "javax/microedition/m3g/Node", public)]
pub struct Group;
#[java_methods]
impl Group {}

#[java_class(name = "javax/microedition/m3g/World", extends = "javax/microedition/m3g/Group", public)]
pub struct World {
    #[field(private)]
    objects: ClassInstanceRef<Array<ObjectRef>>,
    #[field(private)]
    data: ClassInstanceRef<Array<i8>>,
}
#[java_methods]
impl World {}

#[java_class(name = "javax/microedition/m3g/Mesh", extends = "javax/microedition/m3g/Node", public)]
pub struct Mesh {
    #[field(private)]
    appearances: ClassInstanceRef<Array<ClassInstanceRef<Appearance>>>,
}

#[java_methods]
impl Mesh {
    #[method(public)]
    async fn get_appearance(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, index: i32) -> Result<ClassInstanceRef<Appearance>> {
        let values = jvm.get_field(&this, MESH, "appearances", APPEARANCE_ARRAY).await?;
        get_element(jvm, &values, index).await
    }
}

#[java_class(name = "javax/microedition/m3g/Image2D", extends = "javax/microedition/m3g/Object3D", public)]
pub struct Image2D {
    #[field(private)]
    image: ClassInstanceRef<Image>,
}
#[java_methods]
impl Image2D {}

#[java_class(name = "javax/microedition/m3g/Texture2D", extends = "javax/microedition/m3g/Transformable", public)]
pub struct Texture2D {
    #[field(private)]
    image: ClassInstanceRef<Image2D>,
    #[field(private)]
    blending: i32,
}

#[java_methods]
impl Texture2D {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, image: ClassInstanceRef<Image2D>) -> Result<()> {
        if image.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "M3G image").await);
        }
        jvm.put_field(&mut this, TEXTURE, "image", IMAGE_TYPE, image).await?;
        jvm.put_field(&mut this, TEXTURE, "blending", "I", 227i32).await
    }

    #[method(public)]
    async fn set_blending(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, blend: i32) -> Result<()> {
        if !(224..=228).contains(&blend) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "M3G texture blend").await);
        }
        jvm.put_field(&mut this, TEXTURE, "blending", "I", blend).await
    }
}

#[java_class(name = "javax/microedition/m3g/Appearance", extends = "javax/microedition/m3g/Object3D", public)]
pub struct Appearance {
    #[field(private)]
    compositor: ClassInstanceRef<CompositingMode>,
    #[field(private)]
    texture: ClassInstanceRef<Texture2D>,
    #[field(private)]
    textureChanged: bool,
}

#[java_methods]
impl Appearance {
    #[method(public)]
    async fn get_compositing_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<CompositingMode>> {
        jvm.get_field(&this, APPEARANCE, "compositor", COMPOSITING_TYPE).await
    }

    #[method(public)]
    async fn set_compositing_mode(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        mode: ClassInstanceRef<CompositingMode>,
    ) -> Result<()> {
        jvm.put_field(&mut this, APPEARANCE, "compositor", COMPOSITING_TYPE, mode).await
    }

    #[method(public)]
    async fn set_texture(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        index: i32,
        texture: ClassInstanceRef<Texture2D>,
    ) -> Result<()> {
        if index != 0 {
            return Err(jvm
                .exception("java/lang/IndexOutOfBoundsException", "Supported M3G texture unit is 0")
                .await);
        }
        jvm.put_field(&mut this, APPEARANCE, "texture", TEXTURE_TYPE, texture).await?;
        jvm.put_field(&mut this, APPEARANCE, "textureChanged", "Z", true).await
    }
}

#[java_class(name = "javax/microedition/m3g/CompositingMode", extends = "javax/microedition/m3g/Object3D", public)]
pub struct CompositingMode {
    #[field(private)]
    blend: i32,
    #[field(private)]
    threshold: i32,
    #[field(private)]
    depthTest: bool,
    #[field(private)]
    depthWrite: bool,
    #[field(private)]
    colorWrite: bool,
    #[field(private)]
    alphaWrite: bool,
}

impl CompositingMode {
    async fn write(jvm: &Jvm, this: &mut ClassInstanceRef<Self>, value: Compose) -> Result<()> {
        jvm.put_field(this, COMPOSITING, "blend", "I", i32::from(value.blend)).await?;
        jvm.put_field(this, COMPOSITING, "threshold", "I", i32::from(value.alpha_test)).await?;
        jvm.put_field(this, COMPOSITING, "depthTest", "Z", value.depth_test).await?;
        jvm.put_field(this, COMPOSITING, "depthWrite", "Z", value.depth_write).await?;
        jvm.put_field(this, COMPOSITING, "colorWrite", "Z", value.color_write).await?;
        jvm.put_field(this, COMPOSITING, "alphaWrite", "Z", value.alpha_write).await
    }

    async fn read(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> Result<Compose> {
        Ok(Compose {
            blend: jvm.get_field::<i32>(this, COMPOSITING, "blend", "I").await? as u8,
            alpha_test: jvm.get_field::<i32>(this, COMPOSITING, "threshold", "I").await? as u8,
            depth_test: jvm.get_field(this, COMPOSITING, "depthTest", "Z").await?,
            depth_write: jvm.get_field(this, COMPOSITING, "depthWrite", "Z").await?,
            color_write: jvm.get_field(this, COMPOSITING, "colorWrite", "Z").await?,
            alpha_write: jvm.get_field(this, COMPOSITING, "alphaWrite", "Z").await?,
        })
    }
}

#[java_methods]
impl CompositingMode {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> Result<()> {
        Self::write(jvm, &mut this, Compose::default()).await
    }

    #[method(public)]
    async fn set_alpha_write_enable(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, enabled: bool) -> Result<()> {
        jvm.put_field(&mut this, COMPOSITING, "alphaWrite", "Z", enabled).await
    }

    #[method(public)]
    async fn set_blending(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, blend: i32) -> Result<()> {
        if !(64..=68).contains(&blend) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "M3G composition blend").await);
        }
        jvm.put_field(&mut this, COMPOSITING, "blend", "I", blend).await
    }
}

#[java_class(name = "javax/microedition/m3g/AnimationTrack", extends = "javax/microedition/m3g/Object3D", public)]
pub struct AnimationTrack {
    #[field(private)]
    sequence: ClassInstanceRef<KeyframeSequence>,
    #[field(private)]
    controller: ClassInstanceRef<AnimationController>,
}

#[java_methods]
impl AnimationTrack {
    #[method(public)]
    async fn get_keyframe_sequence(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<KeyframeSequence>> {
        jvm.get_field(&this, TRACK, "sequence", KEYFRAMES_TYPE).await
    }

    #[method(public)]
    async fn get_controller(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<ClassInstanceRef<AnimationController>> {
        jvm.get_field(&this, TRACK, "controller", CONTROLLER_TYPE).await
    }
}

#[java_class(name = "javax/microedition/m3g/AnimationController", extends = "javax/microedition/m3g/Object3D", public)]
pub struct AnimationController;
#[java_methods]
impl AnimationController {}

#[java_class(name = "javax/microedition/m3g/KeyframeSequence", extends = "javax/microedition/m3g/Object3D", public)]
pub struct KeyframeSequence {
    #[field(private)]
    duration: i32,
}
#[java_methods]
impl KeyframeSequence {
    #[method(public)]
    async fn get_duration(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> Result<i32> {
        jvm.get_field(&this, KEYFRAMES, "duration", "I").await
    }
}

#[java_class(name = "javax/microedition/m3g/Loader", public)]
pub struct Loader;

#[java_methods]
impl Loader {
    #[method(public, static)]
    async fn load(jvm: &Jvm, _: &mut WieJvmContext, name: ClassInstanceRef<String>) -> Result<ClassInstanceRef<Array<ObjectRef>>> {
        if name.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "M3G resource").await);
        }
        let name = JavaLangString::to_rust_string(jvm, &name).await?.replace('\\', "/");
        let Some(stream) = JvmSupport::open_resource(jvm, &name).await? else {
            return Err(jvm.exception("java/io/FileNotFoundException", &name).await);
        };
        let bytes = JavaIoInputStream::read_until_end(jvm, &stream).await?;
        let _: () = jvm.invoke_virtual(&stream, "java/io/InputStream", "close", "()V", ()).await?;

        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return array(jvm, OBJECT_TYPE, alloc::vec![new_image(jvm, &name).await?]).await;
        }
        let unpacked = io_result(jvm, scene::unpack(&bytes)).await?;
        let scene = io_result(jvm, Scene::parse(&unpacked)).await?;
        let world = load_scene(jvm, &name, &scene, &unpacked).await?;
        array(jvm, OBJECT_TYPE, alloc::vec![world]).await
    }
}

async fn io_result<T>(jvm: &Jvm, result: scene::Result<T>) -> Result<T> {
    match result {
        Ok(value) => Ok(value),
        Err(message) => Err(jvm.exception("java/io/IOException", message).await),
    }
}

async fn new_image(jvm: &Jvm, name: &str) -> Result<ObjectRef> {
    let name = JavaLangString::from_rust_string(jvm, name).await?;
    let image: ClassInstanceRef<Image> = jvm
        .invoke_static(MIDP_IMAGE, "createImage", "(Ljava/lang/String;)Ljavax/microedition/lcdui/Image;", (name,))
        .await?;
    let mut object: ObjectRef = jvm.instantiate_class(IMAGE).await?.into();
    jvm.put_field(&mut object, IMAGE, "image", MIDP_IMAGE_TYPE, image).await?;
    Ok(object)
}

async fn reference<T>(jvm: &Jvm, objects: &[ObjectRef], index: usize) -> Result<ClassInstanceRef<T>> {
    if let Some(value) = objects.get(index) {
        Ok(cast(value))
    } else {
        Err(jvm.exception("java/io/IOException", "Invalid M3G object reference").await)
    }
}

async fn load_scene(jvm: &Jvm, name: &str, scene: &Scene<'_>, unpacked: &[u8]) -> Result<ObjectRef> {
    let mut objects: Vec<ObjectRef> = Vec::with_capacity(scene.objects.len());
    for entry in &scene.objects {
        let mut object: ObjectRef = match &entry.data {
            Data::World { .. } => jvm.instantiate_class(WORLD).await?.into(),
            Data::Mesh { submeshes, .. } => {
                let mut object: ObjectRef = jvm.instantiate_class(MESH).await?.into();
                let mut appearances: Vec<ClassInstanceRef<Appearance>> = Vec::new();
                for &(_, index) in submeshes {
                    appearances.push(reference(jvm, &objects, index).await?);
                }
                let values = array(jvm, APPEARANCE_TYPE, appearances).await?;
                jvm.put_field(&mut object, MESH, "appearances", APPEARANCE_ARRAY, values).await?;
                object
            }
            Data::External(resource) => {
                let path: RustString = match name.rsplit_once('/') {
                    Some((path, _)) if !resource.starts_with('/') => format!("{path}/{resource}"),
                    _ => (*resource).into(),
                };
                new_image(jvm, &path).await?
            }
            Data::Appearance { compose, .. } => {
                let mut object: ObjectRef = jvm.instantiate_class(APPEARANCE).await?.into();
                let mode: ClassInstanceRef<CompositingMode> = reference(jvm, &objects, *compose).await?;
                jvm.put_field(&mut object, APPEARANCE, "compositor", COMPOSITING_TYPE, mode).await?;
                object
            }
            Data::Compose(mode) => {
                let mut object: ClassInstanceRef<CompositingMode> = jvm.instantiate_class(COMPOSITING).await?.into();
                CompositingMode::write(jvm, &mut object, *mode).await?;
                cast(&object)
            }
            Data::Track { frames, controller, .. } => {
                let mut object: ObjectRef = jvm.instantiate_class(TRACK).await?.into();
                let frames: ClassInstanceRef<KeyframeSequence> = reference(jvm, &objects, *frames).await?;
                let controller: ClassInstanceRef<AnimationController> = reference(jvm, &objects, *controller).await?;
                jvm.put_field(&mut object, TRACK, "sequence", KEYFRAMES_TYPE, frames).await?;
                jvm.put_field(&mut object, TRACK, "controller", CONTROLLER_TYPE, controller).await?;
                object
            }
            Data::Keyframes(keys) => {
                let mut object: ObjectRef = jvm.instantiate_class(KEYFRAMES).await?.into();
                jvm.put_field(&mut object, KEYFRAMES, "duration", "I", keys.duration).await?;
                object
            }
            Data::Controller { .. } => jvm.instantiate_class(CONTROLLER).await?.into(),
            _ => ClassInstanceRef::new(None),
        };
        if !object.is_null() {
            jvm.put_field(&mut object, OBJECT, "userId", "I", entry.id).await?;
            if !entry.tracks.is_empty() {
                let mut tracks: Vec<ClassInstanceRef<AnimationTrack>> = Vec::new();
                for &index in &entry.tracks {
                    tracks.push(reference(jvm, &objects, index).await?);
                }
                let tracks = array(jvm, TRACK_TYPE, tracks).await?;
                jvm.put_field(&mut object, OBJECT, "tracks", TRACK_ARRAY, tracks).await?;
            }
        }
        objects.push(object);
    }

    let mut world = objects[scene.world].clone();
    let data = array(jvm, "B", unpacked.iter().map(|&b| b as i8).collect()).await?;
    let objects = array(jvm, OBJECT_TYPE, objects).await?;
    jvm.put_field(&mut world, WORLD, "data", "[B", data).await?;
    jvm.put_field(&mut world, WORLD, "objects", OBJECT_ARRAY, objects).await?;
    Ok(world)
}

#[java_class(name = "javax/microedition/m3g/Graphics3D", public)]
pub struct Graphics3D {
    #[field(private, static)]
    instance: ClassInstanceRef<Graphics3D>,
    #[field(private)]
    target: ClassInstanceRef<Graphics>,
}

#[java_methods]
impl Graphics3D {
    #[method(public, static)]
    async fn get_instance(jvm: &Jvm, _: &mut WieJvmContext) -> Result<ClassInstanceRef<Self>> {
        let instance: ClassInstanceRef<Self> = jvm.get_static_field(GRAPHICS_3D, "instance", GRAPHICS_3D_TYPE).await?;
        if !instance.is_null() {
            return Ok(instance);
        }
        let instance: ClassInstanceRef<Self> = jvm.instantiate_class(GRAPHICS_3D).await?.into();
        jvm.put_static_field(GRAPHICS_3D, "instance", GRAPHICS_3D_TYPE, instance.clone()).await?;
        Ok(instance)
    }

    #[method(public)]
    async fn bind_target(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, target: ClassInstanceRef<JavaObject>) -> Result<()> {
        if target.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "M3G rendering target").await);
        }
        if !jvm.is_instance(&**target, "javax/microedition/lcdui/Graphics") {
            return Err(jvm
                .exception("java/lang/IllegalArgumentException", "M3G target must be LCDUI Graphics")
                .await);
        }
        let current: ClassInstanceRef<Graphics> = jvm.get_field(&this, GRAPHICS_3D, "target", MIDP_GRAPHICS_TYPE).await?;
        if !current.is_null() {
            return Err(jvm.exception("java/lang/IllegalStateException", "M3G target already bound").await);
        }
        jvm.put_field(&mut this, GRAPHICS_3D, "target", MIDP_GRAPHICS_TYPE, cast::<_, Graphics>(&target))
            .await
    }

    #[method(public)]
    async fn release_target(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> Result<()> {
        jvm.put_field(&mut this, GRAPHICS_3D, "target", MIDP_GRAPHICS_TYPE, JavaValue::Object(None))
            .await
    }

    #[method(public)]
    async fn render(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, world: ClassInstanceRef<World>) -> Result<()> {
        if world.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "M3G world").await);
        }
        let mut target: ClassInstanceRef<Graphics> = jvm.get_field(&this, GRAPHICS_3D, "target", MIDP_GRAPHICS_TYPE).await?;
        if target.is_null() {
            return Err(jvm.exception("java/lang/IllegalStateException", "M3G target is not bound").await);
        }
        let clip = Graphics::clip(jvm, &target).await?;
        if clip.width == 0 || clip.height == 0 {
            return Ok(());
        }

        let data: ClassInstanceRef<Array<i8>> = jvm.get_field(&world, WORLD, "data", "[B").await?;
        if data.is_null() {
            return Err(jvm.exception("java/lang/IllegalStateException", "M3G world has no scene").await);
        }
        let mut bytes = alloc::vec![0; jvm.array_length(&data).await?];
        jvm.array_raw_buffer(&data).await?.read(0, &mut bytes)?;
        let scene = io_result(jvm, Scene::parse(&bytes)).await?;
        let table = jvm.get_field(&world, WORLD, "objects", OBJECT_ARRAY).await?;
        let objects = elements::<ObjectRef>(jvm, &table).await?;
        if objects.len() != scene.objects.len() {
            return Err(jvm.exception("java/lang/IllegalStateException", "Invalid M3G object table").await);
        }
        let time = jvm.get_field(&world, OBJECT, "time", "I").await?;

        let mut images = Vec::new();
        let mut overrides = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            let data = &scene.objects[index].data;
            let mut image = None;
            let mut appearance = Overrides::default();
            if matches!(data, Data::External(_)) {
                image = Some(image_pixels(jvm, &cast(object)).await?);
            } else if matches!(data, Data::Appearance { .. }) {
                let mode: ClassInstanceRef<CompositingMode> = jvm.get_field(object, APPEARANCE, "compositor", COMPOSITING_TYPE).await?;
                appearance.compose = Some(if mode.is_null() {
                    Compose::default()
                } else {
                    CompositingMode::read(jvm, &mode).await?
                });
                if jvm.get_field::<bool>(object, APPEARANCE, "textureChanged", "Z").await? {
                    appearance.texture_changed = true;
                    let texture: ClassInstanceRef<Texture2D> = jvm.get_field(object, APPEARANCE, "texture", TEXTURE_TYPE).await?;
                    if !texture.is_null() {
                        let image_ref = jvm.get_field(&texture, TEXTURE, "image", IMAGE_TYPE).await?;
                        let blend = jvm.get_field::<i32>(&texture, TEXTURE, "blending", "I").await? as u8;
                        appearance.texture = Some((image_pixels(jvm, &image_ref).await?, blend));
                    }
                }
            }
            images.push(image);
            overrides.push(appearance);
        }

        let viewport = Viewport {
            width: clip.width,
            height: clip.height,
        };
        let frame = io_result(jvm, render::render(&scene, &images, &overrides, time, viewport)).await?;
        let mut canvas = Graphics::canvas(jvm, &mut target).await?;
        canvas.draw(clip.x, clip.y, clip.width, clip.height, &frame, 0, 0, clip);
        Ok(())
    }
}

async fn image_pixels(jvm: &Jvm, image: &ClassInstanceRef<Image2D>) -> Result<Box<dyn BackendImage>> {
    let image: ClassInstanceRef<Image> = jvm.get_field(image, IMAGE, "image", MIDP_IMAGE_TYPE).await?;
    Image::image(jvm, &image).await
}
