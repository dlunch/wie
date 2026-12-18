use alloc::vec::Vec;

use bytemuck::{cast_slice, pod_collect_to_vec};
use glam::{IVec2, IVec3};
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::render::target::Target;
use wie_jvm_support::{WieJvmContext, WieResultExt};
use wie_micro3d::{
    fixed::Fixed,
    primitive::Command,
    scene::{self, Effect, EnvironmentAttribute, Layout, Polygon, Primitives, SpecialPrimitiveOrder, TextureHandle},
};
use wie_midp::classes::javax::microedition::lcdui::{Graphics, Image};

use crate::classes::com::mascotcapsule::micro3d::v3::{Effect3D, Figure, FigureLayout, Texture};

// class com.mascotcapsule.micro3d.v3.Graphics3D
#[java_class(name = "com/mascotcapsule/micro3d/v3/Graphics3D", public)]
pub struct Graphics3D {
    #[field(private)]
    graphics: ClassInstanceRef<Graphics>,
    // Polygons registered since the last flush, as the bytes of `Polygon`s; null when empty.
    #[field(private)]
    queue: ClassInstanceRef<Array<i8>>,
    // Textures of the queued polygons: handle n is element n - 1; null when empty.
    #[field(private)]
    textures: ClassInstanceRef<Array<Texture>>,
}

#[java_methods]
impl Graphics3D {
    const MAX_PRIMITIVES: i32 = 255;
    // Command list words (Graphics3D COMMAND_*): the command is in the top byte, and some take an operand in the
    // others. Primitive command words are positive.
    const COMMAND_LIST_VERSION_1_0: u32 = 0xfe00_0001;
    const COMMAND_MASK: u32 = 0xff00_0000;
    const COMMAND_END: u32 = 0x8000_0000;
    const COMMAND_NOP: u32 = 0x8100_0000;
    const COMMAND_FLUSH: u32 = 0x8200_0000;
    const COMMAND_ATTRIBUTE: u32 = 0x8300_0000;
    const COMMAND_CLIP: u32 = 0x8400_0000;
    const COMMAND_CENTER: u32 = 0x8500_0000;
    const COMMAND_TEXTURE_INDEX: u32 = 0x8600_0000;
    const COMMAND_AFFINE_INDEX: u32 = 0x8700_0000;
    const COMMAND_PARALLEL_SCALE: u32 = 0x9000_0000;
    const COMMAND_PARALLEL_SIZE: u32 = 0x9100_0000;
    const COMMAND_PERSPECTIVE_FOV: u32 = 0x9200_0000;
    const COMMAND_PERSPECTIVE_WH: u32 = 0x9300_0000;
    const COMMAND_AMBIENT_LIGHT: u32 = 0xa000_0000;
    const COMMAND_DIRECTION_LIGHT: u32 = 0xa100_0000;
    const COMMAND_THRESHOLD: u32 = 0xaf00_0000;

    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Graphics3D::<init>({this:?})");

