use alloc::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    vec,
    vec::Vec,
};

use jvm::{Array, ClassInstance, ClassInstanceRef, JavaValue, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use jvm_types::FieldAccessFlags;

use rustjava_runtime::classes::java::lang::Object;

use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::m3g::{AnimationController, AnimationTrack, KeyframeSequence, Node};

// abstract class javax.microedition.m3g.Object3D
#[java_class(name = "javax/microedition/m3g/Object3D", public, abstract)]
pub struct Object3D {
    #[field(private)]
    tracks: ClassInstanceRef<Array<AnimationTrack>>,
    #[field(private)]
    userID: i32,
    #[field(private)]
    userObject: ClassInstanceRef<Object>,
}

#[java_methods]
impl Object3D {
    #[method(constructor)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Object3D::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(public)]
    async fn add_animation_track(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        track: ClassInstanceRef<AnimationTrack>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Object3D::addAnimationTrack({this:?}, {track:?})");

        if track.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "track").await);
        }
        let property: i32 = jvm.get_field(&track, "javax/microedition/m3g/AnimationTrack", "property", "I").await?;
        if !AnimationTrack::compatible(jvm, &this, property) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "incompatible animation target").await);
        }
        let mut tracks = Self::tracks(jvm, &this).await?;
        for other in &tracks {
            if other.identity() == track.identity() {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "duplicate track").await);
            }
            if jvm
                .get_field::<i32>(other, "javax/microedition/m3g/AnimationTrack", "property", "I")
                .await?
                == property
                && AnimationTrack::size(jvm, other).await? != AnimationTrack::size(jvm, &track).await?
            {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "incompatible keyframe sizes").await);
            }
        }
        tracks.push(track);
        Self::set_tracks(jvm, &this, tracks).await
    }

    #[method(public)]
    async fn remove_animation_track(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        track: ClassInstanceRef<AnimationTrack>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Object3D::removeAnimationTrack({this:?}, {track:?})");

        if track.is_null() {
            return Ok(());
        }
        let mut tracks = Self::tracks(jvm, &this).await?;
        let Some(index) = tracks.iter().position(|other| other.identity() == track.identity()) else {
            return Ok(());
        };
        tracks.remove(index);
        Self::set_tracks(jvm, &this, tracks).await
    }

    #[method(public)]
    async fn get_animation_track_count(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Object3D::getAnimationTrackCount({this:?})");

        Ok(Self::tracks(jvm, &this).await?.len() as i32)
    }

    #[method(public)]
    async fn get_animation_track(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        index: i32,
    ) -> JvmResult<ClassInstanceRef<AnimationTrack>> {
        tracing::debug!("javax.microedition.m3g.Object3D::getAnimationTrack({this:?}, {index})");

        let mut tracks = Self::tracks(jvm, &this).await?;
        if index as usize >= tracks.len() {
            return Err(jvm.exception("java/lang/IndexOutOfBoundsException", "track index").await);
        }
        Ok(tracks.swap_remove(index as usize))
    }

    async fn tracks(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Vec<ClassInstanceRef<AnimationTrack>>> {
        let tracks: ClassInstanceRef<Array<AnimationTrack>> = jvm
            .get_field(
                this,
                "javax/microedition/m3g/Object3D",
                "tracks",
                "[Ljavax/microedition/m3g/AnimationTrack;",
            )
            .await?;
        if tracks.is_null() {
            return Ok(Vec::new());
        }
        jvm.load_array(&tracks, 0, jvm.array_length(&tracks).await?).await
    }

    async fn set_tracks(jvm: &Jvm, this: &ClassInstanceRef<Self>, tracks: Vec<ClassInstanceRef<AnimationTrack>>) -> JvmResult<()> {
        let array = jvm.instantiate_array("Ljavax/microedition/m3g/AnimationTrack;", tracks.len()).await?;
        jvm.store_array(&array, 0, tracks).await?;
        jvm.put_field(
            this,
            "javax/microedition/m3g/Object3D",
            "tracks",
            "[Ljavax/microedition/m3g/AnimationTrack;",
            array,
        )
        .await
    }

    #[method(public)]
    async fn find(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, id: i32) -> JvmResult<ClassInstanceRef<Object3D>> {
        tracing::debug!("javax.microedition.m3g.Object3D::find({this:?}, {id})");

        let mut stack = vec![this];
        let mut visited = BTreeSet::new();
        while let Some(object) = stack.pop() {
            if object.is_null() || !visited.insert(object.identity()) {
                continue;
            }
            if jvm.get_field::<i32>(&object, "javax/microedition/m3g/Object3D", "userID", "I").await? == id {
                return Ok(object);
            }
            Self::references(jvm, &object, &mut stack).await?;
            stack.extend(
                Self::tracks(jvm, &object)
                    .await?
                    .into_iter()
                    .map(|track| ClassInstanceRef::from(track.instance)),
            );
        }
        Ok(ClassInstanceRef::new(None))
    }

    #[method(public, final)]
    async fn animate(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, time: i32) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Object3D::animate({this:?}, {time})");

        let mut validity = i32::MAX;
        let mut stack = vec![this];
        let mut visited = BTreeSet::new();
        while let Some(object) = stack.pop() {
            if object.is_null() || !visited.insert(object.identity()) {
                continue;
            }
            Self::references(jvm, &object, &mut stack).await?;
            let mut properties = BTreeMap::<i32, Vec<f32>>::new();
            for track in Self::tracks(jvm, &object).await? {
                let controller: ClassInstanceRef<AnimationController> = jvm
                    .get_field(
                        &track,
                        "javax/microedition/m3g/AnimationTrack",
                        "controller",
                        "Ljavax/microedition/m3g/AnimationController;",
                    )
                    .await?;
                if controller.is_null() {
                    continue;
                }
                let weight: f32 = jvm
                    .get_field(&controller, "javax/microedition/m3g/AnimationController", "weight", "F")
                    .await?;
                if weight == 0.0 {
                    continue;
                }
                let start: i32 = jvm
                    .get_field(&controller, "javax/microedition/m3g/AnimationController", "start", "I")
                    .await?;
                let end: i32 = jvm
                    .get_field(&controller, "javax/microedition/m3g/AnimationController", "end", "I")
                    .await?;
                if start != end && !(start..end).contains(&time) {
                    if time < start {
                        validity = validity.min(start.saturating_sub(time));
                    }
                    continue;
                }
                let position = AnimationController::position(jvm, &controller, time).await?;
                let sequence: ClassInstanceRef<KeyframeSequence> = jvm
                    .get_field(
                        &track,
                        "javax/microedition/m3g/AnimationTrack",
                        "sequence",
                        "Ljavax/microedition/m3g/KeyframeSequence;",
                    )
                    .await?;
                let property: i32 = jvm.get_field(&track, "javax/microedition/m3g/AnimationTrack", "property", "I").await?;
                let sample = KeyframeSequence::sample(jvm, &sequence, position).await?;
                let result = properties.entry(property).or_insert_with(|| vec![0.0; sample.len()]);
                for (sum, value) in result.iter_mut().zip(sample) {
                    *sum += weight * value;
                }
                validity = 0;
            }
            for (property, value) in properties {
                AnimationTrack::apply(jvm, &object, property, &value).await?;
            }
        }
        Ok(validity)
    }

    #[method(public, final)]
    async fn duplicate(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Object3D>> {
        tracing::debug!("javax.microedition.m3g.Object3D::duplicate({this:?})");

        // Allocate the complete subtree first so forward references (e.g. the active camera) can be redirected.
        let mut copies = BTreeMap::new();
        let mut stack = vec![this.clone()];
        let mut originals = Vec::new();
        while let Some(object) = stack.pop() {
            Self::descendants(jvm, &object, &mut stack).await?;
            let mut class = object.class_definition();
            while !class.name().starts_with("javax/microedition/m3g/")
                && let Some(parent) = class.super_class_name()
            {
                class = jvm.resolve_class(&parent).await?.definition;
            }
            let copy = jvm.instantiate_class(&class.name()).await?;
            copies.insert(object.identity(), copy.clone());
            originals.push((object, copy));
        }
        for (object, copy) in originals {
            let mut class = copy.class_definition();
            loop {
                for field in class.fields() {
                    if field.access_flags().contains(FieldAccessFlags::STATIC) {
                        continue;
                    }
                    let value = match object.get_field(&*field)? {
                        JavaValue::Object(_) if field.name() == "parent" && object.identity() == this.identity() => JavaValue::Object(None),
                        JavaValue::Object(Some(reference)) => Self::duplicate_reference(jvm, reference, &field.descriptor(), &copies).await?.into(),
                        value => value,
                    };
                    copy.put_field(&*field, value)?;
                }
                let Some(parent) = class.super_class_name() else { break };
                if parent == "java/lang/Object" {
                    break;
                }
                class = jvm.resolve_class(&parent).await?.definition;
            }
        }
        Ok(ClassInstanceRef::from(copies.remove(&this.identity())))
    }

    async fn duplicate_reference(
        jvm: &Jvm,
        reference: Arc<dyn ClassInstance>,
        descriptor: &str,
        copies: &BTreeMap<usize, Arc<dyn ClassInstance>>,
    ) -> JvmResult<Arc<dyn ClassInstance>> {
        if descriptor.starts_with('[') {
            // Arrays are private storage, including containers of shared references.
            let array = jvm.shallow_clone(&reference)?;
            if descriptor == "[Ljavax/microedition/m3g/Node;" {
                let nodes: Vec<ClassInstanceRef<Node>> = jvm.load_array(&array, 0, jvm.array_length(&array).await?).await?;
                for (index, node) in nodes.iter().enumerate() {
                    if !node.is_null()
                        && let Some(target) = copies.get(&node.identity())
                    {
                        jvm.store_array(&array, index, [target.clone()]).await?;
                    }
                }
            }
            return Ok(array);
        }
        if descriptor == "Ljavax/microedition/lcdui/Image;" {
            let image = jvm.shallow_clone(&reference)?;
            let pixels: ClassInstanceRef<Array<i8>> = jvm.get_field(&image, "javax/microedition/lcdui/Image", "imgData", "[B").await?;
            jvm.put_field(&image, "javax/microedition/lcdui/Image", "imgData", "[B", jvm.shallow_clone(&pixels)?)
                .await?;
            return Ok(image);
        }
        if descriptor.starts_with("Ljavax/microedition/m3g/")
            && let Some(target) = copies.get(&reference.identity())
        {
            return Ok(target.clone());
        }
        Ok(reference)
    }

    pub async fn descendants<T: Sync>(jvm: &Jvm, object: &ClassInstanceRef<T>, stack: &mut Vec<ClassInstanceRef<T>>) -> JvmResult<()> {
        if jvm.is_instance(&***object, "javax/microedition/m3g/Group") {
            let array: ClassInstanceRef<Array<Object3D>> = jvm
                .get_field(object, "javax/microedition/m3g/Group", "children", "[Ljavax/microedition/m3g/Node;")
                .await?;
            let items: Vec<ClassInstanceRef<T>> = jvm.load_array(&array, 0, jvm.array_length(&array).await?).await?;
            stack.extend(items);
        }
        if jvm.is_instance(&***object, "javax/microedition/m3g/SkinnedMesh") {
            stack.push(
                jvm.get_field(object, "javax/microedition/m3g/SkinnedMesh", "skeleton", "Ljavax/microedition/m3g/Group;")
                    .await?,
            );
        }
        Ok(())
    }

    async fn references(jvm: &Jvm, object: &ClassInstanceRef<Self>, stack: &mut Vec<ClassInstanceRef<Self>>) -> JvmResult<()> {
        // Parent and alignment links do not participate in Object3D reachability.
        if jvm.is_instance(&***object, "javax/microedition/m3g/World") {
            stack.push(
                jvm.get_field(object, "javax/microedition/m3g/World", "camera", "Ljavax/microedition/m3g/Camera;")
                    .await?,
            );
            stack.push(
                jvm.get_field(
                    object,
                    "javax/microedition/m3g/World",
                    "background",
                    "Ljavax/microedition/m3g/Background;",
                )
                .await?,
            );
        }
        Self::descendants(jvm, object, stack).await?;
        if jvm.is_instance(&***object, "javax/microedition/m3g/Sprite3D") {
            stack.push(
                jvm.get_field(object, "javax/microedition/m3g/Sprite3D", "image", "Ljavax/microedition/m3g/Image2D;")
                    .await?,
            );
            stack.push(
                jvm.get_field(
                    object,
                    "javax/microedition/m3g/Sprite3D",
                    "appearance",
                    "Ljavax/microedition/m3g/Appearance;",
                )
                .await?,
            );
        }
        if jvm.is_instance(&***object, "javax/microedition/m3g/Mesh") {
            stack.push(
                jvm.get_field(object, "javax/microedition/m3g/Mesh", "vertices", "Ljavax/microedition/m3g/VertexBuffer;")
                    .await?,
            );
            let array: ClassInstanceRef<Array<Object3D>> = jvm
                .get_field(object, "javax/microedition/m3g/Mesh", "indices", "[Ljavax/microedition/m3g/IndexBuffer;")
                .await?;
            let items: Vec<ClassInstanceRef<Object3D>> = jvm.load_array(&array, 0, jvm.array_length(&array).await?).await?;
            stack.extend(items);
            let array: ClassInstanceRef<Array<Object3D>> = jvm
                .get_field(
                    object,
                    "javax/microedition/m3g/Mesh",
                    "appearances",
                    "[Ljavax/microedition/m3g/Appearance;",
                )
                .await?;
            let items: Vec<ClassInstanceRef<Object3D>> = jvm.load_array(&array, 0, jvm.array_length(&array).await?).await?;
            stack.extend(items);
        }
        if jvm.is_instance(&***object, "javax/microedition/m3g/MorphingMesh") {
            let targets: ClassInstanceRef<Array<Object3D>> = jvm
                .get_field(
                    object,
                    "javax/microedition/m3g/MorphingMesh",
                    "targets",
                    "[Ljavax/microedition/m3g/VertexBuffer;",
                )
                .await?;
            let buffers: Vec<ClassInstanceRef<Object3D>> = jvm.load_array(&targets, 0, jvm.array_length(&targets).await?).await?;
            stack.extend(buffers);
        }
        if jvm.is_instance(&***object, "javax/microedition/m3g/Appearance") {
            stack.push(
                jvm.get_field(
                    object,
                    "javax/microedition/m3g/Appearance",
                    "mode",
                    "Ljavax/microedition/m3g/CompositingMode;",
                )
                .await?,
            );
            stack.push(
                jvm.get_field(object, "javax/microedition/m3g/Appearance", "fog", "Ljavax/microedition/m3g/Fog;")
                    .await?,
            );
            stack.push(
                jvm.get_field(
                    object,
                    "javax/microedition/m3g/Appearance",
                    "material",
                    "Ljavax/microedition/m3g/Material;",
                )
                .await?,
            );
            stack.push(
                jvm.get_field(
                    object,
                    "javax/microedition/m3g/Appearance",
                    "polygonMode",
                    "Ljavax/microedition/m3g/PolygonMode;",
                )
                .await?,
            );
            let array: ClassInstanceRef<Array<Object3D>> = jvm
                .get_field(
                    object,
                    "javax/microedition/m3g/Appearance",
                    "textures",
                    "[Ljavax/microedition/m3g/Texture2D;",
                )
                .await?;
            let items: Vec<ClassInstanceRef<Object3D>> = jvm.load_array(&array, 0, jvm.array_length(&array).await?).await?;
            stack.extend(items);
        }
        if jvm.is_instance(&***object, "javax/microedition/m3g/Texture2D") {
            stack.push(
                jvm.get_field(object, "javax/microedition/m3g/Texture2D", "image", "Ljavax/microedition/m3g/Image2D;")
                    .await?,
            );
        }
        if jvm.is_instance(&***object, "javax/microedition/m3g/Background") {
            stack.push(
                jvm.get_field(object, "javax/microedition/m3g/Background", "image", "Ljavax/microedition/m3g/Image2D;")
                    .await?,
            );
        }
        if jvm.is_instance(&***object, "javax/microedition/m3g/VertexBuffer") {
            let array: ClassInstanceRef<Array<Object3D>> = jvm
                .get_field(
                    object,
                    "javax/microedition/m3g/VertexBuffer",
                    "attributes",
                    "[Ljavax/microedition/m3g/VertexArray;",
                )
                .await?;
            let items: Vec<ClassInstanceRef<Object3D>> = jvm.load_array(&array, 0, jvm.array_length(&array).await?).await?;
            stack.extend(items);
        }
        if jvm.is_instance(&***object, "javax/microedition/m3g/AnimationTrack") {
            stack.push(
                jvm.get_field(
                    object,
                    "javax/microedition/m3g/AnimationTrack",
                    "sequence",
                    "Ljavax/microedition/m3g/KeyframeSequence;",
                )
                .await?,
            );
            stack.push(
                jvm.get_field(
                    object,
                    "javax/microedition/m3g/AnimationTrack",
                    "controller",
                    "Ljavax/microedition/m3g/AnimationController;",
                )
                .await?,
            );
        }
        Ok(())
    }

    #[method(public, name = "setUserID")]
    async fn set_user_id(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, id: i32) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Object3D::setUserID({this:?}, {id})");

        jvm.put_field(&this, "javax/microedition/m3g/Object3D", "userID", "I", id).await
    }

    #[method(public, name = "getUserID")]
    async fn get_user_id(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Object3D::getUserID({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Object3D", "userID", "I").await
    }

    #[method(public)]
    async fn set_user_object(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, object: ClassInstanceRef<Object>) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.Object3D::setUserObject({this:?}, {object:?})");

        jvm.put_field(&this, "javax/microedition/m3g/Object3D", "userObject", "Ljava/lang/Object;", object)
            .await
    }

    #[method(public)]
    async fn get_user_object(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Object>> {
        tracing::debug!("javax.microedition.m3g.Object3D::getUserObject({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/Object3D", "userObject", "Ljava/lang/Object;")
            .await
    }

    #[method(public)]
    async fn get_references(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        references: ClassInstanceRef<Array<Object3D>>,
    ) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.Object3D::getReferences({this:?}, {references:?})");

        let mut items = Vec::new();
        Self::references(jvm, &this, &mut items).await?;
        items.retain(|item| !item.is_null());
        items.extend(
            Self::tracks(jvm, &this)
                .await?
                .into_iter()
                .map(|track| ClassInstanceRef::from(track.instance)),
        );
        let count = items.len();
        if !references.is_null() {
            if jvm.array_length(&references).await? < count {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "references length").await);
            }
            jvm.store_array(&references, 0, items).await?;
        }
        Ok(count as i32)
    }
}
