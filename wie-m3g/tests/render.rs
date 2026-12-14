use glam::{Mat4, Vec4};
use jvm::{Array, ClassInstanceRef, JavaError, Jvm, Result as JvmResult};

use test_utils::run_jvm_test;
use wie_backend::canvas::{ArgbPixel, PixelType};
use wie_m3g::classes::javax::microedition::m3g::{Background, Camera, Graphics3D, Image2D, Node, Object3D, Transform, VertexBuffer, World};
use wie_midp::classes::javax::microedition::lcdui::{Graphics, Image};
use wie_util::Result;

async fn scene(
    jvm: &Jvm,
) -> JvmResult<(
    ClassInstanceRef<World>,
    ClassInstanceRef<Graphics3D>,
    ClassInstanceRef<Image>,
    ClassInstanceRef<Graphics>,
)> {
    let world: ClassInstanceRef<World> = jvm.new_class("javax/microedition/m3g/World", "()V", ()).await?.into();
    let camera = jvm.new_class("javax/microedition/m3g/Camera", "()V", ()).await?;
    let _: () = jvm
        .invoke_virtual(
            &world,
            "javax/microedition/m3g/World",
            "addChild",
            "(Ljavax/microedition/m3g/Node;)V",
            (camera.clone(),),
        )
        .await?;
    let _: () = jvm
        .invoke_virtual(
            &world,
            "javax/microedition/m3g/World",
            "setActiveCamera",
            "(Ljavax/microedition/m3g/Camera;)V",
            (camera,),
        )
        .await?;
    let context = jvm
        .invoke_static(
            "javax/microedition/m3g/Graphics3D",
            "getInstance",
            "()Ljavax/microedition/m3g/Graphics3D;",
            (),
        )
        .await?;
    let image: ClassInstanceRef<Image> = jvm
        .invoke_static(
            "javax/microedition/lcdui/Image",
            "createImage",
            "(II)Ljavax/microedition/lcdui/Image;",
            (6, 4),
        )
        .await?;
    let graphics = jvm
        .invoke_virtual(
            &image,
            "javax/microedition/lcdui/Image",
            "getGraphics",
            "()Ljavax/microedition/lcdui/Graphics;",
            (),
        )
        .await?;
    Ok((world, context, image, graphics))
}

#[test]
fn background_repeats_source_crop_inside_translated_bind_clip() -> Result<()> {
    run_jvm_test(
        Box::new([wie_midp::get_protos().into(), wie_m3g::get_protos().into()]),
        |jvm| async move {
            let (world, context, image, graphics) = scene(&jvm).await?;
            let rgb = jvm.instantiate_array("I", 3).await?;
            jvm.store_array(&rgb, 0, [0xff0000, 0x00ff00, 0x0000ff]).await?;
            let source: ClassInstanceRef<Image> = jvm
                .invoke_static(
                    "javax/microedition/lcdui/Image",
                    "createRGBImage",
                    "([IIIZ)Ljavax/microedition/lcdui/Image;",
                    (rgb, 3, 1, false),
                )
                .await?;
            let format: i32 = jvm.get_static_field("javax/microedition/m3g/Image2D", "RGB", "I").await?;
            let background_image = jvm
                .new_class("javax/microedition/m3g/Image2D", "(ILjava/lang/Object;)V", (format, source))
                .await?;
            let background = jvm.new_class("javax/microedition/m3g/Background", "()V", ()).await?;
            let repeat: i32 = jvm.get_static_field("javax/microedition/m3g/Background", "REPEAT", "I").await?;
            let _: () = jvm
                .invoke_virtual(
                    &background,
                    "javax/microedition/m3g/Background",
                    "setImage",
                    "(Ljavax/microedition/m3g/Image2D;)V",
                    (background_image,),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &background,
                    "javax/microedition/m3g/Background",
                    "setImageMode",
                    "(II)V",
                    (repeat, repeat),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&background, "javax/microedition/m3g/Background", "setCrop", "(IIII)V", (-1, 0, 2, 1))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &world,
                    "javax/microedition/m3g/World",
                    "setBackground",
                    "(Ljavax/microedition/m3g/Background;)V",
                    (background,),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "translate", "(II)V", (1, 1))
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "setClip", "(IIII)V", (0, 0, 4, 2))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &context,
                    "javax/microedition/m3g/Graphics3D",
                    "bindTarget",
                    "(Ljava/lang/Object;)V",
                    (graphics.clone(),),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "translate", "(II)V", (1, 1))
                .await?;
            let _: () = jvm
                .invoke_virtual(&context, "javax/microedition/m3g/Graphics3D", "setViewport", "(IIII)V", (-1, 0, 4, 2))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &context,
                    "javax/microedition/m3g/Graphics3D",
                    "render",
                    "(Ljavax/microedition/m3g/World;)V",
                    (world,),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&context, "javax/microedition/m3g/Graphics3D", "releaseTarget", "()V", ())
                .await?;
            let pixels = Image::image(&jvm, &image).await?;
            let row: Vec<_> = pixels.get_pixels(0, 1, 6).into_iter().map(ArgbPixel::from_color).collect();
            assert_eq!(row, [0xffffffff, 0xff0000ff, 0xffff0000, 0xffff0000, 0xffffffff, 0xffffffff]);
            assert_eq!(ArgbPixel::from_color(pixels.get_pixel(1, 3)), 0xffffffff);
            Ok(())
        },
    )
}