        jvm.invoke_special(&this, "java/lang/Object", "<init>", "()V", ()).await
    }

    #[method(public, final)]
    async fn bind(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, graphics: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Graphics3D::bind({this:?}, {graphics:?})");

        if graphics.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "graphics").await);
        }
        let bound: ClassInstanceRef<Graphics> = jvm
            .get_field(
                &this,
                "com/mascotcapsule/micro3d/v3/Graphics3D",
                "graphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        if !bound.is_null() {
            return Err(jvm.exception("java/lang/IllegalStateException", "target already bound").await);
        }
        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/Graphics3D",
            "graphics",
            "Ljavax/microedition/lcdui/Graphics;",
            graphics,
        )
        .await
    }

    #[method(public, final)]
    async fn release(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, graphics: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Graphics3D::release({this:?}, {graphics:?})");

        if graphics.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "graphics").await);
        }
        let bound: ClassInstanceRef<Graphics> = jvm
            .get_field(
                &this,
                "com/mascotcapsule/micro3d/v3/Graphics3D",
                "graphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        if bound.is_null() || bound.identity() != graphics.identity() {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "graphics not bound").await);
        }
        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/Graphics3D",
            "graphics",
            "Ljavax/microedition/lcdui/Graphics;",
            ClassInstanceRef::<Graphics>::new(None),
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    #[method(public, final)]
    async fn render_primitives(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        texture: ClassInstanceRef<Texture>,
        x: i32,
        y: i32,
        layout: ClassInstanceRef<FigureLayout>,
        effect: ClassInstanceRef<Effect3D>,
        command: i32,
        num_primitives: i32,
        vertex_coords: ClassInstanceRef<Array<i32>>,
        normals: ClassInstanceRef<Array<i32>>,
        texture_coords: ClassInstanceRef<Array<i32>>,
        colors: ClassInstanceRef<Array<i32>>,
    ) -> JvmResult<()> {
        tracing::debug!(
            "com.mascotcapsule.micro3d.v3.Graphics3D::renderPrimitives({this:?}, {texture:?}, {x}, {y}, {layout:?}, {effect:?}, {command:#x}, \
             {num_primitives}, {vertex_coords:?}, {normals:?}, {texture_coords:?}, {colors:?})"
        );

        let arrays = [vertex_coords, normals, texture_coords, colors];
        if layout.is_null() || effect.is_null() || arrays.iter().any(|array| array.is_null()) {
            return Err(jvm.exception("java/lang/NullPointerException", "argument").await);
        }
        if command < 0 || !(1..=Self::MAX_PRIMITIVES).contains(&num_primitives) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "command").await);
        }
        let graphics = Self::bound_graphics(jvm, &this).await?;
        let Some(mut command) = Command::decode(command as u32) else {
            return Ok(());
        };
        // The count is a separate argument here; drawCommandList's command words carry it.
        command.count = num_primitives as usize;

        let mut contents: [Vec<i32>; 4] = Default::default();
        for ((content, array), length) in contents.iter_mut().zip(&arrays).zip(command.array_lengths()) {
            *content = jvm.load_array(array, 0, length).await?;
        }
        let layout = Self::target_layout(jvm, graphics, &layout, x, y).await?;
        let effect = Self::effect(jvm, &this, &effect).await?;
        let primitives = Primitives::new(command, &contents, Self::texture_handle(jvm, &this, texture).await?);
        let mut polygons = Self::queued(jvm, &this).await?;
        scene::submit_primitives(&layout, &effect, &primitives, &mut polygons);
        Self::set_queue(jvm, &this, &polygons).await
    }

    #[allow(clippy::too_many_arguments)]
    #[method(public, final)]
    async fn render_figure(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        figure: ClassInstanceRef<Figure>,
        x: i32,
        y: i32,
        layout: ClassInstanceRef<FigureLayout>,
        effect: ClassInstanceRef<Effect3D>,
    ) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Graphics3D::renderFigure({this:?}, {figure:?}, {x}, {y}, {layout:?}, {effect:?})");

        if figure.is_null() || layout.is_null() || effect.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "argument").await);
        }
        let graphics = Self::bound_graphics(jvm, &this).await?;
        // A disposed figure draws nothing (Figure.dispose).
        let Some((model, posture)) = Figure::posed_model(jvm, &figure).await? else {
            return Ok(());
        };
        let texture = jvm
            .invoke_virtual(
                &figure,
                "com/mascotcapsule/micro3d/v3/Figure",
                "getTexture",
                "()Lcom/mascotcapsule/micro3d/v3/Texture;",
                (),
            )
            .await?;
        let layout = Self::target_layout(jvm, graphics, &layout, x, y).await?;
        let effect = Self::effect(jvm, &this, &effect).await?;
        let scene_figure = scene::Figure {
            model: &model,
            posture: &posture,
            texture: Self::texture_handle(jvm, &this, texture).await?,
        };
        let mut polygons = Self::queued(jvm, &this).await?;
        scene::submit_figure(&layout, &effect, &scene_figure, &mut polygons);
        Self::set_queue(jvm, &this, &polygons).await
    }

    #[allow(clippy::too_many_arguments)]
    #[method(public, final)]
    async fn draw_figure(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        figure: ClassInstanceRef<Figure>,
        x: i32,
        y: i32,
        layout: ClassInstanceRef<FigureLayout>,
        effect: ClassInstanceRef<Effect3D>,
    ) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Graphics3D::drawFigure({this:?}, {figure:?}, {x}, {y}, {layout:?}, {effect:?})");

        // Unlike renderFigure, drawFigure renders at once (Graphics3D.renderFigure); items registered before it are
        // rendered with it.
        let _: () = jvm
            .invoke_virtual(
                &this,
                "com/mascotcapsule/micro3d/v3/Graphics3D",
                "renderFigure",
                "(Lcom/mascotcapsule/micro3d/v3/Figure;IILcom/mascotcapsule/micro3d/v3/FigureLayout;Lcom/mascotcapsule/micro3d/v3/Effect3D;)V",
                (figure, x, y, layout, effect),
            )
            .await?;
        jvm.invoke_virtual(&this, "com/mascotcapsule/micro3d/v3/Graphics3D", "flush", "()V", ())
            .await
    }

    #[allow(clippy::too_many_arguments)]
    #[method(public, final)]
    async fn draw_command_list(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        texture: ClassInstanceRef<Texture>,
        x: i32,
        y: i32,
        layout: ClassInstanceRef<FigureLayout>,
        effect: ClassInstanceRef<Effect3D>,
        command_list: ClassInstanceRef<Array<i32>>,
    ) -> JvmResult<()> {
        tracing::debug!(
            "com.mascotcapsule.micro3d.v3.Graphics3D::drawCommandList({this:?}, {texture:?}, {x}, {y}, {layout:?}, {effect:?}, {command_list:?})"
        );

        if layout.is_null() || effect.is_null() || command_list.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "argument").await);
        }
        let graphics = Self::bound_graphics(jvm, &this).await?;
        let words: Vec<i32> = jvm.load_array(&command_list, 0, jvm.array_length(&command_list).await?).await?;
        let Some((&version, mut rest)) = words.split_first() else {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "version").await);
        };
        if version as u32 != Self::COMMAND_LIST_VERSION_1_0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "version").await);
        }

        // The commands replace the setters of the layout and the light (Graphics3D.drawCommandList); they act on
        // copies, so the objects passed in keep their state.
        let layout: ClassInstanceRef<FigureLayout> = jvm.shallow_clone(&layout)?.into();
        let mut scene_effect = Self::effect(jvm, &this, &effect).await?;
        let mut polygons = Self::queued(jvm, &this).await?;
        // The end of the array also ends the list: a title's lists have no COMMAND_END.
        while let Some((&word, tail)) = rest.split_first() {
            let word = word as u32;
            let (primitive, operand_count) = match word & Self::COMMAND_MASK {
                Self::COMMAND_END | Self::COMMAND_FLUSH | Self::COMMAND_ATTRIBUTE | Self::COMMAND_TEXTURE_INDEX | Self::COMMAND_AFFINE_INDEX => {
                    (None, 0)
                }
                Self::COMMAND_NOP => (None, (word & !Self::COMMAND_MASK) as usize),
                Self::COMMAND_AMBIENT_LIGHT => (None, 1),
                Self::COMMAND_CENTER | Self::COMMAND_PARALLEL_SCALE | Self::COMMAND_PARALLEL_SIZE => (None, 2),
                Self::COMMAND_PERSPECTIVE_FOV | Self::COMMAND_THRESHOLD => (None, 3),
                Self::COMMAND_CLIP | Self::COMMAND_PERSPECTIVE_WH | Self::COMMAND_DIRECTION_LIGHT => (None, 4),
                _ if (word as i32) > 0 => match Command::decode(word) {
                    Some(command) => {
                        let length = command.array_lengths().iter().sum();
                        (Some(command), length)
                    }
                    None => return Err(jvm.exception("java/lang/IllegalArgumentException", "primitive command").await),
                },
                _ => return Err(jvm.exception("java/lang/IllegalArgumentException", "command").await),
            };
            let Some((operands, tail)) = tail.split_at_checked(operand_count) else {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "command list too short").await);
            };
            rest = tail;

            if let Some(command) = primitive {
                let mut arrays: [Vec<i32>; 4] = Default::default();
                let mut data = operands;
                for (array, length) in arrays.iter_mut().zip(command.array_lengths()) {
                    let (head, tail) = data.split_at(length);
                    *array = head.to_vec();
                    data = tail;
                }
                let scene_layout = Self::target_layout(jvm, graphics.clone(), &layout, x, y).await?;
                let primitives = Primitives::new(command, &arrays, Self::texture_handle(jvm, &this, texture.clone()).await?);
                scene::submit_primitives(&scene_layout, &scene_effect, &primitives, &mut polygons);
                continue;
            }
            match word & Self::COMMAND_MASK {
                Self::COMMAND_END => break,
                Self::COMMAND_FLUSH => {
                    Self::set_queue(jvm, &this, &polygons).await?;
                    let _: () = jvm
                        .invoke_virtual(&this, "com/mascotcapsule/micro3d/v3/Graphics3D", "flush", "()V", ())
                        .await?;
                    polygons.clear();
                    // The flush released the queue's texture handles.
                    scene_effect.sphere_texture = Self::effect(jvm, &this, &effect).await?.sphere_texture;
                }
                Self::COMMAND_ATTRIBUTE => {
                    scene_effect.attribute = EnvironmentAttribute::from_bits_truncate((word & !Self::COMMAND_MASK) as i32);
                }
                // The only texture and transform are index 0.
                Self::COMMAND_TEXTURE_INDEX | Self::COMMAND_AFFINE_INDEX if word & !Self::COMMAND_MASK != 0 => {
                    return Err(jvm.exception("java/lang/IllegalArgumentException", "index").await);
                }
                Self::COMMAND_CENTER => {
                    let _: () = jvm
                        .invoke_virtual(
                            &layout,
                            "com/mascotcapsule/micro3d/v3/FigureLayout",
                            "setCenter",
                            "(II)V",
                            (operands[0], operands[1]),
                        )
                        .await?;
                }
                Self::COMMAND_PARALLEL_SCALE => {
                    let _: () = jvm
                        .invoke_virtual(
                            &layout,
                            "com/mascotcapsule/micro3d/v3/FigureLayout",
                            "setScale",
                            "(II)V",
                            (operands[0], operands[1]),
                        )
                        .await?;
                }
                Self::COMMAND_PARALLEL_SIZE => {
                    let _: () = jvm
                        .invoke_virtual(
                            &layout,
                            "com/mascotcapsule/micro3d/v3/FigureLayout",
                            "setParallelSize",
                            "(II)V",
                            (operands[0], operands[1]),
                        )
                        .await?;
                }
                Self::COMMAND_PERSPECTIVE_FOV => {
                    let _: () = jvm
                        .invoke_virtual(
                            &layout,
                            "com/mascotcapsule/micro3d/v3/FigureLayout",
                            "setPerspective",
                            "(III)V",
                            (operands[0], operands[1], operands[2]),
                        )
                        .await?;
                }
                Self::COMMAND_PERSPECTIVE_WH => {
                    let _: () = jvm
                        .invoke_virtual(
                            &layout,
                            "com/mascotcapsule/micro3d/v3/FigureLayout",
                            "setPerspective",
                            "(IIII)V",
                            (operands[0], operands[1], operands[2], operands[3]),
                        )
                        .await?;
                }
                Self::COMMAND_AMBIENT_LIGHT => scene_effect.ambient = Fixed(operands[0]),
                Self::COMMAND_DIRECTION_LIGHT => {
                    scene_effect.light = Effect::light_vector(IVec3::new(operands[0], operands[1], operands[2]), Fixed(operands[3]));
                }
                // NOP skips its operands. Toon shading and the clip of COMMAND_CLIP are not drawn.
                _ => {}
            }
        }
        Self::set_queue(jvm, &this, &polygons).await
    }

    #[method(public, final)]
    async fn flush(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Graphics3D::flush({this:?})");

        let mut graphics = Self::bound_graphics(jvm, &this).await?;
        let mut polygons = Self::queued(jvm, &this).await?;
        let textures = Self::queued_textures(jvm, &this).await?;
        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/Graphics3D",
            "queue",
            "[B",
            ClassInstanceRef::<Array<i8>>::new(None),
        )
        .await?;
        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/Graphics3D",
            "textures",
            "[Lcom/mascotcapsule/micro3d/v3/Texture;",
            ClassInstanceRef::<Array<Texture>>::new(None),
        )
        .await?;
        let mut images = Vec::with_capacity(textures.len());
        for texture in &textures {
            images.push(Texture::texture(jvm, texture).await?);
        }

        let image = Graphics::image(jvm, &mut graphics).await?;
        let clip = Graphics::clip(jvm, &graphics).await?;
        let mut canvas = Image::canvas(jvm, &image).await?;
        let mut target = Target::new(&mut *canvas, None, false, clip, clip);
        // Points, lines and point sprites go on top of everything else (programming manual §4.4.2).
        scene::flush(&mut polygons, &mut target, SpecialPrimitiveOrder::OnTop, |handle| {
            Ok(images[handle.get() as usize - 1].take())
        })
        .or_java_exception(jvm, "java/lang/RuntimeException")
        .await
    }

    /// The layout for the bound image, with the layout's centre moved by the rendering position and the Graphics
    /// translation.
    async fn target_layout(
        jvm: &Jvm,
        mut graphics: ClassInstanceRef<Graphics>,
        layout: &ClassInstanceRef<FigureLayout>,
        x: i32,
        y: i32,
    ) -> JvmResult<Layout> {
        let image = Graphics::image(jvm, &mut graphics).await?;
        let width: i32 = jvm
            .invoke_virtual(&image, "javax/microedition/lcdui/Image", "getWidth", "()I", ())
            .await?;
        let height: i32 = jvm
            .invoke_virtual(&image, "javax/microedition/lcdui/Image", "getHeight", "()I", ())
            .await?;
        let translate_x: i32 = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "getTranslateX", "()I", ())
            .await?;
        let translate_y: i32 = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "getTranslateY", "()I", ())
            .await?;
        // The javadoc calls x and y the rendering position; they are taken as an offset of the layout's centre.
        FigureLayout::layout(jvm, layout, IVec2::new(width, height), IVec2::new(x + translate_x, y + translate_y)).await
    }

    /// The effect of `effect`, with the queue's handle of its sphere texture.
    async fn effect(jvm: &Jvm, this: &ClassInstanceRef<Self>, effect: &ClassInstanceRef<Effect3D>) -> JvmResult<Effect> {
        let sphere_texture = jvm
            .invoke_virtual(
                effect,
                "com/mascotcapsule/micro3d/v3/Effect3D",
                "getSphereTexture",
                "()Lcom/mascotcapsule/micro3d/v3/Texture;",
                (),
            )
            .await?;
        Ok(Effect {
            sphere_texture: Self::texture_handle(jvm, this, sphere_texture).await?,
            ..Effect3D::effect(jvm, effect).await?
        })
    }

    /// The queue's handle of `texture`, adding it to the `textures` field if it is not there yet.
    async fn texture_handle(jvm: &Jvm, this: &ClassInstanceRef<Self>, texture: ClassInstanceRef<Texture>) -> JvmResult<Option<TextureHandle>> {
        if texture.is_null() {
            return Ok(None);
        }
        let mut textures = Self::queued_textures(jvm, this).await?;
        if let Some(index) = textures.iter().position(|queued| queued.identity() == texture.identity()) {
            return Ok(TextureHandle::new(index as u32 + 1));
        }
        textures.push(texture);
        let handle = TextureHandle::new(textures.len() as u32);
        let array = jvm.instantiate_array("Lcom/mascotcapsule/micro3d/v3/Texture;", textures.len()).await?;
        jvm.store_array(&array, 0, textures).await?;
        jvm.put_field(
            this,
            "com/mascotcapsule/micro3d/v3/Graphics3D",
            "textures",
            "[Lcom/mascotcapsule/micro3d/v3/Texture;",
            array,
        )
        .await?;
        Ok(handle)
    }

    async fn bound_graphics(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Graphics>> {
        let graphics: ClassInstanceRef<Graphics> = jvm
            .get_field(
                this,
                "com/mascotcapsule/micro3d/v3/Graphics3D",
                "graphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        if graphics.is_null() {
            return Err(jvm.exception("java/lang/IllegalStateException", "no target bound").await);
        }
        Ok(graphics)
    }

    async fn queued(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Vec<Polygon>> {
        let queue = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Graphics3D", "queue", "[B").await?;
        Ok(super::bytes(jvm, &queue).await?.map_or(Vec::new(), |bytes| pod_collect_to_vec(&bytes)))
    }

    async fn set_queue(jvm: &Jvm, this: &ClassInstanceRef<Self>, polygons: &[Polygon]) -> JvmResult<()> {
        let queue = super::byte_array(jvm, cast_slice(polygons)).await?;
        jvm.put_field(this, "com/mascotcapsule/micro3d/v3/Graphics3D", "queue", "[B", queue).await
    }

    async fn queued_textures(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<Vec<ClassInstanceRef<Texture>>> {
        let textures: ClassInstanceRef<Array<Texture>> = jvm
            .get_field(
                this,
                "com/mascotcapsule/micro3d/v3/Graphics3D",
                "textures",
                "[Lcom/mascotcapsule/micro3d/v3/Texture;",
            )
            .await?;
        if textures.is_null() {
            return Ok(Vec::new());
        }
        jvm.load_array(&textures, 0, jvm.array_length(&textures).await?).await
    }
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, sync::Arc, vec, vec::Vec};

    use jvm::{Array, ClassInstance, ClassInstanceRef, JavaValue, Jvm, Result as JvmResult, runtime::JavaLangString};
    use test_utils::{TestPlatform, run_jvm_test, run_jvm_test_with_system};
    use wie_jvm_support::{JvmSupport, RustJavaJvmImplementation};
    use wie_midp::classes::javax::microedition::lcdui::{Graphics, Image};

    async fn row(jvm: &Jvm, image: &ClassInstanceRef<Image>) -> JvmResult<Vec<i32>> {
        let pixels: ClassInstanceRef<Array<i32>> = jvm.instantiate_array("I", 8).await?.into();
        let _: () = jvm
            .invoke_virtual(
                image,
                "javax/microedition/lcdui/Image",
                "getRGB",
                "([IIIIIII)V",
                (pixels.clone(), 0, 8, 0, 4, 8, 1),
            )
            .await?;
        jvm.load_array(&pixels, 0, 8).await
    }

    // A layout for an 8x8 target with its centre in the middle and a camera 100 units behind the origin, looking along
    // +z with y down. Its 90° field of view puts x = 100 at distance 100 on the right edge.
    async fn camera_layout(jvm: &Jvm) -> JvmResult<Arc<dyn ClassInstance>> {
        let trans = jvm.new_class("com/mascotcapsule/micro3d/v3/AffineTrans", "()V", ()).await?;
        let pos = jvm.new_class("com/mascotcapsule/micro3d/v3/Vector3D", "(III)V", (0, 0, -100)).await?;
        let look = jvm.new_class("com/mascotcapsule/micro3d/v3/Vector3D", "(III)V", (0, 0, 4096)).await?;
        let up = jvm.new_class("com/mascotcapsule/micro3d/v3/Vector3D", "(III)V", (0, -4096, 0)).await?;
        let _: () = jvm
            .invoke_virtual(
                &trans,
                "com/mascotcapsule/micro3d/v3/AffineTrans",
                "lookAt",
                "(Lcom/mascotcapsule/micro3d/v3/Vector3D;Lcom/mascotcapsule/micro3d/v3/Vector3D;Lcom/mascotcapsule/micro3d/v3/Vector3D;)V",
                (pos, look, up),
            )
            .await?;
        let layout = jvm.new_class("com/mascotcapsule/micro3d/v3/FigureLayout", "()V", ()).await?;
        let _: () = jvm
            .invoke_virtual(
                &layout,
                "com/mascotcapsule/micro3d/v3/FigureLayout",
                "setAffineTrans",
                "(Lcom/mascotcapsule/micro3d/v3/AffineTrans;)V",
                (trans,),
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(
                &layout,
                "com/mascotcapsule/micro3d/v3/FigureLayout",
                "setPerspective",
                "(III)V",
                (1, 1000, 1024),
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(&layout, "com/mascotcapsule/micro3d/v3/FigureLayout", "setCenter", "(II)V", (4, 4))
            .await?;
        Ok(layout)
    }

    #[test]
    fn render_primitives_draws_through_the_layout_camera_at_flush() {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static("javax/microedition/lcdui/Image", "createImage", "(II)Ljavax/microedition/lcdui/Image;", (8, 8))
                .await?;
            let graphics: ClassInstanceRef<Graphics> = jvm
                .invoke_virtual(&image, "javax/microedition/lcdui/Image", "getGraphics", "()Ljavax/microedition/lcdui/Graphics;", ())
                .await?;
            let layout = camera_layout(&jvm).await?;
            let effect = jvm.new_class("com/mascotcapsule/micro3d/v3/Effect3D", "()V", ()).await?;
            let graphics_3d = jvm.new_class("com/mascotcapsule/micro3d/v3/Graphics3D", "()V", ()).await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics_3d,
                    "com/mascotcapsule/micro3d/v3/Graphics3D",
                    "bind",
                    "(Ljavax/microedition/lcdui/Graphics;)V",
                    (graphics.clone(),),
                )
                .await?;

            // One red quad right of the centre: PRIMITVE_QUADS | PDATA_COLOR_PER_FACE.
            let coords = jvm.instantiate_array("I", 12).await?;
            jvm.store_array(&coords, 0, [0, -50, 0, 100, -50, 0, 100, 50, 0, 0, 50, 0]).await?;
            let colors = jvm.instantiate_array("I", 1).await?;
            jvm.store_array(&colors, 0, [0xff0000]).await?;
            let unused = jvm.instantiate_array("I", 0).await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics_3d,
                    "com/mascotcapsule/micro3d/v3/Graphics3D",
                    "renderPrimitives",
                    "(Lcom/mascotcapsule/micro3d/v3/Texture;IILcom/mascotcapsule/micro3d/v3/FigureLayout;Lcom/mascotcapsule/micro3d/v3/Effect3D;II[I[I[I[I)V",
                    [
                        JavaValue::Object(None),
                        0.into(),
                        0.into(),
                        layout.into(),
                        effect.into(),
                        0x0400_0800.into(),
                        1.into(),
                        coords.into(),
                        unused.clone().into(),
                        unused.into(),
                        colors.into(),
                    ],
                )
                .await?;
            let white = 0xffffffffu32 as i32;
            assert_eq!(row(&jvm, &image).await?, vec![white; 8]);

            let _: () = jvm.invoke_virtual(&graphics_3d, "com/mascotcapsule/micro3d/v3/Graphics3D", "flush", "()V", ()).await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics_3d,
                    "com/mascotcapsule/micro3d/v3/Graphics3D",
                    "release",
                    "(Ljavax/microedition/lcdui/Graphics;)V",
                    (graphics,),
                )
                .await?;
            let red = 0xffff0000u32 as i32;
            assert_eq!(row(&jvm, &image).await?, [white, white, white, white, red, red, red, red]);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn draw_command_list_runs_state_commands_primitives_and_flush() {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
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
            let layout = camera_layout(&jvm).await?;
            let effect = jvm.new_class("com/mascotcapsule/micro3d/v3/Effect3D", "()V", ()).await?;
            let graphics_3d = jvm.new_class("com/mascotcapsule/micro3d/v3/Graphics3D", "()V", ()).await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics_3d,
                    "com/mascotcapsule/micro3d/v3/Graphics3D",
                    "bind",
                    "(Ljavax/microedition/lcdui/Graphics;)V",
                    (graphics.clone(),),
                )
                .await?;

            // COMMAND_LIST_VERSION_1_0; COMMAND_CENTER moving the centre to the left edge; a red quad right of the
            // centre (PRIMITVE_QUADS | PDATA_COLOR_PER_FACE | 1 << 16) with its coordinates and colour;
            // COMMAND_FLUSH; COMMAND_END.
            let commands = [0xfe00_0001u32 as i32, 0x8500_0000u32 as i32, 0, 4, 0x0401_0800]
                .into_iter()
                .chain([0, -50, 0, 100, -50, 0, 100, 50, 0, 0, 50, 0, 0xff0000])
                .chain([0x8200_0000u32 as i32, 0x8000_0000u32 as i32])
                .collect::<Vec<_>>();
            let descriptor =
                "(Lcom/mascotcapsule/micro3d/v3/Texture;IILcom/mascotcapsule/micro3d/v3/FigureLayout;Lcom/mascotcapsule/micro3d/v3/Effect3D;[I)V";
            let draw = async |commands: &[i32]| -> JvmResult<()> {
                let list = jvm.instantiate_array("I", commands.len()).await?;
                jvm.store_array(&list, 0, commands.iter().copied()).await?;
                jvm.invoke_virtual(
                    &graphics_3d,
                    "com/mascotcapsule/micro3d/v3/Graphics3D",
                    "drawCommandList",
                    descriptor,
                    [
                        JavaValue::Object(None),
                        0.into(),
                        0.into(),
                        layout.clone().into(),
                        effect.clone().into(),
                        list.into(),
                    ],
                )
                .await
            };
            draw(&commands).await?;
            let (white, red) = (0xffffffffu32 as i32, 0xffff0000u32 as i32);
            assert_eq!(row(&jvm, &image).await?, [red, red, red, red, white, white, white, white]);

            // A list without the version word.
            assert!(draw(&commands[1..]).await.is_err());
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn parallel_and_near_plane_projections_map_view_units_to_pixels() {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
            let (white, red) = (0xffffffffu32 as i32, 0xffff0000u32 as i32);
            let right_half = [white, white, white, white, red, red, red, red];
            // Each projection puts the quad of x 0..100 at distance 100 on the right half of the row, as the camera
            // layout's 90° field of view does; a zero-sized area keeps that field of view. 4096 is one pixel per view
            // unit for both the scale and the near-plane size.
            for (name, descriptor, args, expected) in [
                ("setPerspective", "(IIII)V", vec![1.into(), 1000.into(), 8192.into(), 8192.into()], right_half),
                ("setParallelSize", "(II)V", vec![200.into(), 200.into()], right_half),
                ("setScale", "(II)V", vec![164.into(), 164.into()], right_half),
                ("setParallelSize", "(II)V", vec![0.into(), 0.into()], right_half),
            ] {
                let image: ClassInstanceRef<Image> = jvm
                    .invoke_static("javax/microedition/lcdui/Image", "createImage", "(II)Ljavax/microedition/lcdui/Image;", (8, 8))
                    .await?;
                let graphics: ClassInstanceRef<Graphics> = jvm
                    .invoke_virtual(&image, "javax/microedition/lcdui/Image", "getGraphics", "()Ljavax/microedition/lcdui/Graphics;", ())
                    .await?;
                let layout = camera_layout(&jvm).await?;
                let _: () = jvm
                    .invoke_virtual(&layout, "com/mascotcapsule/micro3d/v3/FigureLayout", name, descriptor, args)
                    .await?;
                let effect = jvm.new_class("com/mascotcapsule/micro3d/v3/Effect3D", "()V", ()).await?;
                let graphics_3d = jvm.new_class("com/mascotcapsule/micro3d/v3/Graphics3D", "()V", ()).await?;
                let _: () = jvm
                    .invoke_virtual(
                        &graphics_3d,
                        "com/mascotcapsule/micro3d/v3/Graphics3D",
                        "bind",
                        "(Ljavax/microedition/lcdui/Graphics;)V",
                        (graphics.clone(),),
                    )
                    .await?;
                let coords = jvm.instantiate_array("I", 12).await?;
                jvm.store_array(&coords, 0, [0, -50, 0, 100, -50, 0, 100, 50, 0, 0, 50, 0]).await?;
                let colors = jvm.instantiate_array("I", 1).await?;
                jvm.store_array(&colors, 0, [0xff0000]).await?;
                let unused = jvm.instantiate_array("I", 0).await?;
                let _: () = jvm
                    .invoke_virtual(
                        &graphics_3d,
                        "com/mascotcapsule/micro3d/v3/Graphics3D",
                        "renderPrimitives",
                        "(Lcom/mascotcapsule/micro3d/v3/Texture;IILcom/mascotcapsule/micro3d/v3/FigureLayout;Lcom/mascotcapsule/micro3d/v3/Effect3D;II[I[I[I[I)V",
                        [
                            JavaValue::Object(None),
                            0.into(),
                            0.into(),
                            layout.into(),
                            effect.into(),
                            0x0400_0800.into(),
                            1.into(),
                            coords.into(),
                            unused.clone().into(),
                            unused.into(),
                            colors.into(),
                        ],
                    )
                    .await?;
                let _: () = jvm.invoke_virtual(&graphics_3d, "com/mascotcapsule/micro3d/v3/Graphics3D", "flush", "()V", ()).await?;
                let _: () = jvm
                    .invoke_virtual(
                        &graphics_3d,
                        "com/mascotcapsule/micro3d/v3/Graphics3D",
                        "release",
                        "(Ljavax/microedition/lcdui/Graphics;)V",
                        (graphics,),
                    )
                    .await?;
                assert_eq!(row(&jvm, &image).await?, expected, "{name}{descriptor}");
            }
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn render_figure_draws_the_posed_lit_textured_model_at_flush() {
        run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |_, system| async move {
            // quad.mbac: one lit, double-sided quad textured with texel (0, 0), covering x 0..100 and y -50..50 on one
            // bone. shift.mtra: one action moving that bone by -100 on x. red.bmp: a single red texel.
            system.filesystem().add_virtual(
                "micro3d.jar",
                include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/micro3d.jar")).to_vec(),
            );
            let jvm = JvmSupport::new_jvm(
                &system,
                Some("micro3d.jar"),
                Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]),
                &[],
                RustJavaJvmImplementation,
            )
            .await
            .unwrap();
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

            let name = JavaLangString::from_rust_string(&jvm, "/quad.mbac").await?;
            let figure = jvm
                .new_class("com/mascotcapsule/micro3d/v3/Figure", "(Ljava/lang/String;)V", (name,))
                .await?;
            let name = JavaLangString::from_rust_string(&jvm, "/red.bmp").await?;
            let texture = jvm
                .new_class("com/mascotcapsule/micro3d/v3/Texture", "(Ljava/lang/String;Z)V", (name, true))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &figure,
                    "com/mascotcapsule/micro3d/v3/Figure",
                    "setTexture",
                    "(Lcom/mascotcapsule/micro3d/v3/Texture;)V",
                    (texture,),
                )
                .await?;
            let name = JavaLangString::from_rust_string(&jvm, "/shift.mtra").await?;
            let action_table = jvm
                .new_class("com/mascotcapsule/micro3d/v3/ActionTable", "(Ljava/lang/String;)V", (name,))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &figure,
                    "com/mascotcapsule/micro3d/v3/Figure",
                    "setPosture",
                    "(Lcom/mascotcapsule/micro3d/v3/ActionTable;II)V",
                    (action_table, 0, 0),
                )
                .await?;

            // Half ambient light and no directional light: the texel is drawn at half intensity.
            let direction = jvm.new_class("com/mascotcapsule/micro3d/v3/Vector3D", "(III)V", (0, 0, 4096)).await?;
            let light = jvm
                .new_class(
                    "com/mascotcapsule/micro3d/v3/Light",
                    "(Lcom/mascotcapsule/micro3d/v3/Vector3D;II)V",
                    (direction, 0, 2048),
                )
                .await?;
            let effect = jvm.new_class("com/mascotcapsule/micro3d/v3/Effect3D", "()V", ()).await?;
            let _: () = jvm
                .invoke_virtual(
                    &effect,
                    "com/mascotcapsule/micro3d/v3/Effect3D",
                    "setLight",
                    "(Lcom/mascotcapsule/micro3d/v3/Light;)V",
                    (light,),
                )
                .await?;
            let layout = camera_layout(&jvm).await?;
            let graphics_3d = jvm.new_class("com/mascotcapsule/micro3d/v3/Graphics3D", "()V", ()).await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics_3d,
                    "com/mascotcapsule/micro3d/v3/Graphics3D",
                    "bind",
                    "(Ljavax/microedition/lcdui/Graphics;)V",
                    (graphics.clone(),),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics_3d,
                    "com/mascotcapsule/micro3d/v3/Graphics3D",
                    "renderFigure",
                    "(Lcom/mascotcapsule/micro3d/v3/Figure;IILcom/mascotcapsule/micro3d/v3/FigureLayout;Lcom/mascotcapsule/micro3d/v3/Effect3D;)V",
                    (figure, 0, 0, layout, effect),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics_3d, "com/mascotcapsule/micro3d/v3/Graphics3D", "flush", "()V", ())
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics_3d,
                    "com/mascotcapsule/micro3d/v3/Graphics3D",
                    "release",
                    "(Ljavax/microedition/lcdui/Graphics;)V",
                    (graphics,),
                )
                .await?;

            let (dark_red, white) = (0xff800000u32 as i32, 0xffffffffu32 as i32);
            assert_eq!(
                row(&jvm, &image).await?,
                [dark_red, dark_red, dark_red, dark_red, white, white, white, white]
            );
            Ok(())
        })
        .unwrap();
    }
}
