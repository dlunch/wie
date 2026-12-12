use jvm::{Array, ClassInstanceRef, JavaError, Result as JvmResult, runtime::JavaLangString};
use miniz_oxide::deflate::compress_to_vec_zlib;
use rustjava_runtime::classes::java::util::Hashtable;

use test_utils::{TestPlatform, run_jvm_test, run_jvm_test_with_system};
use wie_backend::canvas::{ArgbPixel, PixelType};
use wie_jvm_support::{JvmSupport, RustJavaJvmImplementation};
use wie_m3g::classes::javax::microedition::m3g::{AnimationTrack, Camera, Graphics3D, Image2D, KeyframeSequence, Node, Object3D};
use wie_midp::classes::javax::microedition::lcdui::{Graphics, Image};
use wie_util::Result;

fn record(tag: u8, data: &[u8]) -> Vec<u8> {
    let mut bytes = vec![tag];
    bytes.extend((data.len() as u32).to_le_bytes());
    bytes.extend(data);
    bytes
}

fn section(raw: &[u8], compress: bool) -> Vec<u8> {
    let data = if compress { compress_to_vec_zlib(raw, 6) } else { raw.to_vec() };
    let mut bytes = vec![compress as u8];
    bytes.extend((data.len() as u32 + 13).to_le_bytes());
    bytes.extend((raw.len() as u32).to_le_bytes());
    bytes.extend(data);
    bytes.extend(0u32.to_le_bytes()); // Section checksum is optional to verify.
    bytes
}

fn file(body: &[u8], external: bool) -> Vec<u8> {
    let mut bytes = b"\xabJSR184\xbb\r\n\x1a\n".to_vec();
    let mut header = vec![1, 0, external as u8];
    let size = (bytes.len() + 30 + body.len()) as u32;
    header.extend(size.to_le_bytes());
    header.extend(size.to_le_bytes());
    header.push(0);
    bytes.extend(section(&record(0, &header), false));
    bytes.extend(body);
    bytes
}

#[test]
fn loaded_world_lights_two_submeshes_from_delta_positions() -> Result<()> {
    run_jvm_test(
        Box::new([wie_midp::get_protos().into(), wie_m3g::get_protos().into()]),
        |jvm| async move {
            let common = &[0u8; 12][..];
            let node = &[0, 0, 1, 1, 255, 255, 255, 255, 255, 0][..];
            // Four corners, encoded as signed deltas from the preceding (x,y,z).
            let mut geometry = record(20, &[common, &[1, 3, 1, 4, 0, 255, 255, 0, 2, 0, 0, 254, 2, 0, 2, 0, 0]].concat());
            geometry.extend(record(20, &[common, &[1, 3, 0, 4, 0], &[0, 0, 127].repeat(4)].concat()));
            geometry.extend(record(
                21,
                &[
                    common,
                    &[255; 4],
                    &2u32.to_le_bytes(),
                    &[0; 12],
                    &1f32.to_le_bytes(),
                    &3u32.to_le_bytes(),
                    &[0; 8],
                ]
                .concat(),
            ));
            geometry.extend(record(11, &[common, &[1, 0, 1, 0, 0, 0, 3, 0, 0, 0]].concat()));
            geometry.extend(record(11, &[common, &[129, 3, 0, 0, 0, 2, 1, 3, 1, 0, 0, 0, 3, 0, 0, 0]].concat()));

            let mut scene = record(13, &[common, &[0; 3], &[240, 64, 32, 255], &[0; 11]].concat());
            scene.extend(record(3, &[common, &[0; 13], &7u32.to_le_bytes(), &[0; 4]].concat()));
            let mesh = [4u32, 2, 5, 8, 6, 8].map(u32::to_le_bytes).concat();
            scene.extend(record(14, &[common, node, &mesh].concat()));
            let mut camera = vec![Camera::GENERIC as u8];
            for i in 0..16 {
                camera.extend(if i % 5 == 0 { 1f32 } else { 0f32 }.to_le_bytes());
            }
            scene.extend(record(5, &[common, node, &camera].concat()));
            let directional: i32 = jvm.get_static_field("javax/microedition/m3g/Light", "DIRECTIONAL", "I").await?;
            scene.extend(record(
                12,
                &[
                    common,
                    node,
                    &1f32.to_le_bytes(),
                    &[0; 8],
                    &[255, 255, 255, directional as u8],
                    &1f32.to_le_bytes(),
                    &[0; 8],
                ]
                .concat(),
            ));
            let world = [3u32, 9, 10, 11, 10, 0].map(u32::to_le_bytes).concat();
            scene.extend(record(22, &[common, node, &world].concat()));
            let mut data = vec![0];
            data.extend(file(&[section(&geometry, false), section(&scene, true)].concat(), false));
            data.push(0); // Outside totalFileSize.
            let array = jvm.instantiate_array("B", data.len()).await?;
            jvm.store_array(&array, 0, data.into_iter().map(|v| v as i8)).await?;
            let roots: ClassInstanceRef<Array<Object3D>> = jvm
                .invoke_static(
                    "javax/microedition/m3g/Loader",
                    "load",
                    "([BI)[Ljavax/microedition/m3g/Object3D;",
                    (array, 1),
                )
                .await?;
            assert_eq!(jvm.array_length(&roots).await?, 1);
            let world: ClassInstanceRef<Object3D> = jvm.load_array(&roots, 0, 1).await?.remove(0);
            let context: ClassInstanceRef<Graphics3D> = jvm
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
                    (4, 4),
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
            assert!(pixels.colors().into_iter().all(|p| ArgbPixel::from_color(p) == 0xfff04020));
            Ok(())
        },
    )
}