async fn set_quad_positions(jvm: &Jvm, buffer: &ClassInstanceRef<VertexBuffer>) -> JvmResult<()> {
    let positions = jvm.new_class("javax/microedition/m3g/VertexArray", "(III)V", (4, 3, 2)).await?;
    let coords = jvm.instantiate_array("S", 12).await?;
    jvm.store_array(&coords, 0, [-1i16, -1, 0, 1, -1, 0, -1, 1, 0, 1, 1, 0]).await?;
    let _: () = jvm
        .invoke_virtual(&positions, "javax/microedition/m3g/VertexArray", "set", "(II[S)V", (0, 4, coords))
        .await?;
    jvm.invoke_virtual(
        buffer,
        "javax/microedition/m3g/VertexBuffer",
        "setPositions",
        "(Ljavax/microedition/m3g/VertexArray;F[F)V",
        (positions, 1.0f32, ClassInstanceRef::<Array<f32>>::new(None)),
    )
    .await
}

#[test]
fn enabled_mesh_validates_live_positions_and_uses_copied_transform() -> Result<()> {
    run_jvm_test(
        Box::new([wie_midp::get_protos().into(), wie_m3g::get_protos().into()]),
        |jvm| async move {
            let (world, context, image, graphics) = scene(&jvm).await?;
            let indices = jvm.instantiate_array("I", 4).await?;
            jvm.store_array(&indices, 0, [0, 1, 2, 3]).await?;
            let lengths = jvm.instantiate_array("I", 1).await?;
            jvm.store_array(&lengths, 0, [4]).await?;
            let strip = jvm
                .new_class("javax/microedition/m3g/TriangleStripArray", "([I[I)V", (indices, lengths))
                .await?;
            let buffer: ClassInstanceRef<VertexBuffer> = jvm.new_class("javax/microedition/m3g/VertexBuffer", "()V", ()).await?.into();
            let appearance = jvm.new_class("javax/microedition/m3g/Appearance", "()V", ()).await?;
            let mesh = jvm
                .new_class(
                    "javax/microedition/m3g/Mesh",
                    "(Ljavax/microedition/m3g/VertexBuffer;Ljavax/microedition/m3g/IndexBuffer;Ljavax/microedition/m3g/Appearance;)V",
                    (buffer.clone(), strip, appearance),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &world,
                    "javax/microedition/m3g/World",
                    "addChild",
                    "(Ljavax/microedition/m3g/Node;)V",
                    (mesh.clone(),),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&mesh, "javax/microedition/m3g/Mesh", "setRenderingEnable", "(Z)V", (false,))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &context,
                    "javax/microedition/m3g/Graphics3D",
                    "bindTarget",
                    "(Ljava/lang/Object;)V",
                    (graphics,),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &context,
                    "javax/microedition/m3g/Graphics3D",
                    "render",
                    "(Ljavax/microedition/m3g/World;)V",
                    (world.clone(),),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&mesh, "javax/microedition/m3g/Mesh", "setRenderingEnable", "(Z)V", (true,))
                .await?;
            let result: JvmResult<()> = jvm
                .invoke_virtual(
                    &context,
                    "javax/microedition/m3g/Graphics3D",
                    "render",
                    "(Ljavax/microedition/m3g/World;)V",
                    (world.clone(),),
                )
                .await;
            assert!(matches!(result, Err(JavaError::JavaException(e)) if jvm.is_instance(&*e, "java/lang/IllegalStateException")));
            set_quad_positions(&jvm, &buffer).await?;
            let transform = jvm.new_class("javax/microedition/m3g/Transform", "()V", ()).await?;
            let _: () = jvm
                .invoke_virtual(
                    &transform,
                    "javax/microedition/m3g/Transform",
                    "postTranslate",
                    "(FFF)V",
                    (0.5f32, 0.0f32, 0.0f32),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &transform,
                    "javax/microedition/m3g/Transform",
                    "postScale",
                    "(FFF)V",
                    (0.5f32, 1.0f32, 1.0f32),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &mesh,
                    "javax/microedition/m3g/Mesh",
                    "setTransform",
                    "(Ljavax/microedition/m3g/Transform;)V",
                    (transform.clone(),),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &transform,
                    "javax/microedition/m3g/Transform",
                    "postTranslate",
                    "(FFF)V",
                    (3.0f32, 0.0f32, 0.0f32),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &context,
                    "javax/microedition/m3g/Graphics3D",
                    "render",
                    "(Ljavax/microedition/m3g/World;)V",
                    (world,),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&context, "javax/microedition/m3g/Graphics3D", "releaseTarget", "()V", ())
                .await?;
            let pixels = Image::image(&jvm, &image).await?;
            assert_eq!(ArgbPixel::from_color(pixels.get_pixel(2, 2)), 0xff000000);
            assert_eq!(ArgbPixel::from_color(pixels.get_pixel(3, 3)), 0xffffffff);
            assert_eq!(ArgbPixel::from_color(pixels.get_pixel(5, 0)), 0xffffffff);
            Ok(())
        },
    )
}

