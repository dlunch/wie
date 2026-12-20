use encoding_rs::EUC_KR;

use wie_backend::{
    System,
    canvas::{Clip, Color, Rasterizer, TextAlignment, string_width},
};
use wie_util::Result;

use super::{Surface, rgb_array};
use crate::{
    library::{
        Context,
        memory::{cells, string},
    },
    media::{master_color, nearest_index},
};

#[derive(Clone, Copy)]
pub struct TextStyle {
    size: i32,
    fore: i32,
    back: i32,
    align: i32,
    style: i32,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            size: 2,
            fore: 3,
            back: 0,
            align: 0,
            style: 0,
        }
    }
}

pub async fn get_font(context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("GetFont()");

    Ok(context.library.graphics.font.size)
}

pub async fn get_font_style(context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("GetFontStyle()");

    Ok(context.library.graphics.font.style)
}

pub async fn get_font_align(context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("GetFontAlign()");

    Ok(context.library.graphics.font.align)
}

pub async fn get_font_color(context: &mut Context<'_>, colors: i32) -> Result<()> {
    tracing::debug!("GetFontColor({colors})");

    let colors = cells(context.vm, colors, 2)?;
    let font = context.library.graphics.font;
    context.vm.cells[colors].copy_from_slice(&[font.fore, font.back]);
    Ok(())
}

pub async fn get_font_width(context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("GetFontWidth()");

    Ok(font_metrics(context.library.graphics.font.size).0)
}

pub async fn get_font_height(context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("GetFontHeight()");

    Ok(font_metrics(context.library.graphics.font.size).1)
}

pub async fn set_font(context: &mut Context<'_>, size: i32) -> Result<()> {
    tracing::debug!("SetFont({size})");

    context.library.graphics.font.size = size;
    Ok(())
}

pub async fn set_str_font(context: &mut Context<'_>, size: i32) -> Result<()> {
    tracing::debug!("SetStrFont({size})");

    context.library.graphics.font.size = size;
    Ok(())
}

pub async fn set_font_style(context: &mut Context<'_>, style: i32) -> Result<()> {
    tracing::debug!("SetFontStyle({style})");

    context.library.graphics.font.style = style;
    Ok(())
}

pub async fn set_font_align(context: &mut Context<'_>, align: i32) -> Result<()> {
    tracing::debug!("SetFontAlign({align})");

    context.library.graphics.font.align = align;
    Ok(())
}

pub async fn set_str_align(context: &mut Context<'_>, align: i32) -> Result<()> {
    tracing::debug!("SetStrAlign({align})");

    context.library.graphics.font.align = align;
    Ok(())
}

pub async fn set_font_color(context: &mut Context<'_>, fore: i32, back: i32) -> Result<()> {
    tracing::debug!("SetFontColor({fore}, {back})");

    let font = &mut context.library.graphics.font;
    font.fore = fore;
    font.back = back;
    Ok(())
}

pub async fn set_str_color(context: &mut Context<'_>, fore: i32, back: i32) -> Result<()> {
    tracing::debug!("SetStrColor({fore}, {back})");

    let font = &mut context.library.graphics.font;
    font.fore = fore;
    font.back = back;
    Ok(())
}

pub async fn set_str_color_rgb(context: &mut Context<'_>, fore: i32, back: i32) -> Result<()> {
    tracing::debug!("SetStrColorRGB({fore}, {back})");

    let font = &mut context.library.graphics.font;
    font.fore = nearest_index(rgb_array(context.vm, fore)?);
    font.back = nearest_index(rgb_array(context.vm, back)?);
    Ok(())
}

pub async fn set_font_type(context: &mut Context<'_>, size: i32, fore: i32, back: i32, align: i32) -> Result<()> {
    tracing::debug!("SetFontType({size}, {fore}, {back}, {align})");

    let font = &mut context.library.graphics.font;
    font.size = size;
    font.fore = fore;
    font.back = back;
    font.align = align;
    Ok(())
}

pub async fn set_str_type(context: &mut Context<'_>, size: i32, fore: i32, back: i32, align: i32) -> Result<()> {
    tracing::debug!("SetStrType({size}, {fore}, {back}, {align})");

    let font = &mut context.library.graphics.font;
    font.size = size;
    font.fore = fore;
    font.back = back;
    font.align = align;
    Ok(())
}

pub async fn set_str_type_rgb(context: &mut Context<'_>, size: i32, fore: i32, back: i32, align: i32) -> Result<()> {
    tracing::debug!("SetStrTypeRGB({size}, {fore}, {back}, {align})");

    let font = &mut context.library.graphics.font;
    font.fore = nearest_index(rgb_array(context.vm, fore)?);
    font.back = nearest_index(rgb_array(context.vm, back)?);
    font.size = size;
    font.align = align;
    Ok(())
}

pub async fn get_str_width(context: &mut Context<'_>, string: i32) -> Result<i32> {
    tracing::debug!("GetStrWidth({string})");

    let text = EUC_KR.decode_without_bom_handling(self::string(context.vm, string)?).0;
    Ok(Text::measure(context.system, &text, context.library.graphics.font.size).width)
}

pub async fn draw_str(context: &mut Context<'_>, x: i32, y: i32, string: i32) -> Result<()> {
    tracing::debug!("DrawStr({x}, {y}, {string})");

    let style = context.library.graphics.font;
    draw_string(context, x, y, string, style, false)
}

