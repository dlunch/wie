use alloc::{vec, vec::Vec};

use jvm::{Array, ClassInstanceRef, JavaChar, Jvm, Result as JvmResult};

use jvm_class_proto::{java_class, java_methods};
use rustjava_runtime::classes::java::lang::String;

use wie_backend::canvas::Clip;
use wie_jvm_support::WieJvmContext;
use wie_midp::classes::javax::microedition::lcdui::{Font as MidpFont, Graphics as MidpGraphics, Image as MidpImage};

use crate::classes::org::kwis::msp::lcdui::{Display, Font, Image};

// class org.kwis.msp.lcdui.Graphics
#[java_class(name = "org/kwis/msp/lcdui/Graphics", public)]
pub struct Graphics {
    #[field(private)]
    midpGraphics: ClassInstanceRef<MidpGraphics>,
    #[field(private)]
    alpha: i32,
    #[field(private)]
    strokeStyle: i32,
    #[field(private)]
    xorMode: bool,
}

#[allow(clippy::too_many_arguments)]
#[java_methods]
impl Graphics {
    #[method(constructor, private)]
    async fn init(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, display: ClassInstanceRef<Display>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::<init>({this:?})");

        let midp_display = Display::midp_display(jvm, &display).await?;
        let midp_graphics = jvm
            .new_class(
                "javax/microedition/lcdui/Graphics",
                "(Ljavax/microedition/lcdui/Display;)V",
                (midp_display,),
            )
            .await?;

        jvm.put_field(
            &this,
            "org/kwis/msp/lcdui/Graphics",
            "midpGraphics",
            "Ljavax/microedition/lcdui/Graphics;",
            midp_graphics,
        )
        .await?;
        jvm.put_field(&this, "org/kwis/msp/lcdui/Graphics", "alpha", "I", 255).await?;
        jvm.put_field(&this, "org/kwis/msp/lcdui/Graphics", "strokeStyle", "I", 0).await?;
        jvm.put_field(&this, "org/kwis/msp/lcdui/Graphics", "xorMode", "Z", false).await?;

        Ok(())
    }

    #[method(constructor, private)]
    async fn init_with_midp_graphics(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        midp_graphics: ClassInstanceRef<MidpGraphics>,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::<init>({this:?})");

        jvm.put_field(
            &this,
            "org/kwis/msp/lcdui/Graphics",
            "midpGraphics",
            "Ljavax/microedition/lcdui/Graphics;",
            midp_graphics,
        )
        .await?;
        jvm.put_field(&this, "org/kwis/msp/lcdui/Graphics", "alpha", "I", 255).await?;
        jvm.put_field(&this, "org/kwis/msp/lcdui/Graphics", "strokeStyle", "I", 0).await?;
        jvm.put_field(&this, "org/kwis/msp/lcdui/Graphics", "xorMode", "Z", false).await?;

        Ok(())
    }

    #[method(public)]
    async fn get_font(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<ClassInstanceRef<Font>> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getFont({this:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let midp_font: ClassInstanceRef<MidpFont> = jvm
            .invoke_virtual(
                &midp_graphics,
                "javax/microedition/lcdui/Graphics",
                "getFont",
                "()Ljavax/microedition/lcdui/Font;",
                (),
            )
            .await?;

        Ok(jvm
            .new_class("org/kwis/msp/lcdui/Font", "(Ljavax/microedition/lcdui/Font;)V", (midp_font,))
            .await?
            .into())
    }

    #[method(public)]
    async fn copy_area(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        dx: i32,
        dy: i32,
        sx: i32,
        sy: i32,
        w: i32,
        h: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::copyArea({this:?}, {dx}, {dy}, {sx}, {sy}, {w}, {h})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;

        // LEFT | TOP
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "copyArea",
            "(IIIIIII)V",
            (sx, sy, w, h, dx, dy, 4 | 16),
        )
        .await
    }

    #[method(public)]
    async fn set_color(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, color: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setColor({this:?}, {color})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "setColor", "(I)V", (color,))
            .await
    }