#[test]
fn immediate_draws_share_camera_and_depth_until_release() -> Result<()> {
    run_jvm_test(
        Box::new([wie_midp::get_protos().into(), wie_m3g::get_protos().into()]),
        |jvm| async move {
            let (_, context, image, graphics) = scene(&jvm).await?;
            let camera = jvm.new_class("javax/microedition/m3g/Camera", "()V", ()).await?;
            let transform = jvm.new_class("javax/microedition/m3g/Transform", "()V", ()).await?;
            let _: () = jvm
                .invoke_virtual(
                    &transform,
                    "javax/microedition/m3g/Transform",
                    "postTranslate",
                    "(FFF)V",
                    (1.0f32, 0.0f32, 0.0f32),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &context,
                    "javax/microedition/m3g/Graphics3D",
                    "setCamera",
                    "(Ljavax/microedition/m3g/Camera;Ljavax/microedition/m3g/Transform;)V",
                    (camera, transform.clone()),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&transform, "javax/microedition/m3g/Transform", "setIdentity", "()V", ())
                .await?;
            let _: () = jvm
                .invoke_virtual(&context, "javax/microedition/m3g/Graphics3D", "setDepthRange", "(FF)V", (1.0f32, 0.0f32))
                .await?;

            let lengths = jvm.instantiate_array("I", 1).await?;
            jvm.store_array(&lengths, 0, [4]).await?;
            let strip = jvm.new_class("javax/microedition/m3g/TriangleStripArray", "(I[I)V", (0, lengths)).await?;
            let buffer: ClassInstanceRef<VertexBuffer> = jvm.new_class("javax/microedition/m3g/VertexBuffer", "()V", ()).await?.into();
            set_quad_positions(&jvm, &buffer).await?;
            let appearance = jvm.new_class("javax/microedition/m3g/Appearance", "()V", ()).await?;
            let mesh = jvm
                .new_class(
                    "javax/microedition/m3g/Mesh",
                    "(Ljavax/microedition/m3g/VertexBuffer;Ljavax/microedition/m3g/IndexBuffer;Ljavax/microedition/m3g/Appearance;)V",
                    (buffer.clone(), strip.clone(), appearance.clone()),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&mesh, "javax/microedition/m3g/Mesh", "setTranslation", "(FFF)V", (4.0f32, 0.0f32, 0.0f32))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &transform,
                    "javax/microedition/m3g/Transform",
                    "postTranslate",
                    "(FFF)V",
                    (0.0f32, 0.0f32, -0.5f32),
                )
                .await?;
            let mut hints = 0;
            for name in ["ANTIALIAS", "DITHER", "TRUE_COLOR", "OVERWRITE"] {
                hints |= jvm.get_static_field::<i32>("javax/microedition/m3g/Graphics3D", name, "I").await?;
            }
            for (depth, expected) in [(true, 0xffff0000), (false, 0xff00ff00)] {
                let _: () = jvm
                    .invoke_virtual(
                        &context,
                        "javax/microedition/m3g/Graphics3D",
                        "bindTarget",
                        "(Ljava/lang/Object;ZI)V",
                        (graphics.clone(), depth, hints),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        &context,
                        "javax/microedition/m3g/Graphics3D",
                        "clear",
                        "(Ljavax/microedition/m3g/Background;)V",
                        (ClassInstanceRef::<Background>::new(None),),
                    )
                    .await?;
                if depth {
                    // Rebind without clearing. Only the target color survives releaseTarget.
                    let _: () = jvm
                        .invoke_virtual(&context, "javax/microedition/m3g/Graphics3D", "releaseTarget", "()V", ())
                        .await?;
                    let _: () = jvm
                        .invoke_virtual(
                            &context,
                            "javax/microedition/m3g/Graphics3D",
                            "bindTarget",
                            "(Ljava/lang/Object;)V",
                            (graphics.clone(),),
                        )
                        .await?;
                }
                let _: () = jvm
                    .invoke_virtual(
                        &buffer,
                        "javax/microedition/m3g/VertexBuffer",
                        "setDefaultColor",
                        "(I)V",
                        (0xffff0000u32 as i32,),
                    )
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        &context,
                        "javax/microedition/m3g/Graphics3D",
                        "render",
                        "(Ljavax/microedition/m3g/Node;Ljavax/microedition/m3g/Transform;)V",
                        (mesh.clone(), ClassInstanceRef::<Transform>::new(None)),
                    )
                    .await?;
                // Only the newly exposed column should pass the reversed depth test.
                let _: () = jvm
                    .invoke_virtual(&context, "javax/microedition/m3g/Graphics3D", "setViewport", "(IIII)V", (1, 0, 6, 4))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        &buffer,
                        "javax/microedition/m3g/VertexBuffer",
                        "setDefaultColor",
                        "(I)V",
                        (0xff00ff00u32 as i32,),
                    )
                    .await?;
                let _: () = jvm.invoke_virtual(
                    &context,
                    "javax/microedition/m3g/Graphics3D",
                    "render",
                    "(Ljavax/microedition/m3g/VertexBuffer;Ljavax/microedition/m3g/IndexBuffer;Ljavax/microedition/m3g/Appearance;Ljavax/microedition/m3g/Transform;)V",
                    (buffer.clone(), strip.clone(), appearance.clone(), transform.clone()),
                ).await?;
                let _: () = jvm
                    .invoke_virtual(&context, "javax/microedition/m3g/Graphics3D", "releaseTarget", "()V", ())
                    .await?;
                let pixels = Image::image(&jvm, &image).await?;
                assert_eq!(ArgbPixel::from_color(pixels.get_pixel(2, 2)), expected);
                assert_eq!(ArgbPixel::from_color(pixels.get_pixel(3, 2)), 0xff00ff00);
                assert_eq!(ArgbPixel::from_color(pixels.get_pixel(4, 2)), 0xff000000);
            }
            Ok(())
        },
    )
}