#[test]
fn named_resources_resolve_relative_to_each_referring_file() -> Result<()> {
    run_jvm_test_with_system(Box::new([]), Box::new(TestPlatform::new()), |_, system| async move {
        let external = |uri: &[u8]| file(&section(&record(255, uri), false), true);
        let scene = external(b"pieces/item\0");
        system.filesystem().add_virtual("assets/scene.png", scene.clone());
        system.filesystem().add_virtual("assets/pieces/item", external(b"../pixel.m3g\0"));
        // One indexed PNG pixel with a tRNS entry.
        let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x03\0\0\0\x28\xcb\x34\xbb\
\0\0\0\x03PLTE\xff\0\xdc\x96\x87\x97\xc8\0\0\0\x01tRNS\x80\xad\x5e\x5b\x46\
\0\0\0\x0aIDAT\x78\x9c\x63\x60\0\0\0\x02\0\x01\x48\xaf\xa4\x71\0\0\0\0IEND\xae\x42\x60\x82";
        system.filesystem().add_virtual("assets/pixel.m3g", png.to_vec());
        let jvm = JvmSupport::new_jvm(
            &system,
            Some("assets/"),
            Box::new([wie_midp::get_protos().into(), wie_m3g::get_protos().into()]),
            &[],
            RustJavaJvmImplementation,
        )
        .await
        .unwrap();
        let name = JavaLangString::from_rust_string(&jvm, "/scene.png").await?;
        let roots: ClassInstanceRef<Array<Object3D>> = jvm
            .invoke_static(
                "javax/microedition/m3g/Loader",
                "load",
                "(Ljava/lang/String;)[Ljavax/microedition/m3g/Object3D;",
                (name,),
            )
            .await?;
        let image: ClassInstanceRef<Image2D> = jvm.load_array(&roots, 0, 1).await?.remove(0);
        assert_eq!(
            jvm.invoke_virtual::<_, i32>(&image, "javax/microedition/m3g/Image2D", "getFormat", "()I", ())
                .await?,
            Image2D::RGBA
        );
        let (_, pixels) = Image2D::storage(&jvm, &image).await?;
        assert_eq!(ArgbPixel::from_color(Image::image(&jvm, &pixels).await?.get_pixel(0, 0)), 0x80ff00dc);
        let array = jvm.instantiate_array("B", scene.len()).await?;
        jvm.store_array(&array, 0, scene.into_iter().map(|v| v as i8)).await?;
        let error = jvm
            .invoke_static::<_, ClassInstanceRef<Array<Object3D>>>(
                "javax/microedition/m3g/Loader",
                "load",
                "([BI)[Ljavax/microedition/m3g/Object3D;",
                (array, 0),
            )
            .await
            .unwrap_err();
        let JavaError::JavaException(exception) = error;
        assert!(jvm.is_instance(&*exception, "java/io/IOException"));
        Ok(())
    })
}