pub async fn draw_str_solid(context: &mut Context<'_>, x: i32, y: i32, string: i32) -> Result<()> {
    tracing::debug!("DrawStrSolid({x}, {y}, {string})");

    let style = context.library.graphics.font;
    draw_string(context, x, y, string, style, true)
}

pub async fn draw_str2(context: &mut Context<'_>, x: i32, y: i32, string: i32, style: i32) -> Result<()> {
    tracing::debug!("DrawStr2({x}, {y}, {string}, {style})");

    let style = TextStyle {
        style,
        ..context.library.graphics.font
    };
    draw_string(context, x, y, string, style, false)
}

pub async fn draw_str_solid2(context: &mut Context<'_>, x: i32, y: i32, string: i32, style: i32) -> Result<()> {
    tracing::debug!("DrawStrSolid2({x}, {y}, {string}, {style})");

    let style = TextStyle {
        style,
        ..context.library.graphics.font
    };
    draw_string(context, x, y, string, style, true)
}

pub async fn draw_text(context: &mut Context<'_>, x: i32, y: i32, string: i32) -> Result<()> {
    tracing::debug!("DrawText({x}, {y}, {string})");

    let style = TextStyle {
        size: 2,
        ..context.library.graphics.font
    };
    draw_string(context, x, y, string, style, false)
}

pub async fn draw_text_solid(context: &mut Context<'_>, x: i32, y: i32, string: i32) -> Result<()> {
    tracing::debug!("DrawTextSolid({x}, {y}, {string})");

    let style = TextStyle {
        size: 2,
        ..context.library.graphics.font
    };
    draw_string(context, x, y, string, style, true)
}

#[allow(clippy::too_many_arguments)]
pub async fn draw_str_ex(
    context: &mut Context<'_>,
    x: i32,
    y: i32,
    string: i32,
    solid: i32,
    size: i32,
    fore: i32,
    back: i32,
    align: i32,
    style: i32,
) -> Result<()> {
    tracing::debug!("DrawStrEx({x}, {y}, {string}, {solid}, {size}, {fore}, {back}, {align}, {style})");

    let style = TextStyle {
        size,
        fore,
        back,
        align,
        style,
    };
    draw_string(context, x, y, string, style, solid != 0)
}

/// Draws string media at (`x`, `y`) aligned by `style`, filling its box with the back colour when `solid`.
fn draw_string(context: &mut Context<'_>, x: i32, y: i32, string: i32, style: TextStyle, solid: bool) -> Result<()> {
    let text = EUC_KR.decode_without_bom_handling(self::string(context.vm, string)?).0;
    let Text { width, height, pt } = Text::measure(context.system, &text, style.size);
    let x = x.saturating_sub(match style.align {
        1 => width / 2,
        2 => width,
        _ => 0,
    });
    let fore = master_color(style.fore)?;
    let graphics = &mut context.library.graphics;
    let clip = graphics.clip;
    let canvas = graphics.canvas();
    if solid && style.back != 4 {
        canvas.fill_rect(x, y, width as u32, height as u32, master_color(style.back)?, clip);
    }
    if fore.a != 0 {
        let font = context.system.platform().font();
        let mut text_canvas = TextCanvas {
            canvas,
            top: y,
            height,
            style: style.style,
            clip,
        };
        text_canvas.draw_text_sized(font, &text, x, y, TextAlignment::Left, fore, clip, pt);
        if style.style & 4 != 0 {
            let baseline = y.saturating_add(height - 1);
            canvas.draw_line(x, baseline, x.saturating_add(width.saturating_sub(1)), baseline, fore, clip);
        }
    }
    Ok(())
}

/// The rendered extent of a string in one of the SDK font sizes.
struct Text {
    width: i32,
    height: i32,
    pt: f32,
}

impl Text {
    fn measure(system: &System, text: &str, size: i32) -> Self {
        let (_, height) = font_metrics(size);
        let pt = height as f32 * 0.75;
        let width = string_width(system.platform().font(), text, pt).ceil() as i32;
        Self { width, height, pt }
    }
}

fn font_metrics(size: i32) -> (i32, i32) {
    match size {
        0 => (4, 6),
        1 => (6, 8),
        3 => (12, 24),
        4 => (8, 16),
        5 => (16, 32),
        _ => (6, 12),
    }
}

struct TextCanvas<'a> {
    canvas: &'a mut Surface,
    top: i32,
    height: i32,
    style: i32,
    clip: Clip,
}

impl Rasterizer for TextCanvas<'_> {
    fn width(&self) -> u32 {
        self.canvas.width()
    }
    fn height(&self) -> u32 {
        self.canvas.height()
    }
    fn write_sample(&mut self, x: i32, y: i32, color: Color, blend: bool) {
        let slant = if self.style & 2 != 0 {
            (self.height - (y - self.top)).max(0) / 4
        } else {
            0
        };
        for dx in 0..=i32::from(self.style & 1 != 0) {
            let x = x.saturating_add(slant + dx);
            if x >= self.clip.x && x < self.clip.x + self.clip.width as i32 {
                self.canvas.write_sample(x, y, color, blend);
            }
        }
    }
}