#[test]
fn pick_respects_facing_and_preserves_the_last_hit_on_a_miss() -> Result<()> {
    run_jvm_test(
        Box::new([wie_midp::get_protos().into(), wie_m3g::get_protos().into()]),
        |jvm| async move {
            let (world, _, _, _) = scene(&jvm).await?;
            let lengths = jvm.instantiate_array("I", 1).await?;
            jvm.store_array(&lengths, 0, [4]).await?;
            let strip = jvm.new_class("javax/microedition/m3g/TriangleStripArray", "(I[I)V", (0, lengths)).await?;
            let buffer: ClassInstanceRef<VertexBuffer> = jvm.new_class("javax/microedition/m3g/VertexBuffer", "()V", ()).await?.into();
            set_quad_positions(&jvm, &buffer).await?;
            let appearance = jvm.new_class("javax/microedition/m3g/Appearance", "()V", ()).await?;
            let mesh = jvm
                .new_class(
                    "javax/microedition/m3g/Mesh",
                    "(Ljavax/microedition/m3g/VertexBuffer;Ljavax/microedition/m3g/IndexBuffer;Ljavax/microedition/m3g/Appearance;)V",
                    (buffer, strip, appearance),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&mesh, "javax/microedition/m3g/Node", "setRenderingEnable", "(Z)V", (false,))
                .await?;
            let _: () = jvm.invoke_virtual(&mesh, "javax/microedition/m3g/Node", "setScope", "(I)V", (1,)).await?;
            let _: () = jvm
                .invoke_virtual(
                    &world,
                    "javax/microedition/m3g/Group",
                    "addChild",
                    "(Ljavax/microedition/m3g/Node;)V",
                    (mesh.clone(),),
                )
                .await?;
            let hit = jvm.new_class("javax/microedition/m3g/RayIntersection", "()V", ()).await?;
            for (scope, z, expected) in [(1, 1.0f32, true), (1, -1.0, false), (2, 1.0, false)] {
                let result: bool = jvm
                    .invoke_virtual(
                        &world,
                        "javax/microedition/m3g/Group",
                        "pick",
                        "(IFFFFFFLjavax/microedition/m3g/RayIntersection;)Z",
                        (scope, 0.2f32, 0.3f32, z, 0.0f32, 0.0f32, -2.0 * z, hit.clone()),
                    )
                    .await?;
                assert_eq!(result, expected);
            }
            let picked: ClassInstanceRef<Node> = jvm
                .invoke_virtual(
                    &hit,
                    "javax/microedition/m3g/RayIntersection",
                    "getIntersected",
                    "()Ljavax/microedition/m3g/Node;",
                    (),
                )
                .await?;
            assert_eq!(picked.identity(), mesh.identity());
            let distance: f32 = jvm
                .invoke_virtual(&hit, "javax/microedition/m3g/RayIntersection", "getDistance", "()F", ())
                .await?;
            assert_eq!(distance, 0.5);
            Ok(())
        },
    )
}

