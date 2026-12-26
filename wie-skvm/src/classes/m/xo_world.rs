use alloc::vec::Vec;

use bytemuck::{Zeroable, cast, cast_slice, cast_vec};
use glam::{DMat3, DVec3, IVec2};
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult, runtime::JavaIoInputStream};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::io::InputStream;

use wie_backend::render::target::Target;
use wie_jvm_support::{WieJvmContext, WieResultExt};
use wie_micro3d::{
    fixed::{Affine, Angle, Fixed, FixedVector},
    mbac::Model,
    mtra::{Animation, Frame},
    pose::PosedModel,
    scene::{self, Effect, EnvironmentAttribute, Layout, Projection, SpecialPrimitiveOrder, TextureHandle},
    texture,
};
use wie_midp::classes::javax::microedition::lcdui::{Graphics, Image};

use crate::classes::m::{A3, V3};

// class m.XO_World
#[java_class(name = "m/XO_World", public)]
pub struct XOWorld {
    #[field(public)]
    MODE: i32,
    #[field(public, static, final)]
    STYPE_FLAT: i32,
    #[field(public, static, final)]
    STYPE_SMOOTH: i32,
    #[field(public, static, final)]
    RTYPE_ORIGINAL: i32,
    #[field(public, static, final)]
    RTYPE_OGL_ORTH: i32,
    #[field(public, static, final)]
    RTYPE_OGL_PERS: i32,
    // The MBAC, MTRA and BMP files; null until loaded and after dispose.
    #[field(private)]
    mbac: ClassInstanceRef<Array<i8>>,
    #[field(private)]
    mtra: ClassInstanceRef<Array<i8>>,
    #[field(private)]
    bmp: ClassInstanceRef<Array<i8>>,
    // The last setPosture arguments, posed when drawn.
    #[field(private)]
    action: i32,
    #[field(private)]
    frame: i32,
    // The last setView arguments.
    #[field(private)]
    view: ClassInstanceRef<A3>,
    #[field(private)]
    scaleX: i32,
    #[field(private)]
    scaleY: i32,
    #[field(private)]
    centerX: i32,
    #[field(private)]
    centerY: i32,
}

#[java_methods]
impl XOWorld {
    const STYPE_FLAT: i32 = 0;
    const STYPE_SMOOTH: i32 = 1;
    const RTYPE_ORIGINAL: i32 = 0;
    const RTYPE_OGL_ORTH: i32 = 1;
    const RTYPE_OGL_PERS: i32 = 2;
    // The results of the load methods, after the C declarations' hi_bool.
    const FAILURE: i32 = 0;
    const SUCCESS: i32 = 1;

