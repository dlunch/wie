use alloc::vec::Vec;

use jvm::{Array, ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_backend::canvas::{ArgbPixel, PixelType};
use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::Image as MidpImage;

use super::{bitmap_pair, masked_image, paint_canvas};

// class com.siemens.mp.game.TiledBackground
#[java_class(name = "com/siemens/mp/game/TiledBackground", extends = "com/siemens/mp/game/GraphicObject", public)]
pub struct TiledBackground {
    #[field(private)]
    tiles: ClassInstanceRef<MidpImage>,
    #[field(private)]
    map: ClassInstanceRef<Array<i8>>,
    #[field(private)]
    width: i32,
    #[field(private)]
    height: i32,
    #[field(private)]
    x: i32,
    #[field(private)]
    y: i32,
}

#[java_methods]
impl TiledBackground {
    #[allow(clippy::too_many_arguments)]
    #[method(constructor, public)]
    async fn init_images(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        pixels: ClassInstanceRef<MidpImage>,
        mask: ClassInstanceRef<MidpImage>,
        map: ClassInstanceRef<Array<i8>>,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.TiledBackground::<init>({this:?}, {pixels:?}, {mask:?}, {map:?}, {width}, {height})");

        let _: () = jvm
            .invoke_special(&this, "com/siemens/mp/game/GraphicObject", "<init>", "()V", ())
            .await?;
        let (tiles, count) = if pixels.is_null() {
            (None.into(), 0)
        } else {
            let src = MidpImage::image(jvm, &pixels).await?;
            if src.width() != 8 || src.height() % 8 != 0 {
                return Err(jvm.exception("java/lang/IllegalArgumentException", "Invalid tile sheet").await);
            }
            (masked_image(jvm, pixels, mask).await?, src.height() / 8)
        };
        if width <= 0 || height <= 0 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Invalid map dimensions").await);
        }
        let cells: Vec<i8> = jvm.load_array(&map, 0, width as usize * height as usize).await?;
        if cells.iter().any(|&v| u32::from(v as u8) >= count + 3) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Invalid tile index").await);
        }
        jvm.put_field(&mut this, "com/siemens/mp/game/TiledBackground", "width", "I", width)
            .await?;
        jvm.put_field(&mut this, "com/siemens/mp/game/TiledBackground", "height", "I", height)
            .await?;
        jvm.put_field(&mut this, "com/siemens/mp/game/TiledBackground", "map", "[B", map).await?;
        jvm.put_field(
            &mut this,
            "com/siemens/mp/game/TiledBackground",
            "tiles",
            "Ljavax/microedition/lcdui/Image;",
            tiles,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    #[method(constructor, public)]
    async fn init_bytes(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        pixels: ClassInstanceRef<Array<i8>>,
        mask: ClassInstanceRef<Array<i8>>,
        map: ClassInstanceRef<Array<i8>>,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.TiledBackground::<init>({this:?}, {pixels:?}, {mask:?}, {map:?}, {width}, {height})");

        let rows = if pixels.is_null() { 0 } else { jvm.array_length(&pixels).await? as i32 };
        if rows % 8 != 0 || (!mask.is_null() && jvm.array_length(&mask).await? != rows as usize) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "Invalid tile bitmap").await);
        }
        let (pixels, mask) = bitmap_pair(jvm, pixels, mask, 8, rows).await?;
        jvm.invoke_special(
            &this,
            "com/siemens/mp/game/TiledBackground",
            "<init>",
            "(Ljavax/microedition/lcdui/Image;Ljavax/microedition/lcdui/Image;[BII)V",
            (pixels, mask, map, width, height),
        )
        .await
    }

    #[method(public)]
    async fn set_position_in_map(jvm: &Jvm, _: &mut WieJvmContext, mut this: ClassInstanceRef<Self>, x: i32, y: i32) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.TiledBackground::setPositionInMap({this:?}, {x}, {y})");

        jvm.put_field(&mut this, "com/siemens/mp/game/TiledBackground", "x", "I", x).await?;
        jvm.put_field(&mut this, "com/siemens/mp/game/TiledBackground", "y", "I", y).await
    }

    #[method]
    async fn paint(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        target: ClassInstanceRef<MidpImage>,
        origin_x: i32,
        origin_y: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.game.TiledBackground::paint({this:?}, {target:?}, {origin_x}, {origin_y})");
        let (mut canvas, clip) = paint_canvas(jvm, &target, origin_x, origin_y).await?;
        let tiles: ClassInstanceRef<MidpImage> = jvm
            .get_field(&this, "com/siemens/mp/game/TiledBackground", "tiles", "Ljavax/microedition/lcdui/Image;")
            .await?;
        let map: ClassInstanceRef<Array<i8>> = jvm.get_field(&this, "com/siemens/mp/game/TiledBackground", "map", "[B").await?;
        let x: i32 = jvm.get_field(&this, "com/siemens/mp/game/TiledBackground", "x", "I").await?;
        let y: i32 = jvm.get_field(&this, "com/siemens/mp/game/TiledBackground", "y", "I").await?;
        let width: i32 = jvm.get_field(&this, "com/siemens/mp/game/TiledBackground", "width", "I").await?;
        let height: i32 = jvm.get_field(&this, "com/siemens/mp/game/TiledBackground", "height", "I").await?;
        let cells: Vec<i8> = jvm.load_array(&map, 0, width as usize * height as usize).await?;
        let source = if tiles.is_null() {
            None
        } else {
            Some(MidpImage::image(jvm, &tiles).await?)
        };
        let left = i64::from(origin_x.max(0));
        let top = i64::from(origin_y.max(0));
        let map_x = left - i64::from(origin_x) + i64::from(x);
        let map_y = top - i64::from(origin_y) + i64::from(y);
        let first_x = left - map_x.rem_euclid(8);
        let first_y = top - map_y.rem_euclid(8);
        for (row, dy) in (first_y..i64::from(canvas.height())).step_by(8).enumerate() {
            let ty = (map_y.div_euclid(8) + row as i64).rem_euclid(i64::from(height)) as usize;
            for (col, dx) in (first_x..i64::from(canvas.width())).step_by(8).enumerate() {
                let tx = (map_x.div_euclid(8) + col as i64).rem_euclid(i64::from(width)) as usize;
                match cells[ty * width as usize + tx] as u8 {
                    0 => (),
                    v @ (1 | 2) => canvas.fill_rect(
                        dx as i32,
                        dy as i32,
                        8,
                        8,
                        ArgbPixel::to_color(if v == 1 { u32::MAX } else { 0xff000000 }),
                        clip,
                    ),
                    v => {
                        if let Some(src) = &source {
                            canvas.draw(dx as i32, dy as i32, 8, 8, &**src, 0, (i32::from(v) - 3) * 8, clip);
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