#[test]
fn align_replaces_orientation_in_the_translated_parent_frame() -> Result<()> {
    run_jvm_test(
        Box::new([wie_midp::get_protos().into(), wie_m3g::get_protos().into()]),
        |jvm| async move {
            let reference = jvm.new_class("javax/microedition/m3g/Group", "()V", ()).await?;
            let parent = jvm.new_class("javax/microedition/m3g/Group", "()V", ()).await?;
            let node = jvm.new_class("javax/microedition/m3g/Group", "()V", ()).await?;
            for (group, child) in [(&reference, &parent), (&parent, &node)] {
                let _: () = jvm
                    .invoke_virtual(
                        group,
                        "javax/microedition/m3g/Group",
                        "addChild",
                        "(Ljavax/microedition/m3g/Node;)V",
                        (child.clone(),),
                    )
                    .await?;
            }
            let _: () = jvm
                .invoke_virtual(
                    &parent,
                    "javax/microedition/m3g/Transformable",
                    "setTranslation",
                    "(FFF)V",
                    (-2.0f32, 0.0f32, 0.0f32),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &node,
                    "javax/microedition/m3g/Transformable",
                    "setOrientation",
                    "(FFFF)V",
                    (-90.0f32, 0.0f32, 1.0f32, 0.0f32),
                )
                .await?;
            let origin: i32 = jvm.get_static_field("javax/microedition/m3g/Node", "ORIGIN", "I").await?;
            let z_axis: i32 = jvm.get_static_field("javax/microedition/m3g/Node", "Z_AXIS", "I").await?;
            let _: () = jvm
                .invoke_virtual(
                    &node,
                    "javax/microedition/m3g/Node",
                    "setAlignment",
                    "(Ljavax/microedition/m3g/Node;ILjavax/microedition/m3g/Node;I)V",
                    (reference.clone(), origin, reference, z_axis),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &node,
                    "javax/microedition/m3g/Node",
                    "align",
                    "(Ljavax/microedition/m3g/Node;)V",
                    (ClassInstanceRef::<Node>::new(None),),
                )
                .await?;

            let transform = jvm.new_class("javax/microedition/m3g/Transform", "()V", ()).await?;
            let _: () = jvm
                .invoke_virtual(
                    &node,
                    "javax/microedition/m3g/Transformable",
                    "getCompositeTransform",
                    "(Ljavax/microedition/m3g/Transform;)V",
                    (transform.clone(),),
                )
                .await?;
            let output = jvm.instantiate_array("F", 16).await?;
            let _: () = jvm
                .invoke_virtual(&transform, "javax/microedition/m3g/Transform", "get", "([F)V", (output.clone(),))
                .await?;
            let values: Vec<f32> = jvm.load_array(&output, 0, 16).await?;
            let matrix = Mat4::from_cols_slice(&values).transpose();
            assert!(matrix.z_axis.abs_diff_eq(Vec4::X, 1e-6), "{matrix:?}");
            assert!(matrix.y_axis.abs_diff_eq(Vec4::Z, 1e-6), "{matrix:?}");
            Ok(())
        },
    )
}