    #[method(name = "setColor", public)]
    async fn set_color_by_rgb(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, r: i32, g: i32, b: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setColor({this:?}, {r}, {g}, {b})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "setColor", "(III)V", (r, g, b))
            .await
    }

    #[method(public)]
    async fn set_font(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, font: ClassInstanceRef<Font>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setFont({this:?}, {font:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let midp_font = if font.is_null() {
            None.into()
        } else {
            Font::midp_font(jvm, &font).await?
        };

        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "setFont",
            "(Ljavax/microedition/lcdui/Font;)V",
            (midp_font,),
        )
        .await
    }

    #[method(public)]
    async fn set_alpha(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, alpha: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setAlpha({this:?}, {alpha})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "setXORMode", "(Z)V", (false,))
            .await?;
        // The MIDP compositor scales opacity to 0..=256, so 255 maps to fully opaque.
        let composite_alpha = alpha.clamp(0, 255);
        jvm.put_field(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "alpha",
            "I",
            composite_alpha + (composite_alpha >> 7),
        )
        .await?;
        jvm.put_field(&this, "org/kwis/msp/lcdui/Graphics", "alpha", "I", alpha).await?;
        jvm.put_field(&this, "org/kwis/msp/lcdui/Graphics", "xorMode", "Z", false).await?;

        Ok(())
    }

    #[method(public)]
    async fn fill_rect(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::fillRect({this:?}, {x}, {y}, {width}, {height})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "fillRect",
            "(IIII)V",
            (x, y, width, height),
        )
        .await
    }

    #[method(public)]
    async fn fill_round_rect(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        arc_width: i32,
        arc_height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::fillRoundRect({this:?}, {x}, {y}, {width}, {height}, {arc_width}, {arc_height})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "fillRoundRect",
            "(IIIIII)V",
            (x, y, width, height, arc_width, arc_height),
        )
        .await
    }

    #[method(public)]
    async fn fill_arc(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        start_angle: i32,
        arc_angle: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::fillArc({this:?}, {x}, {y}, {width}, {height}, {start_angle}, {arc_angle})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "fillArc",
            "(IIIIII)V",
            (x, y, width, height, start_angle, arc_angle),
        )
        .await
    }

    #[method(public)]
    async fn fill_polygon(
        _: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x_points: ClassInstanceRef<Array<i32>>,
        y_points: ClassInstanceRef<Array<i32>>,
    ) -> JvmResult<()> {
        tracing::warn!("stub org.kwis.msp.lcdui.Graphics::fillPolygon({this:?}, {x_points:?}, {y_points:?})");

        Ok(())
    }

    #[method(public)]
    async fn draw_line(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, x1: i32, y1: i32, x2: i32, y2: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::drawLine({this:?}, {x1}, {y1}, {x2}, {y2})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawLine",
            "(IIII)V",
            (x1, y1, x2, y2),
        )
        .await
    }

    #[method(public)]
    async fn draw_rect(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::drawRect({this:?}, {x}, {y}, {width}, {height})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawRect",
            "(IIII)V",
            (x, y, width, height),
        )
        .await
    }

    #[method(public)]
    async fn draw_round_rect(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        arc_width: i32,
        arc_height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::drawRoundRect({this:?}, {x}, {y}, {width}, {height}, {arc_width}, {arc_height})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawRoundRect",
            "(IIIIII)V",
            (x, y, width, height, arc_width, arc_height),
        )
        .await
    }

    #[method(public)]
    async fn draw_arc(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        start_angle: i32,
        arc_angle: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::drawArc({this:?}, {x}, {y}, {width}, {height}, {start_angle}, {arc_angle})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawArc",
            "(IIIIII)V",
            (x, y, width, height, start_angle, arc_angle),
        )
        .await
    }

    #[method(public)]
    async fn draw_polygon(
        _: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x_points: ClassInstanceRef<Array<i32>>,
        y_points: ClassInstanceRef<Array<i32>>,
    ) -> JvmResult<()> {
        tracing::warn!("stub org.kwis.msp.lcdui.Graphics::drawPolygon({this:?}, {x_points:?}, {y_points:?})");

        Ok(())
    }

    #[method(public)]
    async fn draw_char(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        ch: JavaChar,
        x: i32,
        y: i32,
        anchor: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::drawChar({this:?}, {ch:?}, {x}, {y}, {anchor})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawChar",
            "(CIII)V",
            (ch, x, y, anchor),
        )
        .await
    }

    #[method(public)]
    async fn draw_chars(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        chars: ClassInstanceRef<Array<JavaChar>>,
        offset: i32,
        length: i32,
        x: i32,
        y: i32,
        anchor: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::drawChars({this:?}, {chars:?}, {offset}, {length}, {x}, {y}, {anchor})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawChars",
            "([CIIIII)V",
            (chars, offset, length, x, y, anchor),
        )
        .await
    }

    #[method(public)]
    async fn draw_string(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        string: ClassInstanceRef<String>,
        x: i32,
        y: i32,
        anchor: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::drawString({this:?}, {string:?}, {x}, {y}, {anchor})");

        if string.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "string is null").await);
        }

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;

        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawString",
            "(Ljava/lang/String;III)V",
            (string, x, y, anchor),
        )
        .await
    }

    #[method(public)]
    async fn draw_substring(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        string: ClassInstanceRef<String>,
        offset: i32,
        len: i32,
        x: i32,
        y: i32,
        anchor: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::drawSubstring({this:?}, {string:?}, {offset}, {len}, {x}, {y}, {anchor})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;

        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawSubstring",
            "(Ljava/lang/String;IIIII)V",
            (string, offset, len, x, y, anchor),
        )
        .await
    }

    #[method(public)]
    async fn draw_image(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        image: ClassInstanceRef<Image>,
        x: i32,
        y: i32,
        anchor: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::drawImage({this:?}, {image:?}, {x}, {y}, {anchor})");

        if image.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "image is null").await);
        }

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let midp_image = Image::midp_image(jvm, &image).await?;

        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawImage",
            "(Ljavax/microedition/lcdui/Image;III)V",
            (midp_image, x, y, anchor),
        )
        .await
    }

    #[method(public)]
    async fn set_clip(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setClip({this:?}, {x}, {y}, {width}, {height})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "setClip",
            "(IIII)V",
            (x, y, width, height),
        )
        .await
    }

    #[method(public)]
    async fn clip_rect(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::clipRect({this:?}, {x}, {y}, {width}, {height})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "clipRect",
            "(IIII)V",
            (x, y, width, height),
        )
        .await
    }

    #[method(public)]
    async fn get_color(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getColor({this:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getColor", "()I", ())
            .await
    }

    #[method(public)]
    async fn get_blue_component(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getBlueComponent({this:?})");

        let color: i32 = jvm.invoke_virtual(&this, "org/kwis/msp/lcdui/Graphics", "getColor", "()I", ()).await?;
        Ok(color & 0xff)
    }

    #[method(public)]
    async fn get_gray_scale(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getGrayScale({this:?})");

        let color: i32 = jvm.invoke_virtual(&this, "org/kwis/msp/lcdui/Graphics", "getColor", "()I", ()).await?;
        Ok((((color >> 16) & 0xff) + ((color >> 8) & 0xff) + (color & 0xff)) / 3)
    }

    #[method(public)]
    async fn get_green_component(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getGreenComponent({this:?})");

        let color: i32 = jvm.invoke_virtual(&this, "org/kwis/msp/lcdui/Graphics", "getColor", "()I", ()).await?;
        Ok((color >> 8) & 0xff)
    }

    #[method(public)]
    async fn get_red_component(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getRedComponent({this:?})");

        let color: i32 = jvm.invoke_virtual(&this, "org/kwis/msp/lcdui/Graphics", "getColor", "()I", ()).await?;
        Ok((color >> 16) & 0xff)
    }

    #[method(public)]
    async fn get_stroke_style(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getStrokeStyle({this:?})");

        jvm.get_field(&this, "org/kwis/msp/lcdui/Graphics", "strokeStyle", "I").await
    }

    #[method(public)]
    async fn set_stroke_style(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, style: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setStrokeStyle({this:?}, {style})");

        if style != 0 && style != 1 {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "invalid stroke style").await);
        }

        jvm.put_field(&this, "org/kwis/msp/lcdui/Graphics", "strokeStyle", "I", style).await
    }

    #[method(public)]
    async fn get_clip_x(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getClipX({this:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getClipX", "()I", ())
            .await
    }

    #[method(public)]
    async fn get_clip_y(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getClipY({this:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getClipY", "()I", ())
            .await
    }

    #[method(public)]
    async fn get_clip_width(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getClipWidth({this:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getClipWidth", "()I", ())
            .await
    }

    #[method(public)]
    async fn get_clip_height(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getClipHeight({this:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getClipHeight", "()I", ())
            .await
    }

    #[method(public)]
    async fn get_translate_x(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getTranslateX({this:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getTranslateX", "()I", ())
            .await
    }

    #[method(public)]
    async fn get_translate_y(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getTranslateY({this:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getTranslateY", "()I", ())
            .await
    }

    #[method(public)]
    async fn translate(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::translate({this:?}, {x}, {y})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "translate", "(II)V", (x, y))
            .await
    }

    #[method(public)]
    async fn set_pixel(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setPixel({this:?}, {x}, {y})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "drawLine", "(IIII)V", (x, y, x, y))
            .await
    }

    #[method(name = "setRGBPixels", public)]
    async fn set_rgb_pixels(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        rgb_pixels: ClassInstanceRef<Array<i32>>,
        offset: i32,
        bpl: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setRGBPixels({this:?}, {x}, {y}, {width}, {height}, {rgb_pixels:?}, {offset}, {bpl})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;

        jvm.invoke_virtual(
            &midp_graphics,
            "javax/microedition/lcdui/Graphics",
            "drawRGB",
            "([IIIIIIIZ)V",
            (rgb_pixels, offset, bpl / 4, x, y, width, height, false),
        )
        .await
    }

    #[method(public)]
    async fn set_gray_scale(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, value: i32) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::SetGrayScale({this:?}, {value})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        jvm.invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "setGrayScale", "(I)V", (value,))
            .await
    }

    #[method(name = "setXORMode", public)]
    async fn set_xor_mode(jvm: &Jvm, _context: &mut WieJvmContext, this: ClassInstanceRef<Self>, xor_mode: bool) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::setXORMode({this:?}, {xor_mode})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "setXORMode", "(Z)V", (xor_mode,))
            .await?;
        if xor_mode {
            jvm.put_field(&midp_graphics, "javax/microedition/lcdui/Graphics", "alpha", "I", 256)
                .await?;
        }
        jvm.put_field(&this, "org/kwis/msp/lcdui/Graphics", "xorMode", "Z", xor_mode).await
    }

    #[method(public)]
    async fn get_pixel(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>, x: i32, y: i32) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getPixel({this:?}, {x}, {y})");

        let mut midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let image = MidpGraphics::image(jvm, &mut midp_graphics).await?;
        let backend_image = MidpImage::image(jvm, &image).await?;
        let translate_x: i32 = jvm
            .invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getTranslateX", "()I", ())
            .await?;
        let translate_y: i32 = jvm
            .invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "getTranslateY", "()I", ())
            .await?;
        let Some(x) = x.checked_add(translate_x) else {
            return Ok(0);
        };
        let Some(y) = y.checked_add(translate_y) else {
            return Ok(0);
        };
        if x < 0 || y < 0 || x as u32 >= backend_image.width() || y as u32 >= backend_image.height() {
            return Ok(0);
        }

        let color = backend_image.get_pixel(x, y);
        Ok(((color.r as i32) << 16) | ((color.g as i32) << 8) | color.b as i32)
    }

    #[method(public)]
    async fn get_pixels(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        pixels: ClassInstanceRef<Array<i8>>,
        offset: i32,
        bytes_per_line: i32,
    ) -> JvmResult<()> {
        let mut graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let image = MidpGraphics::image(jvm, &mut graphics).await?;
        let target = MidpImage::pixel_buffer(jvm, &image).await?;
        let pixel_size = size_of::<u16>();
        if target.stride.checked_div(target.width) != Some(pixel_size as i32) {
            tracing::warn!(
                "stub org.kwis.msp.lcdui.Graphics::getPixels({this:?}, {x}, {y}, {width}, {height}, {pixels:?}, {offset}, {bytes_per_line})"
            );
            return Ok(());
        }

        tracing::debug!("org.kwis.msp.lcdui.Graphics::getPixels({this:?}, {x}, {y}, {width}, {height}, {pixels:?}, {offset}, {bytes_per_line})");
        if pixels.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "pixels is null").await);
        }
        if width <= 0 || height <= 0 {
            return Ok(());
        }
        let translate_x: i32 = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "getTranslateX", "()I", ())
            .await?;
        let translate_y: i32 = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "getTranslateY", "()I", ())
            .await?;
        let x = i64::from(x) + i64::from(translate_x);
        let y = i64::from(y) + i64::from(translate_y);
        if x < 0 || y < 0 || x + i64::from(width) > i64::from(target.width) || y + i64::from(height) > i64::from(target.height) {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "region exceeds image bounds").await);
        }

        for row in 0..height {
            let source = (y as usize + row as usize) * target.stride as usize + x as usize * pixel_size;
            let destination = i64::from(offset) + i64::from(row) * i64::from(bytes_per_line);
            let bytes: Vec<i8> = jvm.load_array(&target.pixels, source, width as usize * pixel_size).await?;
            jvm.store_array(&pixels, usize::try_from(destination).unwrap_or(usize::MAX), bytes)
                .await?;
        }

        Ok(())
    }

    #[method(public)]
    async fn set_pixels(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        pixels: ClassInstanceRef<Array<i8>>,
        offset: i32,
        bytes_per_line: i32,
    ) -> JvmResult<()> {
        let mut graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let image = MidpGraphics::image(jvm, &mut graphics).await?;
        let target = MidpImage::pixel_buffer(jvm, &image).await?;
        let pixel_size = size_of::<u16>();
        if target.stride.checked_div(target.width) != Some(pixel_size as i32) {
            tracing::warn!(
                "stub org.kwis.msp.lcdui.Graphics::setPixels({this:?}, {x}, {y}, {width}, {height}, {pixels:?}, {offset}, {bytes_per_line})"
            );
            return Ok(());
        }

        tracing::debug!("org.kwis.msp.lcdui.Graphics::setPixels({this:?}, {x}, {y}, {width}, {height}, {pixels:?}, {offset}, {bytes_per_line})");
        if pixels.is_null() {
            return Err(jvm.exception("java/lang/NullPointerException", "pixels is null").await);
        }
        let translate_x: i32 = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "getTranslateX", "()I", ())
            .await?;
        let translate_y: i32 = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "getTranslateY", "()I", ())
            .await?;
        let x = x.saturating_add(translate_x);
        let y = y.saturating_add(translate_y);
        let region = MidpGraphics::clip(jvm, &graphics)
            .await?
            .intersect(&Clip {
                x: 0,
                y: 0,
                width: target.width as _,
                height: target.height as _,
            })
            .intersect(&Clip {
                x,
                y,
                width: width.max(0) as _,
                height: height.max(0) as _,
            });
        if region.width == 0 {
            return Ok(());
        }

        for row in region.y..region.y + region.height as i32 {
            let source = i64::from(offset) + i64::from(row - y) * i64::from(bytes_per_line) + i64::from(region.x - x) * pixel_size as i64;
            let bytes: Vec<i8> = jvm
                .load_array(&pixels, usize::try_from(source).unwrap_or(usize::MAX), region.width as usize * pixel_size)
                .await?;
            let destination = row as usize * target.stride as usize + region.x as usize * pixel_size;
            jvm.store_array(&target.pixels, destination, bytes).await?;
        }

        Ok(())
    }

    #[method(public)]
    async fn reset(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::reset({this:?})");

        let midp_graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let _: () = jvm
            .invoke_virtual(&midp_graphics, "javax/microedition/lcdui/Graphics", "reset", "()V", ())
            .await?;
        jvm.put_field(&this, "org/kwis/msp/lcdui/Graphics", "alpha", "I", 255).await?;
        jvm.put_field(&this, "org/kwis/msp/lcdui/Graphics", "strokeStyle", "I", 0).await?;
        jvm.put_field(&this, "org/kwis/msp/lcdui/Graphics", "xorMode", "Z", false).await?;

        Ok(())
    }

    #[method(public)]
    async fn get_alpha(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<i32> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getAlpha({this:?})");

        jvm.get_field(&this, "org/kwis/msp/lcdui/Graphics", "alpha", "I").await
    }

    #[method(name = "isXORMode", public)]
    async fn is_xor_mode(jvm: &Jvm, _: &mut WieJvmContext, this: ClassInstanceRef<Self>) -> JvmResult<bool> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::isXORMode({this:?})");

        jvm.get_field(&this, "org/kwis/msp/lcdui/Graphics", "xorMode", "Z").await
    }

    #[method(public)]
    async fn encode_image(
        jvm: &Jvm,
        _context: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> JvmResult<ClassInstanceRef<Array<i8>>> {
        tracing::warn!("stub org.kwis.msp.lcdui.Graphics::encodeImage({this:?}, {x}, {y}, {width}, {height})");

        if width <= 0 || height <= 0 {
            return Ok(jvm.instantiate_array("B", 0).await?.into());
        }

        let w = width as u32;
        let h = height as u32;

        // Each BMP row is padded to a multiple of 4 bytes
        let row_stride = (w * 3).div_ceil(4) * 4; // 24bpp (3 bytes per pixel)
        let image_size = row_stride * h;
        let header_size = 14 + 40; // BITMAPFILEHEADER (14) + BITMAPINFOHEADER (40)
        let file_size = header_size as u32 + image_size;

        let mut result = vec![0u8; file_size as usize];

        // BITMAPFILEHEADER
        result[0] = b'B';
        result[1] = b'M';
        result[2..6].copy_from_slice(&(file_size).to_le_bytes());
        // reserved1 (2 bytes) + reserved2 (2 bytes) already zero
        result[10..14].copy_from_slice(&(header_size as u32).to_le_bytes()); // pixel data offset

        // BITMAPINFOHEADER
        result[14..18].copy_from_slice(&(40u32).to_le_bytes()); // DIB header size
        result[18..22].copy_from_slice(&width.to_le_bytes()); // width (i32)
        result[22..26].copy_from_slice(&height.to_le_bytes()); // height (i32), positive = bottom-up
        result[26..28].copy_from_slice(&(1u16).to_le_bytes()); // planes
        result[28..30].copy_from_slice(&(24u16).to_le_bytes()); // bits per pixel
        result[30..34].copy_from_slice(&(0u32).to_le_bytes()); // compression = BI_RGB
        result[34..38].copy_from_slice(&image_size.to_le_bytes()); // image size
        result[38..42].copy_from_slice(&(2835u32).to_le_bytes()); // X pixels per meter (72 DPI)
        result[42..46].copy_from_slice(&(2835u32).to_le_bytes()); // Y pixels per meter (72 DPI)
        result[46..50].copy_from_slice(&(0u32).to_le_bytes()); // colors used
        result[50..54].copy_from_slice(&(0u32).to_le_bytes()); // important colors

        // TODO: fill in pixel data

        // Return as Java byte array
        let data_array = jvm.instantiate_array("B", result.len()).await?;
        data_array.as_array_instance().unwrap().write(0, &result)?;

        Ok(data_array.into())
    }

    #[method(name = "getRGBPixels", public)]
    async fn get_rgb_pixels(
        jvm: &Jvm,
        _: &mut WieJvmContext,
        this: ClassInstanceRef<Self>,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        pixels: ClassInstanceRef<Array<i32>>,
        offset: i32,
        bpl: i32,
    ) -> JvmResult<()> {
        tracing::debug!("org.kwis.msp.lcdui.Graphics::getRGBPixels({this:?}, {x}, {y}, {width}, {height}, {pixels:?}, {offset}, {bpl})");

        let mut graphics: ClassInstanceRef<MidpGraphics> = jvm
            .get_field(
                &this,
                "org/kwis/msp/lcdui/Graphics",
                "midpGraphics",
                "Ljavax/microedition/lcdui/Graphics;",
            )
            .await?;
        let image = MidpGraphics::image(jvm, &mut graphics).await?;
        let translate_x: i32 = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "getTranslateX", "()I", ())
            .await?;
        let translate_y: i32 = jvm
            .invoke_virtual(&graphics, "javax/microedition/lcdui/Graphics", "getTranslateY", "()I", ())
            .await?;
        let (Some(x), Some(y)) = (x.checked_add(translate_x), y.checked_add(translate_y)) else {
            return Err(jvm.exception("java/lang/IllegalArgumentException", "region exceeds image bounds").await);
        };
        let scanlength = bpl / 4;
        let _: () = jvm
            .invoke_virtual(
                &image,
                "javax/microedition/lcdui/Image",
                "getRGB",
                "([IIIIIII)V",
                (pixels.clone(), offset, scanlength, x, y, width, height),
            )
            .await?;
        if width <= 0 || height <= 0 {
            return Ok(());
        }
        for row in 0..height {
            let destination = i64::from(offset) + i64::from(row) * i64::from(scanlength);
            let mut colors: Vec<i32> = jvm.load_array(&pixels, destination as _, width as _).await?;
            for color in &mut colors {
                *color &= 0x00ffffff;
            }
            jvm.store_array(&pixels, destination as _, colors).await?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod test {
    use alloc::boxed::Box;

    use jvm::{ClassInstanceRef, JavaError};
    use rustjava_runtime::classes::java::lang::String;
    use test_utils::run_jvm_test;
    use wie_backend::canvas::Rgb565Pixel;
    use wie_midp::classes::javax::microedition::lcdui::{Display, Graphics as MidpGraphics};
    use wie_util::Result;

    use crate::{
        classes::org::kwis::msp::lcdui::{Font, Image},
        get_protos,
    };

    use super::Graphics;

    #[test]
    fn test_copy_area() -> Result<()> {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), get_protos().into()]), |jvm| async move {
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static("org/kwis/msp/lcdui/Image", "createImage", "(II)Lorg/kwis/msp/lcdui/Image;", (4, 2))
                .await?;

            let graphics: ClassInstanceRef<Graphics> = jvm
                .invoke_virtual(&image, "org/kwis/msp/lcdui/Image", "getGraphics", "()Lorg/kwis/msp/lcdui/Graphics;", ())
                .await?;

            let colors = [0xff0000, 0x00ff00, 0x0000ff, 0x000000, 0xffff00, 0x00ffff, 0xff00ff, 0x000000];
            for (x, color) in colors.into_iter().enumerate() {
                let _: () = jvm
                    .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setColor", "(I)V", (color,))
                    .await?;
                let _: () = jvm
                    .invoke_virtual(
                        &graphics,
                        "org/kwis/msp/lcdui/Graphics",
                        "fillRect",
                        "(IIII)V",
                        ((x % 4) as i32, (x / 4) as i32, 1, 1),
                    )
                    .await?;
            }

            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "copyArea", "(IIIIII)V", (1, 0, 0, 0, 3, 1))
                .await?;

            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "translate", "(II)V", (1, 0))
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setClip", "(IIII)V", (0, 0, 0, 0))
                .await?;
            let output = jvm.instantiate_array("I", 7).await?;
            jvm.store_array(&output, 0, [-1i32; 7]).await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics,
                    "org/kwis/msp/lcdui/Graphics",
                    "getRGBPixels",
                    "(IIII[III)V",
                    (0, 0, 2, 2, output.clone(), 1, 12),
                )
                .await?;
            assert_eq!(
                jvm.load_array::<i32>(&output, 0, 7).await?,
                [-1, 0xff0000, 0x00ff00, -1, 0x00ffff, 0xff00ff, -1]
            );

            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setClip", "(IIII)V", (-1, 0, 4, 2))
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics,
                    "org/kwis/msp/lcdui/Graphics",
                    "setRGBPixels",
                    "(IIII[III)V",
                    (-1, 0, 2, 2, output.clone(), 1, 12),
                )
                .await?;
            let _: () = jvm
                .invoke_virtual(
                    &graphics,
                    "org/kwis/msp/lcdui/Graphics",
                    "getRGBPixels",
                    "(IIII[III)V",
                    (-1, 0, 2, 2, output.clone(), 1, 12),
                )
                .await?;
            assert_eq!(
                jvm.load_array::<i32>(&output, 0, 7).await?,
                [-1, 0xff0000, 0x00ff00, -1, 0x00ffff, 0xff00ff, -1]
            );

            Ok(())
        })
    }

    #[test]
    fn test_get_pixel_reads_the_backing_image_and_follows_translation() -> Result<()> {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), get_protos().into()]), |jvm| async move {
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static("org/kwis/msp/lcdui/Image", "createImage", "(II)Lorg/kwis/msp/lcdui/Image;", (2, 1))
                .await?;
            let graphics: ClassInstanceRef<Graphics> = jvm
                .invoke_virtual(&image, "org/kwis/msp/lcdui/Image", "getGraphics", "()Lorg/kwis/msp/lcdui/Graphics;", ())
                .await?;

            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setColor", "(I)V", (0x123456,))
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "fillRect", "(IIII)V", (0, 0, 1, 1))
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setColor", "(I)V", (0x654321,))
                .await?;
            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "fillRect", "(IIII)V", (1, 0, 1, 1))
                .await?;

            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getPixel", "(II)I", (0, 0))
                    .await?,
                0x123456
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getPixel", "(II)I", (-1, 0))
                    .await?,
                0
            );

            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "translate", "(II)V", (1, 0))
                .await?;

            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getPixel", "(II)I", (0, 0))
                    .await?,
                0x654321
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getPixel", "(II)I", (1, 0))
                    .await?,
                0
            );

            Ok(())
        })
    }

    #[test]
    fn test_get_pixels_copies_rgb565_rows_and_checks_bounds() -> Result<()> {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), get_protos().into()]), |jvm| async move {
            let screen = Display::screen_buffer::<Rgb565Pixel>(&jvm).await?;
            let midp: ClassInstanceRef<MidpGraphics> = jvm
                .get_static_field(
                    "javax/microedition/lcdui/Display",
                    "screenGraphics",
                    "Ljavax/microedition/lcdui/Graphics;",
                )
                .await?;
            let class = "org/kwis/msp/lcdui/Graphics";
            let java = jvm.new_class(class, "(Ljavax/microedition/lcdui/Graphics;)V", (midp,)).await?;
            for (x, color) in [(1, 0x0000ff), (2, 0xff0000)] {
                let _: () = jvm.invoke_virtual(&java, class, "setColor", "(I)V", (color,)).await?;
                let _: () = jvm.invoke_virtual(&java, class, "fillRect", "(IIII)V", (x, 1, 1, 1)).await?;
            }
            let _: () = jvm.invoke_virtual(&java, class, "translate", "(II)V", (1, 0)).await?;
            let _: () = jvm.invoke_virtual(&java, class, "setClip", "(IIII)V", (1, 1, 1, 1)).await?;
            let bytes = jvm.instantiate_array("B", 12).await?;
            jvm.invoke_virtual::<_, ()>(&java, class, "getPixels", "(IIII[BII)V", (0, 0, 2, 2, bytes.clone(), 1, 6))
                .await?;
            let read = jvm.load_array::<i8>(&bytes, 0, 12).await?;
            assert_eq!(read, [0, -1, -1, -1, -1, 0, 0, 31, 0, 0, -8, 0]);
            for (x, offset, expected) in [
                (screen.width - 2, 1, "java/lang/IllegalArgumentException"),
                (0, 3, "java/lang/ArrayIndexOutOfBoundsException"),
            ] {
                let result = jvm
                    .invoke_virtual::<_, ()>(&java, class, "getPixels", "(IIII[BII)V", (x, 0, 2, 2, bytes.clone(), offset, 6))
                    .await;
                let Err(JavaError::JavaException(exception)) = result else {
                    panic!("expected {expected}")
                };
                assert_eq!(exception.class_definition().name(), expected);
            }
            Ok(())
        })
    }

    #[test]
    fn test_set_pixels_writes_rgb565_rows_within_clip() -> Result<()> {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), get_protos().into()]), |jvm| async move {
            Display::screen_buffer::<Rgb565Pixel>(&jvm).await?;
            let midp: ClassInstanceRef<MidpGraphics> = jvm
                .get_static_field(
                    "javax/microedition/lcdui/Display",
                    "screenGraphics",
                    "Ljavax/microedition/lcdui/Graphics;",
                )
                .await?;
            let class = "org/kwis/msp/lcdui/Graphics";
            let java = jvm.new_class(class, "(Ljavax/microedition/lcdui/Graphics;)V", (midp,)).await?;
            let _: () = jvm.invoke_virtual(&java, class, "translate", "(II)V", (1, 0)).await?;
            let _: () = jvm.invoke_virtual(&java, class, "setClip", "(IIII)V", (1, 0, 1, 2)).await?;
            let source = jvm.instantiate_array("B", 12).await?;
            jvm.store_array(&source, 1, [31i8, 0, 0, -8, 0, 0, 31, 0, -32, 7]).await?;
            jvm.invoke_virtual::<_, ()>(&java, class, "setPixels", "(IIII[BII)V", (0, 0, 2, 2, source, 1, 6))
                .await?;

            let read = jvm.instantiate_array("B", 8).await?;
            jvm.invoke_virtual::<_, ()>(&java, class, "getPixels", "(IIII[BII)V", (0, 0, 2, 2, read.clone(), 0, 4))
                .await?;
            assert_eq!(jvm.load_array::<i8>(&read, 0, 8).await?, [-1, -1, 0, -8, -1, -1, -32, 7]);
            Ok(())
        })
    }

    #[test]
    fn test_null_text_and_font_arguments() -> Result<()> {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), get_protos().into()]), |jvm| async move {
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static("org/kwis/msp/lcdui/Image", "createImage", "(II)Lorg/kwis/msp/lcdui/Image;", (1, 1))
                .await?;
            let graphics: ClassInstanceRef<Graphics> = jvm
                .invoke_virtual(&image, "org/kwis/msp/lcdui/Image", "getGraphics", "()Lorg/kwis/msp/lcdui/Graphics;", ())
                .await?;
            let string: ClassInstanceRef<String> = None.into();

            let font: ClassInstanceRef<Font> = None.into();
            let _: () = jvm
                .invoke_virtual(
                    &graphics,
                    "org/kwis/msp/lcdui/Graphics",
                    "setFont",
                    "(Lorg/kwis/msp/lcdui/Font;)V",
                    (font,),
                )
                .await?;
            let font: ClassInstanceRef<Font> = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "getFont", "()Lorg/kwis/msp/lcdui/Font;", ())
                .await?;
            assert!(!Font::midp_font(&jvm, &font).await?.is_null());

            assert!(
                jvm.invoke_virtual::<_, ()>(
                    &graphics,
                    "org/kwis/msp/lcdui/Graphics",
                    "drawString",
                    "(Ljava/lang/String;III)V",
                    (string, 0, 0, 0)
                )
                .await
                .is_err()
            );

            Ok(())
        })
    }

    #[test]
    fn test_alpha_stroke_xor_and_reset_state() -> Result<()> {
        run_jvm_test(Box::new([wie_midp::get_protos().into(), get_protos().into()]), |jvm| async move {
            let image: ClassInstanceRef<Image> = jvm
                .invoke_static("org/kwis/msp/lcdui/Image", "createImage", "(II)Lorg/kwis/msp/lcdui/Image;", (2, 2))
                .await?;
            let graphics: ClassInstanceRef<Graphics> = jvm
                .invoke_virtual(&image, "org/kwis/msp/lcdui/Image", "getGraphics", "()Lorg/kwis/msp/lcdui/Graphics;", ())
                .await?;

            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getAlpha", "()I", ())
                    .await?,
                255
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getStrokeStyle", "()I", ())
                    .await?,
                0
            );
            assert!(
                !jvm.invoke_virtual::<_, bool>(&graphics, "org/kwis/msp/lcdui/Graphics", "isXORMode", "()Z", ())
                    .await?
            );

            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setStrokeStyle", "(I)V", (1,))
                .await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getStrokeStyle", "()I", ())
                    .await?,
                1
            );
            assert!(
                jvm.invoke_virtual::<_, ()>(&graphics, "org/kwis/msp/lcdui/Graphics", "setStrokeStyle", "(I)V", (2,))
                    .await
                    .is_err()
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getStrokeStyle", "()I", ())
                    .await?,
                1
            );

            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setXORMode", "(Z)V", (true,))
                .await?;
            assert!(
                jvm.invoke_virtual::<_, bool>(&graphics, "org/kwis/msp/lcdui/Graphics", "isXORMode", "()Z", ())
                    .await?
            );
            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setAlpha", "(I)V", (0,))
                .await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getAlpha", "()I", ())
                    .await?,
                0
            );
            assert!(
                !jvm.invoke_virtual::<_, bool>(&graphics, "org/kwis/msp/lcdui/Graphics", "isXORMode", "()Z", ())
                    .await?
            );
            let class = "org/kwis/msp/lcdui/Graphics";
            let _: () = jvm.invoke_virtual(&graphics, class, "setXORMode", "(Z)V", (false,)).await?;
            let _: () = jvm.invoke_virtual(&graphics, class, "fillRect", "(IIII)V", (0, 0, 1, 1)).await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, class, "getPixel", "(II)I", (0, 0)).await?,
                0xffffff
            );
            let _: () = jvm.invoke_virtual(&graphics, class, "setAlpha", "(I)V", (128,)).await?;
            assert_eq!(jvm.invoke_virtual::<_, i32>(&graphics, class, "getAlpha", "()I", ()).await?, 128);
            let _: () = jvm.invoke_virtual(&graphics, class, "fillRect", "(IIII)V", (0, 0, 1, 1)).await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, class, "getPixel", "(II)I", (0, 0)).await?,
                0x7e7e7e
            );

            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setColor", "(I)V", (0x123456,))
                .await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getRedComponent", "()I", ())
                    .await?,
                0x12
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getGreenComponent", "()I", ())
                    .await?,
                0x34
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getBlueComponent", "()I", ())
                    .await?,
                0x56
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getGrayScale", "()I", ())
                    .await?,
                0x34
            );

            let _: () = jvm
                .invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "setStrokeStyle", "(I)V", (1,))
                .await?;
            let _: () = jvm.invoke_virtual(&graphics, class, "setAlpha", "(I)V", (0,)).await?;
            let _: () = jvm.invoke_virtual(&graphics, class, "setXORMode", "(Z)V", (true,)).await?;
            let _: () = jvm.invoke_virtual(&graphics, class, "drawLine", "(IIII)V", (0, 1, 0, 1)).await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, class, "getPixel", "(II)I", (0, 1)).await?,
                0xedcba9
            );
            let _: () = jvm.invoke_virtual(&graphics, class, "setAlpha", "(I)V", (0,)).await?;
            let _: () = jvm.invoke_virtual(&graphics, "org/kwis/msp/lcdui/Graphics", "reset", "()V", ()).await?;
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getColor", "()I", ())
                    .await?,
                0
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getAlpha", "()I", ())
                    .await?,
                255
            );
            assert_eq!(
                jvm.invoke_virtual::<_, i32>(&graphics, "org/kwis/msp/lcdui/Graphics", "getStrokeStyle", "()I", ())
                    .await?,
                0
            );
            assert!(
                !jvm.invoke_virtual::<_, bool>(&graphics, "org/kwis/msp/lcdui/Graphics", "isXORMode", "()Z", ())
                    .await?
            );

            let _: () = jvm.invoke_virtual(&graphics, class, "fillRect", "(IIII)V", (1, 0, 1, 1)).await?;
            assert_eq!(jvm.invoke_virtual::<_, i32>(&graphics, class, "getPixel", "(II)I", (1, 0)).await?, 0);

            Ok(())
        })
    }
}
