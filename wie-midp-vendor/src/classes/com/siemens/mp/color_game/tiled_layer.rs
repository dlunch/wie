use jvm::{ClassInstanceRef, Jvm, Result as JvmResult};
use jvm_class_proto::{java_class, java_methods};

use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::{Graphics, Image, game::TiledLayer as MidpTiledLayer};

// Cells and painting are handled by a MIDP TiledLayer this class wraps, because a Siemens TiledLayer must be a Siemens Layer.
// class com.siemens.mp.color_game.TiledLayer
#[java_class(name = "com/siemens/mp/color_game/TiledLayer", extends = "com/siemens/mp/color_game/Layer", public)]
pub struct TiledLayer {
    #[field(private)]
    tiledLayer: ClassInstanceRef<MidpTiledLayer>,
}

#[allow(clippy::too_many_arguments)]
#[java_methods]
impl TiledLayer {
    #[method(constructor, public)]
    async fn init(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        mut this: ClassInstanceRef<Self>,
        columns: i32,
        rows: i32,
        image: ClassInstanceRef<Image>,
        tile_width: i32,
        tile_height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.TiledLayer::<init>({this:?}, {columns}, {rows}, {image:?}, {tile_width}, {tile_height})");

        let tiled_layer = jvm
            .new_class(
                "javax/microedition/lcdui/game/TiledLayer",
                "(IILjavax/microedition/lcdui/Image;II)V",
                (columns, rows, image, tile_width, tile_height),
            )
            .await?;
        let width: i32 = jvm
            .invoke_virtual(&tiled_layer, "javax/microedition/lcdui/game/Layer", "getWidth", "()I", ())
            .await?;
        let height: i32 = jvm
            .invoke_virtual(&tiled_layer, "javax/microedition/lcdui/game/Layer", "getHeight", "()I", ())
            .await?;
        let _: () = jvm
            .invoke_special(&this, "com/siemens/mp/color_game/Layer", "<init>", "(II)V", (width, height))
            .await?;
        jvm.put_field(
            &mut this,
            "com/siemens/mp/color_game/TiledLayer",
            "tiledLayer",
            "Ljavax/microedition/lcdui/game/TiledLayer;",
            tiled_layer,
        )
        .await
    }

    #[method(public)]
    async fn set_cell(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, column: i32, row: i32, tile_index: i32) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.TiledLayer::setCell({this:?}, {column}, {row}, {tile_index})");

        let tiled_layer = Self::tiled_layer(jvm, &this).await?;
        jvm.invoke_virtual(
            &tiled_layer,
            "javax/microedition/lcdui/game/TiledLayer",
            "setCell",
            "(III)V",
            (column, row, tile_index),
        )
        .await
    }

    #[method(public)]
    async fn get_cell(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, column: i32, row: i32) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.color_game.TiledLayer::getCell({this:?}, {column}, {row})");

        let tiled_layer = Self::tiled_layer(jvm, &this).await?;
        jvm.invoke_virtual(
            &tiled_layer,
            "javax/microedition/lcdui/game/TiledLayer",
            "getCell",
            "(II)I",
            (column, row),
        )
        .await
    }

    #[method(public)]
    async fn get_columns(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.color_game.TiledLayer::getColumns({this:?})");

        let tiled_layer = Self::tiled_layer(jvm, &this).await?;
        jvm.invoke_virtual(&tiled_layer, "javax/microedition/lcdui/game/TiledLayer", "getColumns", "()I", ())
            .await
    }

    #[method(public)]
    async fn get_rows(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("com.siemens.mp.color_game.TiledLayer::getRows({this:?})");

        let tiled_layer = Self::tiled_layer(jvm, &this).await?;
        jvm.invoke_virtual(&tiled_layer, "javax/microedition/lcdui/game/TiledLayer", "getRows", "()I", ())
            .await
    }

    #[method(public)]
    async fn paint(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, g: ClassInstanceRef<Graphics>) -> JvmResult<()> {
        tracing::debug!("com.siemens.mp.color_game.TiledLayer::paint({this:?}, {g:?})");

        let tiled_layer = Self::tiled_layer(jvm, &this).await?;
        // The wrapped layer takes the position and visibility the app last set on this layer.
        let x: i32 = jvm
            .invoke_virtual(&this, "javax/microedition/lcdui/game/Layer", "getX", "()I", ())
            .await?;
        let y: i32 = jvm
            .invoke_virtual(&this, "javax/microedition/lcdui/game/Layer", "getY", "()I", ())
            .await?;
        let visible: bool = jvm
            .invoke_virtual(&this, "javax/microedition/lcdui/game/Layer", "isVisible", "()Z", ())
            .await?;
        let _: () = jvm
            .invoke_virtual(&tiled_layer, "javax/microedition/lcdui/game/Layer", "setPosition", "(II)V", (x, y))
            .await?;
        let _: () = jvm
            .invoke_virtual(&tiled_layer, "javax/microedition/lcdui/game/Layer", "setVisible", "(Z)V", (visible,))
            .await?;

        jvm.invoke_virtual(
            &tiled_layer,
            "javax/microedition/lcdui/game/TiledLayer",
            "paint",
            "(Ljavax/microedition/lcdui/Graphics;)V",
            (g,),
        )
        .await
    }

    async fn tiled_layer(jvm: &Jvm, this: &ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<MidpTiledLayer>> {
        jvm.get_field(
            this,
            "com/siemens/mp/color_game/TiledLayer",
            "tiledLayer",
            "Ljavax/microedition/lcdui/game/TiledLayer;",
        )
        .await
    }
}