#[test]
fn indexed_image_keeps_user_parameters_and_palette_alpha() -> Result<()> {
    run_jvm_test(
        Box::new([wie_midp::get_protos().into(), wie_m3g::get_protos().into()]),
        |jvm| async move {
            let mut image = [42u32, 0, 1, 7, 2].map(u32::to_le_bytes).concat();
            image.extend([0xab, 0xcd, Image2D::RGBA as u8, 0]);
            image.extend([1u32, 1, 4].map(u32::to_le_bytes).concat());
            image.extend([0x80, 0x40, 0xf0, 0x7f]);
            image.extend(1u32.to_le_bytes());
            image.push(0);
            let bytes = file(&section(&record(10, &image), false), false);
            let data = jvm.instantiate_array("B", bytes.len()).await?;
            jvm.store_array(&data, 0, bytes.into_iter().map(|b| b as i8)).await?;
            let roots: ClassInstanceRef<Array<Object3D>> = jvm
                .invoke_static(
                    "javax/microedition/m3g/Loader",
                    "load",
                    "([BI)[Ljavax/microedition/m3g/Object3D;",
                    (data, 0),
                )
                .await?;
            let image: ClassInstanceRef<Image2D> = jvm.load_array(&roots, 0, 1).await?.remove(0);
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&image, "javax/microedition/m3g/Object3D", "getUserID", "()I", ())
                    .await?,
                42
            );
            let params: ClassInstanceRef<Hashtable> = jvm
                .invoke_virtual(&image, "javax/microedition/m3g/Object3D", "getUserObject", "()Ljava/lang/Object;", ())
                .await?;
            let key = jvm.new_class("java/lang/Integer", "(I)V", (7,)).await?;
            let value: ClassInstanceRef<Array<i8>> = jvm
                .invoke_virtual(&params, "java/util/Hashtable", "get", "(Ljava/lang/Object;)Ljava/lang/Object;", (key,))
                .await?;
            assert_eq!(jvm.load_array::<i8>(&value, 0, 2).await?, [0xab_u8 as i8, 0xcd_u8 as i8]);
            let (_, pixels) = Image2D::storage(&jvm, &image).await?;
            assert_eq!(ArgbPixel::from_color(Image::image(&jvm, &pixels).await?.get_pixel(0, 0)), 0x7f8040f0);
            Ok(())
        },
    )
}

