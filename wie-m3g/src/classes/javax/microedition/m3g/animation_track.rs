use glam::Vec4;
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use libm::roundf;

use wie_jvm_support::WieJvmContext;

use crate::classes::javax::microedition::m3g::{AnimationController, Camera, KeyframeSequence, Object3D, Sprite3D};

// class javax.microedition.m3g.AnimationTrack
#[java_class(name = "javax/microedition/m3g/AnimationTrack", extends = "javax/microedition/m3g/Object3D", public)]
pub struct AnimationTrack {
    #[field(public, static, final)]
    ALPHA: i32,
    #[field(public, static, final)]
    AMBIENT_COLOR: i32,
    #[field(public, static, final)]
    COLOR: i32,
    #[field(public, static, final)]
    CROP: i32,
    #[field(public, static, final)]
    DENSITY: i32,
    #[field(public, static, final)]
    DIFFUSE_COLOR: i32,
    #[field(public, static, final)]
    EMISSIVE_COLOR: i32,
    #[field(public, static, final)]
    FAR_DISTANCE: i32,
    #[field(public, static, final)]
    FIELD_OF_VIEW: i32,
    #[field(public, static, final)]
    INTENSITY: i32,
    #[field(public, static, final)]
    MORPH_WEIGHTS: i32,
    #[field(public, static, final)]
    NEAR_DISTANCE: i32,
    #[field(public, static, final)]
    ORIENTATION: i32,
    #[field(public, static, final)]
    PICKABILITY: i32,
    #[field(public, static, final)]
    SCALE: i32,
    #[field(public, static, final)]
    SHININESS: i32,
    #[field(public, static, final)]
    SPECULAR_COLOR: i32,
    #[field(public, static, final)]
    SPOT_ANGLE: i32,
    #[field(public, static, final)]
    SPOT_EXPONENT: i32,
    #[field(public, static, final)]
    TRANSLATION: i32,
    #[field(public, static, final)]
    VISIBILITY: i32,
    #[field(private)]
    sequence: ClassInstanceRef<KeyframeSequence>,
    #[field(private)]
    controller: ClassInstanceRef<AnimationController>,
    #[field(private)]
    property: i32,
}