#[test]
fn duplicate_remaps_the_active_camera_and_shares_the_background() -> Result<()> {
    run_jvm_test(
        Box::new([wie_midp::get_protos().into(), wie_m3g::get_protos().into()]),
        |jvm| async move {
            let (world, _, _, _) = scene(&jvm).await?;
            let background = jvm.new_class("javax/microedition/m3g/Background", "()V", ()).await?;
            let _: () = jvm
                .invoke_virtual(&background, "javax/microedition/m3g/Object3D", "setUserID", "(I)V", (7,))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &world,
                    "javax/microedition/m3g/World",
                    "setBackground",
                    "(Ljavax/microedition/m3g/Background;)V",
                    (background.clone(),),
                )
                .await?;
            let copy: ClassInstanceRef<World> = jvm
                .invoke_virtual(
                    &world,
                    "javax/microedition/m3g/Object3D",
                    "duplicate",
                    "()Ljavax/microedition/m3g/Object3D;",
                    (),
                )
                .await?;
            let camera: ClassInstanceRef<Camera> = jvm
                .invoke_virtual(
                    &copy,
                    "javax/microedition/m3g/World",
                    "getActiveCamera",
                    "()Ljavax/microedition/m3g/Camera;",
                    (),
                )
                .await?;
            let parent: ClassInstanceRef<Node> = jvm
                .invoke_virtual(&camera, "javax/microedition/m3g/Node", "getParent", "()Ljavax/microedition/m3g/Node;", ())
                .await?;
            assert_eq!(parent.identity(), copy.identity());
            let shared: ClassInstanceRef<Object3D> = jvm
                .invoke_virtual(
                    &copy,
                    "javax/microedition/m3g/Object3D",
                    "find",
                    "(I)Ljavax/microedition/m3g/Object3D;",
                    (7,),
                )
                .await?;
            assert_eq!(shared.identity(), background.identity());
            Ok(())
        },
    )
}