#[test]
fn loaded_skin_blends_bones_and_can_rewind() -> Result<()> {
    run_jvm_test(
        Box::new([wie_midp::get_protos().into(), wie_m3g::get_protos().into()]),
        |jvm| async move {
            let common = &[0u8; 12][..];
            let node = &[0, 0, 1, 1, 255, 255, 255, 255, 255, 0][..];
            let words = |values: &[u32]| values.iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<_>>();
            // Two byte-quantized translation keys, from x=0 to x=2.
            let mut body = record(
                19,
                &[
                    common,
                    &[KeyframeSequence::LINEAR as u8, KeyframeSequence::CONSTANT as u8, 1],
                    &words(&[100, 0, 1, 3, 2]),
                    &[0; 12],
                    &2f32.to_le_bytes(),
                    &[0; 8],
                    &[0; 7],
                    &100u32.to_le_bytes(),
                    &[255, 0, 0],
                ]
                .concat(),
            );
            body.extend(record(1, &[common, &1f32.to_le_bytes(), &1f32.to_le_bytes(), &[0; 16]].concat()));
            body.extend(record(2, &[common, &words(&[2, 3, AnimationTrack::TRANSLATION as u32])].concat()));
            body.extend(record(9, &[&words(&[42, 1, 4, 0])[..], node, &[0; 4]].concat()));
            body.extend(record(9, &[common, node, &words(&[1, 5])].concat()));

            // A white quad covering the left half, equally weighted between the moving child and its stationary parent.
            body.extend(record(
                20,
                &[common, &[1, 3, 0, 4, 0], &[255, 255, 0, 0, 255, 0, 255, 1, 0, 0, 1, 0]].concat(),
            ));
            body.extend(record(
                21,
                &[common, &[255; 4], &7u32.to_le_bytes(), &[0; 12], &1f32.to_le_bytes(), &[0; 12]].concat(),
            ));
            body.extend(record(11, &[common, &[1, 0, 1, 0, 0, 0, 4, 0, 0, 0]].concat()));
            body.extend(record(3, &[common, &[0; 21]].concat()));
            body.extend(record(16, &[common, node, &words(&[8, 1, 9, 10, 6, 2, 5, 0, 4, 1, 6, 0, 4, 1])].concat()));
            let projection = [1f32, 2.0, -1.0, 1.0].map(f32::to_le_bytes).concat();
            body.extend(record(5, &[common, node, &[Camera::PARALLEL as u8], &projection].concat()));
            body.extend(record(22, &[common, node, &words(&[2, 11, 12, 12, 0])].concat()));
            let bytes = file(&section(&body, true), false);
            let array = jvm.instantiate_array("B", bytes.len()).await?;
            jvm.store_array(&array, 0, bytes.into_iter().map(|v| v as i8)).await?;
            let roots: ClassInstanceRef<Array<Object3D>> = jvm
                .invoke_static(
                    "javax/microedition/m3g/Loader",
                    "load",
                    "([BI)[Ljavax/microedition/m3g/Object3D;",
                    (array, 0),
                )
                .await?;
            assert_eq!(jvm.array_length(&roots).await?, 1);
            let world: ClassInstanceRef<Object3D> = jvm.load_array(&roots, 0, 1).await?.remove(0);
            let bone: ClassInstanceRef<Object3D> = jvm
                .invoke_virtual(
                    &world,
                    "javax/microedition/m3g/Object3D",
                    "find",
                    "(I)Ljavax/microedition/m3g/Object3D;",
                    (42,),
                )
                .await?;
            let parent: ClassInstanceRef<Node> = jvm
                .invoke_virtual(&bone, "javax/microedition/m3g/Node", "getParent", "()Ljavax/microedition/m3g/Node;", ())
                .await?;
            let result: JvmResult<()> = jvm
                .invoke_virtual(
                    &parent,
                    "javax/microedition/m3g/Group",
                    "removeChild",
                    "(Ljavax/microedition/m3g/Node;)V",
                    (bone,),
                )
                .await;
            assert!(matches!(result, Err(JavaError::JavaException(e)) if jvm.is_instance(&*e, "java/lang/IllegalArgumentException")));
            let context: ClassInstanceRef<Graphics3D> = jvm
                .invoke_static(
                    "javax/microedition/m3g/Graphics3D",
                    "getInstance",
                    "()Ljavax/microedition/m3g/Graphics3D;",
                    (),
                )
                .await?;
            let target: ClassInstanceRef<Image2D> = jvm
                .new_class("javax/microedition/m3g/Image2D", "(III)V", (Image2D::RGB, 4, 2))
                .await?
                .into();
            let _: () = jvm
                .invoke_virtual(
                    &context,
                    "javax/microedition/m3g/Graphics3D",
                    "bindTarget",
                    "(Ljava/lang/Object;)V",
                    (target.clone(),),
                )
                .await?;
            for (time, row) in [(50, [0, 255, 255, 0]), (100, [0, 0, 255, 255]), (0, [255, 255, 0, 0])] {
                let _: i32 = jvm
                    .invoke_virtual(&world, "javax/microedition/m3g/Object3D", "animate", "(I)I", (time,))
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
                let (_, image) = Image2D::storage(&jvm, &target).await?;
                let pixels = Image::image(&jvm, &image).await?;
                assert_eq!(pixels.colors().iter().map(|pixel| pixel.r).collect::<Vec<_>>(), row.repeat(2));
            }
            let _: () = jvm
                .invoke_virtual(&context, "javax/microedition/m3g/Graphics3D", "releaseTarget", "()V", ())
                .await?;
            Ok(())
        },
    )
}