#[java_methods]
impl AnimationTrack {
    pub const ALPHA: i32 = 256;
    pub const AMBIENT_COLOR: i32 = 257;
    pub const COLOR: i32 = 258;
    pub const CROP: i32 = 259;
    pub const DENSITY: i32 = 260;
    pub const DIFFUSE_COLOR: i32 = 261;
    pub const EMISSIVE_COLOR: i32 = 262;
    pub const FAR_DISTANCE: i32 = 263;
    pub const FIELD_OF_VIEW: i32 = 264;
    pub const INTENSITY: i32 = 265;
    pub const MORPH_WEIGHTS: i32 = 266;
    pub const NEAR_DISTANCE: i32 = 267;
    pub const ORIENTATION: i32 = 268;
    pub const PICKABILITY: i32 = 269;
    pub const SCALE: i32 = 270;
    pub const SHININESS: i32 = 271;
    pub const SPECULAR_COLOR: i32 = 272;
    pub const SPOT_ANGLE: i32 = 273;
    pub const SPOT_EXPONENT: i32 = 274;
    pub const TRANSLATION: i32 = 275;
    pub const VISIBILITY: i32 = 276;

    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.AnimationTrack::<clinit>()");

        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "ALPHA", "I", Self::ALPHA)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "AMBIENT_COLOR", "I", Self::AMBIENT_COLOR)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "COLOR", "I", Self::COLOR)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "CROP", "I", Self::CROP)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "DENSITY", "I", Self::DENSITY)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "DIFFUSE_COLOR", "I", Self::DIFFUSE_COLOR)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "EMISSIVE_COLOR", "I", Self::EMISSIVE_COLOR)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "FAR_DISTANCE", "I", Self::FAR_DISTANCE)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "FIELD_OF_VIEW", "I", Self::FIELD_OF_VIEW)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "INTENSITY", "I", Self::INTENSITY)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "MORPH_WEIGHTS", "I", Self::MORPH_WEIGHTS)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "NEAR_DISTANCE", "I", Self::NEAR_DISTANCE)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "ORIENTATION", "I", Self::ORIENTATION)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "PICKABILITY", "I", Self::PICKABILITY)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "SCALE", "I", Self::SCALE)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "SHININESS", "I", Self::SHININESS)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "SPECULAR_COLOR", "I", Self::SPECULAR_COLOR)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "SPOT_ANGLE", "I", Self::SPOT_ANGLE)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "SPOT_EXPONENT", "I", Self::SPOT_EXPONENT)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "TRANSLATION", "I", Self::TRANSLATION)
            .await?;
        jvm.put_static_field("javax/microedition/m3g/AnimationTrack", "VISIBILITY", "I", Self::VISIBILITY)
            .await?;
        Ok(())
    }

    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        sequence: ClassInstanceRef<KeyframeSequence>,
        property: i32,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.AnimationTrack::<init>({this:?}, {sequence:?}, {property})");

        let _: () = jvm.invoke_special(&this, "javax/microedition/m3g/Object3D", "<init>", "()V", ()).await?;
        if sequence.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "sequence").await);
        }
        let size: i32 = jvm
            .get_field(&sequence, "javax/microedition/m3g/KeyframeSequence", "components", "I")
            .await?;
        let valid = match property {
            Self::AMBIENT_COLOR | Self::COLOR | Self::DIFFUSE_COLOR | Self::EMISSIVE_COLOR | Self::SPECULAR_COLOR | Self::TRANSLATION => size == 3,
            Self::CROP => matches!(size, 2 | 4),
            Self::ORIENTATION => size == 4,
            Self::SCALE => matches!(size, 1 | 3),
            Self::MORPH_WEIGHTS => true,
            Self::ALPHA..=Self::VISIBILITY => size == 1,
            _ => false,
        };
        if !valid {
            return Err(jvm
                .exception("java/lang/IllegalArgumentException", "animation target or component count")
                .await);
        }
        jvm.put_field(&this, "javax/microedition/m3g/AnimationTrack", "property", "I", property)
            .await?;
        jvm.put_field(
            &this,
            "javax/microedition/m3g/AnimationTrack",
            "sequence",
            "Ljavax/microedition/m3g/KeyframeSequence;",
            sequence,
        )
        .await
    }

    #[method(public)]
    async fn set_controller(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        controller: ClassInstanceRef<AnimationController>,
    ) -> JvmResult<()> {
        tracing::debug!("javax.microedition.m3g.AnimationTrack::setController({this:?}, {controller:?})");

        jvm.put_field(
            &this,
            "javax/microedition/m3g/AnimationTrack",
            "controller",
            "Ljavax/microedition/m3g/AnimationController;",
            controller,
        )
        .await
    }

    #[method(public)]
    async fn get_controller(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<AnimationController>> {
        tracing::debug!("javax.microedition.m3g.AnimationTrack::getController({this:?})");

        jvm.get_field(
            &this,
            "javax/microedition/m3g/AnimationTrack",
            "controller",
            "Ljavax/microedition/m3g/AnimationController;",
        )
        .await
    }

    #[method(public)]
    async fn get_keyframe_sequence(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<KeyframeSequence>> {
        tracing::debug!("javax.microedition.m3g.AnimationTrack::getKeyframeSequence({this:?})");

        jvm.get_field(
            &this,
            "javax/microedition/m3g/AnimationTrack",
            "sequence",
            "Ljavax/microedition/m3g/KeyframeSequence;",
        )
        .await
    }

    #[method(public)]
    async fn get_target_property(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("javax.microedition.m3g.AnimationTrack::getTargetProperty({this:?})");

        jvm.get_field(&this, "javax/microedition/m3g/AnimationTrack", "property", "I").await
    }

    pub async fn size(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<i32> {
        let sequence: ClassInstanceRef<KeyframeSequence> = jvm
            .get_field(
                this,
                "javax/microedition/m3g/AnimationTrack",
                "sequence",
                "Ljavax/microedition/m3g/KeyframeSequence;",
            )
            .await?;
        jvm.get_field(&sequence, "javax/microedition/m3g/KeyframeSequence", "components", "I")
            .await
    }

    pub fn compatible(jvm: &Jvm, target: &ClassInstanceRef<Object3D>, property: i32) -> bool {
        let is = |class| jvm.is_instance(&***target, class);
        match property {
            Self::TRANSLATION | Self::ORIENTATION | Self::SCALE => is("javax/microedition/m3g/Transformable"),
            Self::MORPH_WEIGHTS => is("javax/microedition/m3g/MorphingMesh"),
            Self::PICKABILITY | Self::VISIBILITY => is("javax/microedition/m3g/Node"),
            Self::ALPHA => {
                is("javax/microedition/m3g/Node")
                    || is("javax/microedition/m3g/Material")
                    || is("javax/microedition/m3g/Background")
                    || is("javax/microedition/m3g/VertexBuffer")
            }
            Self::COLOR => {
                is("javax/microedition/m3g/Light")
                    || is("javax/microedition/m3g/Background")
                    || is("javax/microedition/m3g/Fog")
                    || is("javax/microedition/m3g/Texture2D")
                    || is("javax/microedition/m3g/VertexBuffer")
            }
            Self::CROP => is("javax/microedition/m3g/Background") || is("javax/microedition/m3g/Sprite3D"),
            Self::DENSITY => is("javax/microedition/m3g/Fog"),
            Self::AMBIENT_COLOR | Self::DIFFUSE_COLOR | Self::EMISSIVE_COLOR | Self::SPECULAR_COLOR | Self::SHININESS => {
                is("javax/microedition/m3g/Material")
            }
            Self::FIELD_OF_VIEW => is("javax/microedition/m3g/Camera"),
            Self::NEAR_DISTANCE | Self::FAR_DISTANCE => is("javax/microedition/m3g/Camera") || is("javax/microedition/m3g/Fog"),
            Self::INTENSITY | Self::SPOT_ANGLE | Self::SPOT_EXPONENT => is("javax/microedition/m3g/Light"),
            _ => false,
        }
    }

    pub async fn apply(jvm: &Jvm, target: &ClassInstanceRef<Object3D>, property: i32, value: &[f32]) -> JvmResult<()> {
        let is = |class| jvm.is_instance(&***target, class);
        let first = value[0];
        match property {
            Self::MORPH_WEIGHTS => {
                let weights: ClassInstanceRef<Array<f32>> = jvm.get_field(target, "javax/microedition/m3g/MorphingMesh", "weights", "[F").await?;
                let mut values = value.to_vec();
                values.resize(jvm.array_length(&weights).await?, 0.0);
                jvm.store_array(&weights, 0, values).await
            }
            Self::TRANSLATION | Self::ORIENTATION | Self::SCALE => {
                // Store the weighted quaternion directly to avoid a round trip through angle-axis.
                let (field, data): (_, &[f32]) = match property {
                    Self::ORIENTATION => ("orientation", &Vec4::from_slice(value).normalize_or(Vec4::W).to_array()),
                    Self::SCALE if value.len() == 1 => ("scale", &[first; 3]),
                    Self::SCALE => ("scale", value),
                    _ => ("translation", value),
                };
                let mut array: ClassInstanceRef<Array<f32>> = jvm.get_field(target, "javax/microedition/m3g/Transformable", field, "[F").await?;
                if array.is_null() {
                    array = jvm.instantiate_array("F", data.len()).await?.into();
                    jvm.put_field(target, "javax/microedition/m3g/Transformable", field, "[F", array.clone())
                        .await?;
                }
                jvm.store_array(&array, 0, data.iter().copied()).await
            }
            Self::VISIBILITY => jvm.put_field(target, "javax/microedition/m3g/Node", "rendering", "Z", first >= 0.5).await,
            Self::PICKABILITY => jvm.put_field(target, "javax/microedition/m3g/Node", "picking", "Z", first >= 0.5).await,
            Self::ALPHA if is("javax/microedition/m3g/Node") => {
                jvm.put_field(target, "javax/microedition/m3g/Node", "alpha", "F", first.clamp(0.0, 1.0))
                    .await
            }
            Self::CROP => {
                let (class, min, max) = if is("javax/microedition/m3g/Sprite3D") {
                    ("javax/microedition/m3g/Sprite3D", -Sprite3D::MAX_CROP, Sprite3D::MAX_CROP)
                } else {
                    ("javax/microedition/m3g/Background", 0, i32::MAX)
                };
                jvm.put_field(target, class, "cropX", "I", roundf(first) as i32).await?;
                jvm.put_field(target, class, "cropY", "I", roundf(value[1]) as i32).await?;
                if value.len() == 4 {
                    jvm.put_field(target, class, "cropWidth", "I", (roundf(value[2]) as i32).clamp(min, max))
                        .await?;
                    jvm.put_field(target, class, "cropHeight", "I", (roundf(value[3]) as i32).clamp(min, max))
                        .await?;
                }
                Ok(())
            }
            Self::DENSITY => jvm.put_field(target, "javax/microedition/m3g/Fog", "density", "F", first.max(0.0)).await,
            Self::INTENSITY => jvm.put_field(target, "javax/microedition/m3g/Light", "intensity", "F", first).await,
            Self::SPOT_ANGLE => {
                jvm.put_field(target, "javax/microedition/m3g/Light", "spotAngle", "F", first.clamp(0.0, 90.0))
                    .await
            }
            Self::SPOT_EXPONENT => {
                jvm.put_field(target, "javax/microedition/m3g/Light", "spotExponent", "F", first.clamp(0.0, 128.0))
                    .await
            }
            Self::SHININESS => {
                jvm.put_field(target, "javax/microedition/m3g/Material", "shininess", "F", first.clamp(0.0, 128.0))
                    .await
            }
            Self::NEAR_DISTANCE | Self::FAR_DISTANCE if is("javax/microedition/m3g/Fog") => {
                let field = if property == Self::NEAR_DISTANCE {
                    "nearDistance"
                } else {
                    "farDistance"
                };
                jvm.put_field(target, "javax/microedition/m3g/Fog", field, "F", first).await
            }
            Self::FIELD_OF_VIEW | Self::NEAR_DISTANCE | Self::FAR_DISTANCE => {
                let kind: i32 = jvm.get_field(target, "javax/microedition/m3g/Camera", "kind", "I").await?;
                if kind == Camera::GENERIC {
                    return Ok(());
                }
                let params: ClassInstanceRef<Array<f32>> = jvm.get_field(target, "javax/microedition/m3g/Camera", "params", "[F").await?;
                // params is [fovy or height, aspect ratio, near, far]; keep the ranges the setters enforce.
                let smallest_positive = f32::from_bits(1);
                let perspective = kind == Camera::PERSPECTIVE;
                let (index, param) = match property {
                    Self::FIELD_OF_VIEW if perspective => (0, first.clamp(smallest_positive, 180.0f32.next_down())),
                    Self::FIELD_OF_VIEW => (0, first.max(smallest_positive)),
                    Self::NEAR_DISTANCE => (2, if perspective { first.max(smallest_positive) } else { first }),
                    _ => (3, if perspective { first.max(smallest_positive) } else { first }),
                };
                jvm.store_array(&params, index, [param]).await
            }
            // Packed ARGB fields: the colour properties, and ALPHA on targets other than Node.
            _ => {
                let (class, field) = match property {
                    Self::AMBIENT_COLOR => ("javax/microedition/m3g/Material", "ambient"),
                    Self::DIFFUSE_COLOR => ("javax/microedition/m3g/Material", "diffuse"),
                    Self::EMISSIVE_COLOR => ("javax/microedition/m3g/Material", "emissive"),
                    Self::SPECULAR_COLOR => ("javax/microedition/m3g/Material", "specular"),
                    // COLOR or ALPHA: the packed colour of the target's class. ALPHA on a Material is the diffuse alpha.
                    _ if is("javax/microedition/m3g/Material") => ("javax/microedition/m3g/Material", "diffuse"),
                    _ if is("javax/microedition/m3g/Background") => ("javax/microedition/m3g/Background", "color"),
                    _ if is("javax/microedition/m3g/VertexBuffer") => ("javax/microedition/m3g/VertexBuffer", "defaultColor"),
                    _ if is("javax/microedition/m3g/Texture2D") => ("javax/microedition/m3g/Texture2D", "blendColor"),
                    _ if is("javax/microedition/m3g/Light") => ("javax/microedition/m3g/Light", "color"),
                    _ => ("javax/microedition/m3g/Fog", "color"),
                };
                let old: i32 = jvm.get_field(target, class, field, "I").await?;
                let channel = |v: f32| roundf(v.clamp(0.0, 1.0) * 255.0) as i32;
                let color = if property == Self::ALPHA {
                    (old & 0xffffff) | (channel(first) << 24)
                } else {
                    (old & !0xffffff) | (channel(first) << 16) | (channel(value[1]) << 8) | channel(value[2])
                };
                jvm.put_field(target, class, field, "I", color).await
            }
        }
    }
}