#[test]
fn unscaled_sprite_keeps_pixel_size_and_skips_the_crop_outside_the_image() -> Result<()> {
    run_jvm_test(
        Box::new([wie_midp::get_protos().into(), wie_m3g::get_protos().into()]),
        |jvm| async move {
            let (world, context, image, graphics) = scene(&jvm).await?;
            let data = jvm.instantiate_array("B", 6).await?;
            jvm.store_array(&data, 0, [-1i8, 0, 0, 0, -1, 0]).await?;
            let format: i32 = jvm.get_static_field("javax/microedition/m3g/Image2D", "RGB", "I").await?;
            let source = jvm.new_class("javax/microedition/m3g/Image2D", "(III[B)V", (format, 2, 1, data)).await?;
            let appearance = jvm.new_class("javax/microedition/m3g/Appearance", "()V", ()).await?;
            let sprite = jvm
                .new_class(
                    "javax/microedition/m3g/Sprite3D",
                    "(ZLjavax/microedition/m3g/Image2D;Ljavax/microedition/m3g/Appearance;)V",
                    (false, source, appearance),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&sprite, "javax/microedition/m3g/Sprite3D", "setCrop", "(IIII)V", (-2, 0, -4, 2))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &world,
                    "javax/microedition/m3g/Group",
                    "addChild",
                    "(Ljavax/microedition/m3g/Node;)V",
                    (sprite,),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &context,
                    "javax/microedition/m3g/Graphics3D",
                    "bindTarget",
                    "(Ljava/lang/Object;)V",
                    (graphics,),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &context,
                    "javax/microedition/m3g/Graphics3D",
                    "render",
                    "(Ljavax/microedition/m3g/World;)V",
                    (world,),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(&context, "javax/microedition/m3g/Graphics3D", "releaseTarget", "()V", ())
                .await?;
            let pixels = Image::image(&jvm, &image).await?;
            let row: Vec<_> = pixels
                .get_pixels(0, 1, 6)
                .into_iter()
                .map(|c| ArgbPixel::from_color(c) & 0xffffff)
                .collect();
            assert_eq!(row, [0, 0x00ff00, 0xff0000, 0, 0, 0]);
            assert_eq!(ArgbPixel::from_color(pixels.get_pixel(1, 2)) & 0xffffff, 0);
            Ok(())
        },
    )
}

#[test]
fn morph_uses_base_scale_and_blends_default_color() -> Result<()> {
    run_jvm_test(
        Box::new([wie_midp::get_protos().into(), wie_m3g::get_protos().into()]),
        |jvm| async move {
            let (world, context, image, graphics) = scene(&jvm).await?;
            let base: ClassInstanceRef<VertexBuffer> = jvm.new_class("javax/microedition/m3g/VertexBuffer", "()V", ()).await?.into();
            set_quad_positions(&jvm, &base).await?;
            let target = jvm.new_class("javax/microedition/m3g/VertexBuffer", "()V", ()).await?;
            let positions = jvm.new_class("javax/microedition/m3g/VertexArray", "(III)V", (4, 3, 2)).await?;
            let coords = jvm.instantiate_array("S", 12).await?;
            jvm.store_array(&coords, 0, [1i16, -1, 0, 3, -1, 0, 1, 1, 0, 3, 1, 0]).await?;
            let _: () = jvm
                .invoke_virtual(&positions, "javax/microedition/m3g/VertexArray", "set", "(II[S)V", (0, 4, coords))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &target,
                    "javax/microedition/m3g/VertexBuffer",
                    "setPositions",
                    "(Ljavax/microedition/m3g/VertexArray;F[F)V",
                    (positions, 10.0f32, ClassInstanceRef::<Array<f32>>::new(None)),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &target,
                    "javax/microedition/m3g/VertexBuffer",
                    "setDefaultColor",
                    "(I)V",
                    (0xff010101u32 as i32,),
                )
                .await?;
            let targets = jvm.instantiate_array("Ljavax/microedition/m3g/VertexBuffer;", 1).await?;
            jvm.store_array(&targets, 0, [target]).await?;
            let lengths = jvm.instantiate_array("I", 1).await?;
            jvm.store_array(&lengths, 0, [4]).await?;
            let strip = jvm.new_class("javax/microedition/m3g/TriangleStripArray", "(I[I)V", (0, lengths)).await?;
            let appearance = jvm.new_class("javax/microedition/m3g/Appearance", "()V", ()).await?;
            let mesh = jvm
                .new_class(
                    "javax/microedition/m3g/MorphingMesh",
                    "(Ljavax/microedition/m3g/VertexBuffer;[Ljavax/microedition/m3g/VertexBuffer;Ljavax/microedition/m3g/IndexBuffer;Ljavax/microedition/m3g/Appearance;)V",
                    (base, targets, strip, appearance),
                )
                .await?;
            let weights = jvm.instantiate_array("F", 1).await?;
            jvm.store_array(&weights, 0, [0.5f32]).await?;
            let _: () = jvm
                .invoke_virtual(&mesh, "javax/microedition/m3g/MorphingMesh", "setWeights", "([F)V", (weights,))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &world,
                    "javax/microedition/m3g/Group",
                    "addChild",
                    "(Ljavax/microedition/m3g/Node;)V",
                    (mesh,),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &context,
                    "javax/microedition/m3g/Graphics3D",
                    "bindTarget",
                    "(Ljava/lang/Object;)V",
                    (graphics,),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &context,
                    "javax/microedition/m3g/Graphics3D",
                    "render",
                    "(Ljavax/microedition/m3g/World;)V",
                    (world,),
                )
                .await?;
            let pixels = Image::image(&jvm, &image).await?;
            assert_eq!(ArgbPixel::from_color(pixels.get_pixel(2, 2)), 0xff000000);
            assert_eq!(ArgbPixel::from_color(pixels.get_pixel(3, 2)), 0xff808080);
            Ok(())
        },
    )
}