#[test]
fn camera_pick_tests_the_flipped_sprite_pixel_before_node_alpha() -> Result<()> {
    run_jvm_test(
        Box::new([wie_midp::get_protos().into(), wie_m3g::get_protos().into()]),
        |jvm| async move {
            let common = &[0u8; 12][..];
            let replace: i32 = jvm.get_static_field("javax/microedition/m3g/CompositingMode", "REPLACE", "I").await?;
            let dimensions = [2u32, 1, 0, 8].map(u32::to_le_bytes).concat();
            let mut records = record(
                10,
                &[common, &[Image2D::RGBA as u8, 0], &dimensions, &[255, 0, 0, 255, 0, 0, 255, 0]].concat(),
            );
            records.extend(record(6, &[common, &[1, 1, 1, 1, replace as u8, 128], &[0; 8]].concat()));
            records.extend(record(3, &[common, &[0], &3u32.to_le_bytes(), &[0; 16]].concat()));
            let crop = [0i32, 0, -2, 1].map(i32::to_le_bytes).concat();
            let node = &[0, 0, 1, 1, 0, 255, 255, 255, 255, 0][..];
            records.extend(record(
                18,
                &[common, node, &2u32.to_le_bytes(), &4u32.to_le_bytes(), &[1], &crop].concat(),
            ));
            let bytes = file(&section(&records, false), false);
            let array = jvm.instantiate_array("B", bytes.len()).await?;
            jvm.store_array(&array, 0, bytes.into_iter().map(|v| v as i8)).await?;
            let roots: ClassInstanceRef<Array<Object3D>> = jvm
                .invoke_static(
                    "javax/microedition/m3g/Loader",
                    "load",
                    "([BI)[Ljavax/microedition/m3g/Object3D;",
                    (array, 0),
                )
                .await?;
            let sprite: ClassInstanceRef<Node> = jvm.load_array(&roots, 0, 1).await?.remove(0);
            let group = jvm.new_class("javax/microedition/m3g/Group", "()V", ()).await?;
            let camera = jvm.new_class("javax/microedition/m3g/Camera", "()V", ()).await?;
            for node in [sprite, camera.clone().into()] {
                let _: () = jvm
                    .invoke_virtual(
                        &group,
                        "javax/microedition/m3g/Group",
                        "addChild",
                        "(Ljavax/microedition/m3g/Node;)V",
                        (node,),
                    )
                    .await?;
            }
            let hit = jvm.new_class("javax/microedition/m3g/RayIntersection", "()V", ()).await?;
            for (x, expected) in [(0.375f32, false), (0.625, true)] {
                let result: bool = jvm
                    .invoke_virtual(
                        &group,
                        "javax/microedition/m3g/Group",
                        "pick",
                        "(IFFLjavax/microedition/m3g/Camera;Ljavax/microedition/m3g/RayIntersection;)Z",
                        (-1, x, 0.5f32, camera.clone(), hit.clone()),
                    )
                    .await?;
                assert_eq!(result, expected);
            }
            let s: f32 = jvm
                .invoke_virtual(&hit, "javax/microedition/m3g/RayIntersection", "getTextureS", "(I)F", (0,))
                .await?;
            assert_eq!(s, 0.25);
            let distance: f32 = jvm
                .invoke_virtual(&hit, "javax/microedition/m3g/RayIntersection", "getDistance", "()F", ())
                .await?;
            assert_eq!(distance, 0.5);
            Ok(())
        },
    )
}