    #[method(static_initializer)]
    async fn cl_init(jvm: &Jvm, _: &mut WieJvmContext) -> JvmResult<()> {
        tracing::debug!("m.XO_World::<clinit>()");

        jvm.put_static_field("m/XO_World", "STYPE_FLAT", "I", Self::STYPE_FLAT).await?;
        jvm.put_static_field("m/XO_World", "STYPE_SMOOTH", "I", Self::STYPE_SMOOTH).await?;
        jvm.put_static_field("m/XO_World", "RTYPE_ORIGINAL", "I", Self::RTYPE_ORIGINAL).await?;
        jvm.put_static_field("m/XO_World", "RTYPE_OGL_ORTH", "I", Self::RTYPE_OGL_ORTH).await?;
        jvm.put_static_field("m/XO_World", "RTYPE_OGL_PERS", "I", Self::RTYPE_OGL_PERS).await
    }

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("m.XO_World::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(public, static)]
    async fn sin(_: &Jvm, _: &mut WieJvmContext, angle: i32) -> JvmResult<i32> {
        tracing::debug!("m.XO_World::sin({angle})");

        Ok(Angle(angle).sin().0)
    }

    #[method(public, static)]
    async fn cos(_: &Jvm, _: &mut WieJvmContext, angle: i32) -> JvmResult<i32> {
        tracing::debug!("m.XO_World::cos({angle})");

        Ok(Angle(angle).cos().0)
    }

    #[method(public, static)]
    async fn rot_x(jvm: &Jvm, _: &mut WieJvmContext, angle: i32, matrix: ClassInstanceRef<A3>) -> JvmResult<()> {
        tracing::debug!("m.XO_World::rotX({angle}, {matrix:?})");

        let mut affine = A3::affine(jvm, &matrix).await?;
        affine.set_rotation(DMat3::from_rotation_x(Angle(angle).radians()));
        A3::set_affine(jvm, &matrix, affine).await
    }

    #[method(public, static)]
    async fn rot_y(jvm: &Jvm, _: &mut WieJvmContext, angle: i32, matrix: ClassInstanceRef<A3>) -> JvmResult<()> {
        tracing::debug!("m.XO_World::rotY({angle}, {matrix:?})");

        let mut affine = A3::affine(jvm, &matrix).await?;
        affine.set_rotation(DMat3::from_rotation_y(Angle(angle).radians()));
        A3::set_affine(jvm, &matrix, affine).await
    }

    #[method(public, static)]
    async fn rot_z(jvm: &Jvm, _: &mut WieJvmContext, angle: i32, matrix: ClassInstanceRef<A3>) -> JvmResult<()> {
        tracing::debug!("m.XO_World::rotZ({angle}, {matrix:?})");

        let mut affine = A3::affine(jvm, &matrix).await?;
        affine.set_rotation(DMat3::from_rotation_z(Angle(angle).radians()));
        A3::set_affine(jvm, &matrix, affine).await
    }

    #[method(public, static)]
    async fn rot_v(jvm: &Jvm, _: &mut WieJvmContext, axis: ClassInstanceRef<V3>, angle: i32, matrix: ClassInstanceRef<A3>) -> JvmResult<()> {
        tracing::debug!("m.XO_World::rotV({axis:?}, {angle}, {matrix:?})");

        let axis: FixedVector = cast(V3::vector(jvm, &axis).await?);
        let mut affine = A3::affine(jvm, &matrix).await?;
        affine.set_rotation(DMat3::from_axis_angle(DVec3::from(axis), Angle(angle).radians()));
        A3::set_affine(jvm, &matrix, affine).await
    }

    #[method(public, static)]
    async fn get_view_trans(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        position: ClassInstanceRef<V3>,
        look: ClassInstanceRef<V3>,
        up: ClassInstanceRef<V3>,
        matrix: ClassInstanceRef<A3>,
    ) -> JvmResult<()> {
        tracing::debug!("m.XO_World::getViewTrans({position:?}, {look:?}, {up:?}, {matrix:?})");

        let view = Affine::view(
            V3::vector(jvm, &position).await?,
            V3::vector(jvm, &look).await?,
            V3::vector(jvm, &up).await?,
        );
        A3::set_affine(jvm, &matrix, view).await
    }

    #[method(public, name = "loadMBAC")]
    async fn load_mbac(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, stream: ClassInstanceRef<InputStream>) -> JvmResult<i32> {
        tracing::debug!("m.XO_World::loadMBAC({this:?}, {stream:?})");

        Self::load(jvm, &this, &stream, "mbac", |data| Model::parse(data).is_some()).await
    }

    #[method(public, name = "loadMTRA")]
    async fn load_mtra(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, stream: ClassInstanceRef<InputStream>) -> JvmResult<i32> {
        tracing::debug!("m.XO_World::loadMTRA({this:?}, {stream:?})");

        Self::load(jvm, &this, &stream, "mtra", |data| Animation::parse(data).is_some()).await
    }

    #[method(public, name = "loadBMP")]
    async fn load_bmp(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, stream: ClassInstanceRef<InputStream>) -> JvmResult<i32> {
        tracing::debug!("m.XO_World::loadBMP({this:?}, {stream:?})");

        Self::load(jvm, &this, &stream, "bmp", |data| texture::decode(data).is_some()).await
    }

    #[method(public)]
    async fn share_data(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, source: ClassInstanceRef<XOWorld>) -> JvmResult<()> {
        tracing::debug!("m.XO_World::shareData({this:?}, {source:?})");

        if source.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "source").await);
        }
        for field in ["mbac", "mtra", "bmp"] {
            let data: ClassInstanceRef<Array<i8>> = jvm.get_field(&source, "m/XO_World", field, "[B").await?;
            jvm.put_field(&this, "m/XO_World", field, "[B", data).await?;
        }
        Ok(())
    }

    #[method(public)]
    async fn dispose(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("m.XO_World::dispose({this:?})");

        for field in ["mbac", "mtra", "bmp"] {
            jvm.put_field(&this, "m/XO_World", field, "[B", ClassInstanceRef::<Array<i8>>::new(None))
                .await?;
        }
        Ok(())
    }

    #[method(public)]
    async fn get_max_frame(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, action: i32) -> JvmResult<i32> {
        tracing::debug!("m.XO_World::getMaxFrame({this:?}, {action})");

        let animation = Self::data(jvm, &this, "mtra").await?.and_then(|mtra| Animation::parse(&mtra));
        let action = animation.as_ref().and_then(|animation| animation.action(action));
        Ok(action.map_or(0, |action| action.last_frame.0))
    }

    #[method(public)]
    async fn set_posture(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, action: i32, frame: i32) -> JvmResult<()> {
        tracing::debug!("m.XO_World::setPosture({this:?}, {action}, {frame:#x})");

        jvm.put_field(&this, "m/XO_World", "action", "I", action).await?;
        jvm.put_field(&this, "m/XO_World", "frame", "I", frame).await
    }

    #[allow(clippy::too_many_arguments)]
    #[method(public)]
    async fn set_view(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        view: ClassInstanceRef<A3>,
        scale_x: i32,
        scale_y: i32,
        center_x: i32,
        center_y: i32,
    ) -> JvmResult<()> {
        tracing::debug!("m.XO_World::setView({this:?}, {view:?}, {scale_x}, {scale_y}, {center_x}, {center_y})");

        jvm.put_field(&this, "m/XO_World", "view", "Lm/A3;", view).await?;
        jvm.put_field(&this, "m/XO_World", "scaleX", "I", scale_x).await?;
        jvm.put_field(&this, "m/XO_World", "scaleY", "I", scale_y).await?;
        jvm.put_field(&this, "m/XO_World", "centerX", "I", center_x).await?;
        jvm.put_field(&this, "m/XO_World", "centerY", "I", center_y).await
    }

    #[method(public)]
    async fn set_vram(
        _: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        graphics: ClassInstanceRef<Graphics>,
        world: ClassInstanceRef<XOWorld>,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("m.XO_World::setVram({this:?}, {graphics:?}, {world:?}, {width}, {height})");

        // Sets up the memory the engine draws in; draw(Graphics) draws straight into its argument.
        Ok(())
    }

    #[method(public)]
    async fn draw(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, mut graphics: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("m.XO_World::draw({this:?}, {graphics:?})");

        if graphics.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "graphics").await);
        }
        let Some(model) = Self::data(jvm, &this, "mbac").await?.and_then(|mbac| Model::parse(&mbac)) else {
            return Ok(());
        };
        let animation = Self::data(jvm, &this, "mtra").await?.and_then(|mtra| Animation::parse(&mtra));
        let mut texture = Self::data(jvm, &this, "bmp").await?.and_then(|bmp| texture::decode(&bmp));
        let action = jvm.get_field(&this, "m/XO_World", "action", "I").await?;
        let frame = Frame(jvm.get_field(&this, "m/XO_World", "frame", "I").await?);
        let action = animation.as_ref().and_then(|animation| animation.action(action));
        let posed_model = PosedModel::new(model, action, frame);

        let view: ClassInstanceRef<A3> = jvm.get_field(&this, "m/XO_World", "view", "Lm/A3;").await?;
        let view = A3::affine(jvm, &view).await?.into();
        let projection = Projection::OrthographicScale {
            // Nothing is cut by depth.
            near: i32::MIN,
            far: i32::MAX,
            x: Fixed(jvm.get_field(&this, "m/XO_World", "scaleX", "I").await?),
            y: Fixed(jvm.get_field(&this, "m/XO_World", "scaleY", "I").await?),
        };
        // In pixels of the target, whatever the translation of the Graphics.
        let center_x = jvm.get_field(&this, "m/XO_World", "centerX", "I").await?;
        let center_y = jvm.get_field(&this, "m/XO_World", "centerY", "I").await?;

        let image = Graphics::image(jvm, &mut graphics).await?;
        let clip = Graphics::clip(jvm, &graphics).await?;
        let mut canvas = Image::canvas(jvm, &image).await?;
        let layout = Layout {
            view,
            projection,
            center: IVec2::new(center_x, center_y),
            target_size: IVec2::new(canvas.image().width() as i32, canvas.image().height() as i32),
        };
        // Nothing is lit, so the light terms are unused. Blending is enabled, as in the MascotCapsule v3 Effect3D default.
        let effect = Effect {
            attribute: EnvironmentAttribute::SEMI_TRANSPARENT,
            ambient: Fixed(0),
            light: FixedVector::zeroed(),
            sphere_texture: None,
        };
        let mut polygons = Vec::new();
        scene::submit_figure(&layout, &effect, &posed_model, &[TextureHandle::new(1)], &mut polygons);
        let mut target = Target::new(&mut *canvas, None, false, clip, clip);
        scene::flush(&mut polygons, &mut target, SpecialPrimitiveOrder::Depth, |_| Ok(texture.take()))
            .or_java_exception(jvm, "java/lang/RuntimeException")
            .await
    }

    #[method(public, name = "draw")]
    async fn draw_to_vram(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::warn!("stub m.XO_World::draw({this:?})");

        Ok(())
    }

    #[method(public)]
    async fn clear(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, color: i32) -> JvmResult<()> {
        tracing::warn!("stub m.XO_World::clear({this:?}, {color:#x})");

        Ok(())
    }

    #[method(public)]
    async fn set_clip(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32, width: i32, height: i32) -> JvmResult<()> {
        tracing::warn!("stub m.XO_World::setClip({this:?}, {x}, {y}, {width}, {height})");

        Ok(())
    }

    #[method(public)]
    async fn get_num_action(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::warn!("stub m.XO_World::getNumAction({this:?})");

        Ok(0)
    }

    #[method(public)]
    async fn get_clut(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Array<i8>>> {
        tracing::warn!("stub m.XO_World::getClut({this:?})");

        Ok(ClassInstanceRef::new(None))
    }

    #[method(public)]
    async fn set_shading_type(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, shading_type: i32) -> JvmResult<()> {
        tracing::warn!("stub m.XO_World::setShadingType({this:?}, {shading_type})");

        Ok(())
    }

    #[method(public)]
    async fn set_shading_flag(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, enabled: bool) -> JvmResult<()> {
        tracing::warn!("stub m.XO_World::setShadingFlag({this:?}, {enabled})");

        Ok(())
    }

    #[method(public)]
    async fn set_half_flag(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, enabled: bool) -> JvmResult<()> {
        tracing::warn!("stub m.XO_World::setHalfFlag({this:?}, {enabled})");

        Ok(())
    }

    #[method(public)]
    async fn set_render_type(_: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, render_type: i32) -> JvmResult<()> {
        tracing::warn!("stub m.XO_World::setRenderType({this:?}, {render_type})");

        Ok(())
    }

    #[method(public)]
    async fn set_light(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, light: ClassInstanceRef<Array<i32>>) -> JvmResult<()> {
        let light = Self::elements(jvm, &light).await?;
        tracing::warn!("stub m.XO_World::setLight({this:?}, {light:?})");

        Ok(())
    }

    #[method(public)]
    async fn set_perspective(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        perspective: ClassInstanceRef<Array<i32>>,
    ) -> JvmResult<()> {
        let perspective = Self::elements(jvm, &perspective).await?;
        tracing::warn!("stub m.XO_World::setPerspective({this:?}, {perspective:?})");

        Ok(())
    }

    #[method(public)]
    async fn set_ortho(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, ortho: ClassInstanceRef<Array<i32>>) -> JvmResult<()> {
        let ortho = Self::elements(jvm, &ortho).await?;
        tracing::warn!("stub m.XO_World::setOrtho({this:?}, {ortho:?})");

        Ok(())
    }

    /// Reads `stream` to its end and stores the file in the byte array field `field` if the engine can read it.
    async fn load(
        jvm: &Jvm,
        this: &ClassInstanceRef<Self>,
        stream: &ClassInstanceRef<InputStream>,
        field: &str,
        is_readable: fn(&[u8]) -> bool,
    ) -> JvmResult<i32> {
        if stream.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "stream").await);
        }
        let data = JavaIoInputStream::read_until_end(jvm, stream).await?;
        if !is_readable(&data) {
            return Ok(Self::FAILURE);
        }
        let array = jvm.instantiate_array("B", data.len()).await?;
        jvm.store_array(&array, 0, cast_slice::<u8, i8>(&data).iter().copied()).await?;
        jvm.put_field(this, "m/XO_World", field, "[B", array).await?;
        Ok(Self::SUCCESS)
    }

    /// The file `load` stored in `field`, or None when it holds none.
    async fn data(jvm: &Jvm, this: &ClassInstanceRef<Self>, field: &str) -> JvmResult<Option<Vec<u8>>> {
        let array: ClassInstanceRef<Array<i8>> = jvm.get_field(this, "m/XO_World", field, "[B").await?;
        if array.is_null() {
            return Ok(None);
        }
        let data: Vec<i8> = jvm.load_array(&array, 0, jvm.array_length(&array).await?).await?;
        Ok(Some(cast_vec(data)))
    }

    /// The array's elements, or None for null.
    async fn elements(jvm: &Jvm, array: &ClassInstanceRef<Array<i32>>) -> JvmResult<Option<Vec<i32>>> {
        if array.is_null() {
            return Ok(None);
        }
        Ok(Some(jvm.load_array(array, 0, jvm.array_length(array).await?).await?))
    }
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, vec::Vec};

    use bytemuck::cast_slice;
    use jvm::{Array, ClassInstanceRef};
    use test_utils::run_jvm_test;
    use wie_midp::classes::javax::microedition::lcdui::{Graphics, Image};

    #[test]
    fn draw_draws_the_posed_textured_model_at_the_view_scale_and_centre() {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
            let words = |data: &mut Vec<u8>, values: &[i16]| data.extend(values.iter().flat_map(|value| value.to_le_bytes()));
            // 4 vertices, 1 quad and 1 bone: the quad covers x 0..2 and y -2..2 with texel (0, 0).
            let mut mbac = Vec::from(*b"MB\x03\x00");
            words(&mut mbac, &[4, 0, 1, 1]);
            words(&mut mbac, &[0, -2, 0, 2, -2, 0, 0, 2, 0, 2, 2, 0]);
            words(&mut mbac, &[0, 0, 1, 2, 3, 0, 0, 0, 0]);
            words(&mut mbac, &[4, -1, 4096, 0, 0, 0, 0, 4096, 0, 0, 0, 0, 4096, 0]);
            // 1 action of 1 segment, whose translation keys move the bone by -2 on x from frame 0 to frame 10.
            let mut mtra = Vec::from(*b"MT\x04\x00");
            words(&mut mtra, &[1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            words(&mut mtra, &[10]);
            mtra.push(6);
            words(&mut mtra, &[2, 0, 0, 0, 0, 10, -2, 0, 0, 0, 0]);
            // One texel of palette index 1, which is red.
            let mut bmp = Vec::from(*b"BM");
            words(&mut bmp, &[66, 0, 0, 0, 62, 0]);
            words(&mut bmp, &[40, 0, 1, 0, 1, 0, 1, 8, 0, 0, 4, 0, 0, 0, 0, 0, 2, 0, 0, 0]);
            words(&mut bmp, &[0, 0, 0, 0xff, 1, 0]);

            let world = jvm.new_class("m/XO_World", "()V", ()).await?;
            for (method, file) in [("loadMBAC", mbac), ("loadMTRA", mtra), ("loadBMP", bmp)] {
                let array = jvm.instantiate_array("B", file.len()).await?;
                jvm.store_array(&array, 0, cast_slice::<u8, i8>(&file).iter().copied()).await?;
                let stream = jvm.new_class("java/io/ByteArrayInputStream", "([B)V", (array,)).await?;
                let loaded: i32 = jvm
                    .invoke_virtual(&world, "m/XO_World", method, "(Ljava/io/InputStream;)I", (stream,))
                    .await?;
                assert_eq!(loaded, 1, "{method}");
            }
            let last_frame: i32 = jvm.invoke_virtual(&world, "m/XO_World", "getMaxFrame", "(I)I", (0,)).await?;
            assert_eq!(last_frame, 10 << 16);
            let _: () = jvm.invoke_virtual(&world, "m/XO_World", "setPosture", "(II)V", (0, last_frame)).await?;
            let view = jvm.new_class("m/A3", "()V", ()).await?;
            let _: () = jvm.invoke_virtual(&view, "m/A3", "ident", "()V", ()).await?;
            // 2 pixels per unit, the origin in the middle of the 8x8 image.
            let _: () = jvm
                .invoke_virtual(&world, "m/XO_World", "setView", "(Lm/A3;IIII)V", (view, 8192, 8192, 4, 4))
                .await?;

            let image: ClassInstanceRef<Image> = jvm
                .invoke_static(
                    "javax/microedition/lcdui/Image",
                    "createImage",
                    "(II)Ljavax/microedition/lcdui/Image;",
                    (8, 8),
                )
                .await?;
            let graphics: ClassInstanceRef<Graphics> = jvm
                .invoke_virtual(
                    &image,
                    "javax/microedition/lcdui/Image",
                    "getGraphics",
                    "()Ljavax/microedition/lcdui/Graphics;",
                    (),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&world, "m/XO_World", "draw", "(Ljavax/microedition/lcdui/Graphics;)V", (graphics,))
                .await?;

            let pixels: ClassInstanceRef<Array<i32>> = jvm.instantiate_array("I", 8).await?.into();
            let _: () = jvm
                .invoke_virtual(
                    &image,
                    "javax/microedition/lcdui/Image",
                    "getRGB",
                    "([IIIIIII)V",
                    (pixels.clone(), 0, 8, 0, 4, 8, 1),
                )
                .await?;
            let row: Vec<i32> = jvm.load_array(&pixels, 0, 8).await?;
            let (red, white) = (0xffff0000u32 as i32, 0xffffffffu32 as i32);
            assert_eq!(row, [red, red, red, red, white, white, white, white]);
            Ok(())
        })
        .unwrap();
    }
}