#[test]
fn independent_texture_coordinates_modulate_both_samples() -> Result<()> {
    run_jvm_test(
        Box::new([wie_midp::get_protos().into(), wie_m3g::get_protos().into()]),
        |jvm| async move {
            let (world, context, image, graphics) = scene(&jvm).await?;
            let buffer: ClassInstanceRef<VertexBuffer> = jvm.new_class("javax/microedition/m3g/VertexBuffer", "()V", ()).await?.into();
            set_quad_positions(&jvm, &buffer).await?;
            let appearance = jvm.new_class("javax/microedition/m3g/Appearance", "()V", ()).await?;
            let coords = jvm.new_class("javax/microedition/m3g/VertexArray", "(III)V", (4, 2, 1)).await?;
            for (unit, colors) in [(0, [-1i8, -128, 0, 0, 0, 0]), (1, [0, 0, 0, 64, -1, -1])] {
                let bias = jvm.instantiate_array("F", 2).await?;
                jvm.store_array(&bias, 0, [unit as f32 * 0.5, 0.0]).await?;
                let _: () = jvm
                    .invoke_virtual(
                        &buffer,
                        "javax/microedition/m3g/VertexBuffer",
                        "setTexCoords",
                        "(ILjavax/microedition/m3g/VertexArray;F[F)V",
                        (unit, coords.clone(), 1.0f32, bias),
                    )
                    .await?;
                let data = jvm.instantiate_array("B", 6).await?;
                jvm.store_array(&data, 0, colors).await?;
                let source = jvm
                    .new_class("javax/microedition/m3g/Image2D", "(III[B)V", (Image2D::RGB, 2, 1, data))
                    .await?;
                let texture = jvm
                    .new_class("javax/microedition/m3g/Texture2D", "(Ljavax/microedition/m3g/Image2D;)V", (source,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        &appearance,
                        "javax/microedition/m3g/Appearance",
                        "setTexture",
                        "(ILjavax/microedition/m3g/Texture2D;)V",
                        (unit, texture),
                    )
                    .await?;
            }
            let lengths = jvm.instantiate_array("I", 1).await?;
            jvm.store_array(&lengths, 0, [4]).await?;
            let strip = jvm.new_class("javax/microedition/m3g/TriangleStripArray", "(I[I)V", (0, lengths)).await?;
            let mesh = jvm
                .new_class(
                    "javax/microedition/m3g/Mesh",
                    "(Ljavax/microedition/m3g/VertexBuffer;Ljavax/microedition/m3g/IndexBuffer;Ljavax/microedition/m3g/Appearance;)V",
                    (buffer, strip, appearance),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &world,
                    "javax/microedition/m3g/Group",
                    "addChild",
                    "(Ljavax/microedition/m3g/Node;)V",
                    (mesh,),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &context,
                    "javax/microedition/m3g/Graphics3D",
                    "bindTarget",
                    "(Ljava/lang/Object;)V",
                    (graphics,),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &context,
                    "javax/microedition/m3g/Graphics3D",
                    "render",
                    "(Ljavax/microedition/m3g/World;)V",
                    (world,),
                )
                .await?;
            let pixels = Image::image(&jvm, &image).await?;
            assert_eq!(ArgbPixel::from_color(pixels.get_pixel(3, 2)), 0xff408000);
            Ok(())
        },
    )
}
