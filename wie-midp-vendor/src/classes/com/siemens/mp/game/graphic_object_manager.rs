use alloc::{vec, vec::Vec};

use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::util::Vector;

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::Image as MidpImage;

use super::{ExtendedImage, GraphicObject};

// class com.siemens.mp.game.GraphicObjectManager
#[java_class(name = "com/siemens/mp/game/GraphicObjectManager", extends = "com/siemens/mp/misc/NativeMem", public)]
pub struct GraphicObjectManager {
    #[field(private)]
    objects: ClassInstanceRef<Vector>,
}

#[java_methods]
impl GraphicObjectManager {
    #[method(constructor, public)]
    async fn init(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.GraphicObjectManager::<init>({this:?})");

        let _: () = jvm.invoke_special(&this, "com/siemens/mp/misc/NativeMem", "<init>", "()V", ()).await?;
        let objects = jvm.new_class("java/util/Vector", "()V", ()).await?;
        jvm.put_field(
            &mut this,
            "com/siemens/mp/game/GraphicObjectManager",
            "objects",
            "Ljava/util/Vector;",
            objects,
        )
        .await
    }

    #[method(public)]
    async fn add_object(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, object: ClassInstanceRef<GraphicObject>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.GraphicObjectManager::addObject({this:?}, {object:?})");

        let objects: ClassInstanceRef<Vector> = jvm
            .get_field(&this, "com/siemens/mp/game/GraphicObjectManager", "objects", "Ljava/util/Vector;")
            .await?;
        jvm.invoke_virtual(&objects, "java/util/Vector", "addElement", "(Ljava/lang/Object;)V", (object,))
            .await
    }

    #[method(public)]
    async fn insert_object(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        object: ClassInstanceRef<GraphicObject>,
        position: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.GraphicObjectManager::insertObject({this:?}, {object:?}, {position})");

        let objects: ClassInstanceRef<Vector> = jvm
            .get_field(&this, "com/siemens/mp/game/GraphicObjectManager", "objects", "Ljava/util/Vector;")
            .await?;
        jvm.invoke_virtual(
            &objects,
            "java/util/Vector",
            "insertElementAt",
            "(Ljava/lang/Object;I)V",
            (object, position),
        )
        .await
    }

    #[method(public)]
    async fn get_object_position(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        object: ClassInstanceRef<GraphicObject>,
    ) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.game.GraphicObjectManager::getObjectPosition({this:?}, {object:?})");

