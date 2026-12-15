use alloc::vec::Vec;

use bytemuck::{cast_slice, pod_collect_to_vec};
use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::render::target::Target;
use wie_jvm_support::{WieJvmContext, WieResultExt};
use wie_micro3d::{
    primitive::Command,
    scene::{self, Polygon, Primitives},
};
use wie_midp::classes::javax::microedition::lcdui::{Graphics, Image};

use crate::classes::com::mascotcapsule::micro3d::v3::{Effect3D, FigureLayout, Texture};

// class com.mascotcapsule.micro3d.v3.Graphics3D
#[java_class(name = "com/mascotcapsule/micro3d/v3/Graphics3D", public)]
pub struct Graphics3D {
    #[field(private)]
    graphics: ClassInstanceRef<Graphics>,
    // Polygons registered since the last flush, as the bytes of `Polygon`s; null when empty.
    #[field(private)]
    queue: ClassInstanceRef<Array<i8>>,
}

#[java_methods]
impl Graphics3D {
    const MAX_PRIMITIVES: i32 = 255;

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
        let mut graphics = Self::bound_graphics(jvm, &this).await?;
        // The count is a separate argument here; the command word carries it in bits 16-23 (Graphics3D.drawCommandList).
        let Some(command) = Command::decode(command as u32 | (num_primitives as u32) << 16) else {
            return Ok(());
        };
        // Points, lines and point sprites go on top of everything else (programming manual §4.4.2), which the
        // queue does not order.
        if command.vertices == 2 {
            tracing::warn!("Unsupported primitive lines");
            return Ok(());
        }

        let mut contents: [Vec<i32>; 4] = Default::default();
        for ((content, array), length) in contents.iter_mut().zip(&arrays).zip(command.array_lengths()) {
            *content = jvm.load_array(array, 0, length).await?;
        }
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
        let Some(layout) = FigureLayout::layout(jvm, &layout, (width as u32, height as u32), (x + translate_x, y + translate_y)).await? else {
            return Ok(());
        };
        let effect = Effect3D::effect(jvm, &effect).await?;
        let [coords, normals, texture_coords, colors] = &contents;
        let primitives = Primitives {
            command,
            coords: cast_slice(coords),
            normals: cast_slice(normals),
            texture_coords: cast_slice(texture_coords),
            colors: cast_slice(colors),
            texture: 0,
        };
        let mut polygons = Self::queued(jvm, &this).await?;
        scene::submit_primitives(&layout, &effect, &primitives, &mut polygons);

        let bytes: &[i8] = cast_slice(&polygons);
        let queue = jvm.instantiate_array("B", bytes.len()).await?;
        jvm.store_array(&queue, 0, bytes.iter().copied()).await?;
        jvm.put_field(&this, "com/mascotcapsule/micro3d/v3/Graphics3D", "queue", "[B", queue)
            .await
    }

    #[method(public, final)]
    async fn flush(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.mascotcapsule.micro3d.v3.Graphics3D::flush({this:?})");

        let mut graphics = Self::bound_graphics(jvm, &this).await?;
        let mut polygons = Self::queued(jvm, &this).await?;
        jvm.put_field(
            &this,
            "com/mascotcapsule/micro3d/v3/Graphics3D",
            "queue",
            "[B",
            ClassInstanceRef::<Array<i8>>::new(None),
        )
        .await?;

        let image = Graphics::image(jvm, &mut graphics).await?;
        let clip = Graphics::clip(jvm, &graphics).await?;
        let mut canvas = Image::canvas(jvm, &image).await?;
        let mut target = Target::new(&mut *canvas, None, false, clip, clip);
        scene::flush(&mut polygons, &mut target, |_| Ok(None))
            .or_java_exception(jvm, "java/lang/RuntimeException")
            .await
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
        let queue: ClassInstanceRef<Array<i8>> = jvm.get_field(this, "com/mascotcapsule/micro3d/v3/Graphics3D", "queue", "[B").await?;
        if queue.is_null() {
            return Ok(Vec::new());
        }
        let bytes: Vec<i8> = jvm.load_array(&queue, 0, jvm.array_length(&queue).await?).await?;
        Ok(pod_collect_to_vec(&bytes))
    }
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, vec, vec::Vec};

    use jvm::{Array, ClassInstanceRef, JavaValue, Jvm, Result as JvmResult};
    use test_utils::run_jvm_test;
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

    #[test]
    fn render_primitives_draws_through_the_layout_camera_at_flush() {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static("javax/microedition/lcdui/Image", "createImage", "(II)Ljavax/microedition/lcdui/Image;", (8, 8))
                .await?;
            let graphics: ClassInstanceRef<Graphics> = jvm
                .invoke_virtual(&image, "javax/microedition/lcdui/Image", "getGraphics", "()Ljavax/microedition/lcdui/Graphics;", ())
                .await?;
            // A camera 100 units behind the origin, looking along +z with y down.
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
            // A 90° field of view over 8 pixels: x = 100 at distance 100 lands on the right edge.
            let _: () = jvm
                .invoke_virtual(&layout, "com/mascotcapsule/micro3d/v3/FigureLayout", "setPerspective", "(III)V", (1, 1000, 1024))
                .await?;
            let _: () = jvm
                .invoke_virtual(&layout, "com/mascotcapsule/micro3d/v3/FigureLayout", "setCenter", "(II)V", (4, 4))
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
}