        let objects: ClassInstanceRef<Vector> = jvm
            .get_field(&this, "com/siemens/mp/game/GraphicObjectManager", "objects", "Ljava/util/Vector;")
            .await?;
        jvm.invoke_virtual(&objects, "java/util/Vector", "indexOf", "(Ljava/lang/Object;)I", (object,))
            .await
    }

    #[method(public)]
    async fn get_object_at(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        position: i32,
    ) -> JvmResult<ClassInstanceRef<GraphicObject>> {
        tracing::debug!("com.siemens.mp.game.GraphicObjectManager::getObjectAt({this:?}, {position})");

        let objects: ClassInstanceRef<Vector> = jvm
            .get_field(&this, "com/siemens/mp/game/GraphicObjectManager", "objects", "Ljava/util/Vector;")
            .await?;
        jvm.invoke_virtual(&objects, "java/util/Vector", "elementAt", "(I)Ljava/lang/Object;", (position,))
            .await
    }

    #[method(name = "deleteObject", public)]
    async fn delete_at(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, position: i32) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.GraphicObjectManager::deleteObject({this:?}, {position})");

        let objects: ClassInstanceRef<Vector> = jvm
            .get_field(&this, "com/siemens/mp/game/GraphicObjectManager", "objects", "Ljava/util/Vector;")
            .await?;
        jvm.invoke_virtual(&objects, "java/util/Vector", "removeElementAt", "(I)V", (position,))
            .await
    }

    #[method(public)]
    async fn delete_object(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, object: ClassInstanceRef<GraphicObject>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.GraphicObjectManager::deleteObject({this:?}, {object:?})");

        let objects: ClassInstanceRef<Vector> = jvm
            .get_field(&this, "com/siemens/mp/game/GraphicObjectManager", "objects", "Ljava/util/Vector;")
            .await?;
        let _: bool = jvm
            .invoke_virtual(&objects, "java/util/Vector", "removeElement", "(Ljava/lang/Object;)Z", (object,))
            .await?;
        Ok(())
    }

    #[method(public, static)]
    async fn create_texture_bits(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        width: i32,
        height: i32,
        texture: ClassInstanceRef<Array<i8>>,
    ) -> JvmResult<ClassInstanceRef<Array<i8>>> {
        tracing::debug!("com.siemens.mp.game.GraphicObjectManager::createTextureBits({width}, {height}, {texture:?})");

        if width <= 0 || height <= 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Invalid texture dimensions").await);
        }
        let samples: Vec<i8> = jvm.load_array(&texture, 0, width as usize * height as usize).await?;
        let stride = (width as usize).div_ceil(8);
        let mut packed = vec![0i8; stride * height as usize];
        for (y, row) in samples.chunks_exact(width as usize).enumerate() {
            for (x, &value) in row.iter().enumerate() {
                if value != 0 {
                    packed[y * stride + x / 8] |= (0x80u8 >> (x % 8)) as i8;
                }
            }
        }
        let mut result = jvm.instantiate_array("B", packed.len()).await?;
        jvm.store_array(&mut result, 0, packed).await?;
        Ok(result.into())
    }

    #[method(public)]
    async fn paint(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        image: ClassInstanceRef<MidpImage>,
        x: i32,
        y: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.GraphicObjectManager::paint({this:?}, {image:?}, {x}, {y})");

        let objects: ClassInstanceRef<Vector> = jvm
            .get_field(&this, "com/siemens/mp/game/GraphicObjectManager", "objects", "Ljava/util/Vector;")
            .await?;
        let count: i32 = jvm.invoke_virtual(&objects, "java/util/Vector", "size", "()I", ()).await?;
        for i in 0..count {
            let object: ClassInstanceRef<GraphicObject> = jvm
                .invoke_virtual(&objects, "java/util/Vector", "elementAt", "(I)Ljava/lang/Object;", (i,))
                .await?;
            if object.is_null()
                || !jvm
                    .invoke_virtual::<_, bool>(&object, "com/siemens/mp/game/GraphicObject", "getVisible", "()Z", ())
                    .await?
            {
                continue;
            }
            let _: () = jvm
                .invoke_virtual(
                    &object,
                    "com/siemens/mp/game/GraphicObject",
                    "paint",
                    "(Ljavax/microedition/lcdui/Image;II)V",
                    (image.clone(), x, y),
                )
                .await?;
        }
        Ok(())
    }

    #[method(name = "paint", public)]
    async fn paint_extended(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        extended: ClassInstanceRef<ExtendedImage>,
        x: i32,
        y: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.GraphicObjectManager::paint({this:?}, {extended:?}, {x}, {y})");

        let image: ClassInstanceRef<MidpImage> = jvm
            .invoke_virtual(
                &extended,
                "com/siemens/mp/game/ExtendedImage",
                "getImage",
                "()Ljavax/microedition/lcdui/Image;",
                (),
            )
            .await?;
        jvm.invoke_virtual(
            &this,
            "com/siemens/mp/game/GraphicObjectManager",
            "paint",
            "(Ljavax/microedition/lcdui/Image;II)V",
            (image, x, y),
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;
    use jvm::ClassInstanceRef;
    use test_utils::run_jvm_test;
    use wie_midp::classes::javax::microedition::lcdui::Image;

    #[test]
    fn manager_composites_scrolled_tiles_and_masked_sprite_frame() {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), crate::get_protos().into()]), |jvm| async move {
            const MANAGER: &str = "com/siemens/mp/game/GraphicObjectManager";
            const SPRITE: &str = "com/siemens/mp/game/Sprite";
            const TILE: &str = "com/siemens/mp/game/TiledBackground";
            let manager = jvm.new_class(MANAGER, "()V", ()).await?;
            let mut tiles = jvm.instantiate_array("B", 8).await?;
            jvm.store_array(&mut tiles, 0, [0x80u8 as i8; 8]).await?;
            let mut map = jvm.instantiate_array("B", 2).await?;
            jvm.store_array(&mut map, 0, [3i8, 2]).await?;
            let background = jvm
                .new_class(TILE, "([B[B[BII)V", (tiles, jvm::JavaValue::Object(None), map, 2, 1))
                .await?;
            jvm.invoke_virtual::<_, ()>(&background, TILE, "setPositionInMap", "(II)V", (7, 0))
                .await?;
            jvm.invoke_virtual::<_, ()>(&manager, MANAGER, "addObject", "(Lcom/siemens/mp/game/GraphicObject;)V", (background,))
                .await?;
            let mut bits = jvm.instantiate_array("B", 2).await?;
            let mut mask = jvm.instantiate_array("B", 2).await?;
            jvm.store_array(&mut bits, 0, [-1i8, 0]).await?;
            jvm.store_array(&mut mask, 0, [-1i8, 0x80u8 as i8]).await?;
            let sprite = jvm.new_class(SPRITE, "([BIII[BII)V", (bits, 0, 8, 1, mask, 0, 2)).await?;
            jvm.invoke_virtual::<_, ()>(&sprite, SPRITE, "setFrame", "(I)V", (1,)).await?;
            jvm.invoke_virtual::<_, ()>(&sprite, SPRITE, "setPosition", "(II)V", (1, 0)).await?;
            jvm.invoke_virtual::<_, ()>(&manager, MANAGER, "addObject", "(Lcom/siemens/mp/game/GraphicObject;)V", (sprite,))
                .await?;
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static(
                    "javax/microedition/lcdui/Image",
                    "createImage",
                    "(II)Ljavax/microedition/lcdui/Image;",
                    (24, 2),
                )
                .await?;
            let extended = jvm
                .new_class(
                    "com/siemens/mp/game/ExtendedImage",
                    "(Ljavax/microedition/lcdui/Image;)V",
                    (image.clone(),),
                )
                .await?;
            jvm.invoke_virtual::<_, ()>(&manager, MANAGER, "paint", "(Lcom/siemens/mp/game/ExtendedImage;II)V", (extended, 1, 0))
                .await?;
            let rendered = Image::image(&jvm, &image).await?;
            for y in 0..2 {
                for x in 0..24 {
                    let black = matches!(x,2..=10|18..=23) && (x, y) != (2, 0);
                    assert_eq!(rendered.get_pixel(x, y).r, if black { 0 } else { 255 }, "({x},{y})");
                }
            }
            Ok(())
        })
        .unwrap();
    }
}
