use core::mem::{replace, size_of};

use bytemuck::{Pod, Zeroable};

use wie_backend::canvas::{Canvas, Clip, Color, ImageBufferCanvas};
use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, read_generic, write_generic};

use crate::{
    Context, Method, Object, allocate,
    bitmap::{Bitmap, Dib},
    display::Display,
    sdk::{Rect, SUCCESS},
    shell::Shell,
};

const CLIPPING_NONE: u8 = 0;
const CLIPPING_RECT: u8 = 1;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Graphics {
    object: Object,
    color: u32,
    fill_color: u32,
    fill: u32,
    clip: ClipShape,
    destination: u32,
}

// AEEClip, read up to the rectangle member of its shape union.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ClipShape {
    kind: u8,
    padding: [u8; 3],
    rect: Rect,
}

// AEELine
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Line {
    sx: i16,
    sy: i16,
    ex: i16,
    ey: i16,
}

// AEECircle
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Circle {
    cx: i16,
    cy: i16,
    r: i16,
}

// AEEEllipse
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Ellipse {
    cx: i16,
    cy: i16,
    wx: i16,
    wy: i16,
}

struct Pen {
    outline: Color,
    fill: Option<Color>,
}

pub fn new(core: &mut ArmCore, vt: u32, display: u32) -> Result<u32> {
    // A new IGraphics renders to the screen bitmap and holds a reference to its destination.
    let destination = read_generic::<Display, _>(core, display)?.device;
    let address = allocate(
        core,
        Graphics {
            object: Object { vt, refs: 1 },
            color: 0,
            fill_color: 0,
            fill: 0,
            clip: Zeroable::zeroed(),
            destination,
        },
    )?;
    Bitmap::retain(core, destination)?;
    Ok(address)
}

impl Graphics {
    fn draw(core: &mut ArmCore, this: u32, paint: impl FnOnce(&mut dyn Canvas, Clip, Pen)) -> Result<u32> {
        let graphics: Graphics = read_generic(core, this)?;
        let dib: Dib = read_generic(core, graphics.destination)?;
        let mut canvas = ImageBufferCanvas::new(dib.image(core)?);
        let clip = match graphics.clip.kind {
            CLIPPING_RECT => graphics.clip.rect.into(),
            _ => Clip {
                x: 0,
                y: 0,
                width: dib.width.into(),
                height: dib.height.into(),
            },
        };
        // Colors keep the RGBVAL byte order, with alpha in the low byte.
        let color = |value: u32| {
            let [_, r, g, b] = value.to_le_bytes();
            Color { a: 255, r, g, b }
        };
        let pen = Pen {
            outline: color(graphics.color),
            fill: (graphics.fill != 0).then(|| color(graphics.fill_color)),
        };
        paint(&mut canvas, clip, pen);
        dib.write_image(core, canvas.image())?;
        Ok(SUCCESS)
    }
}

fn paint_ellipse(canvas: &mut dyn Canvas, clip: Clip, pen: Pen, (cx, cy): (i16, i16), (rx, ry): (i16, i16)) {
    let x = i32::from(cx) - i32::from(rx);
    let y = i32::from(cy) - i32::from(ry);
    // The rasterizer's extent counts pixels inclusively, so a radius r spans 2r + 1 pixels.
    let width = rx.max(0) as u32 * 2 + 1;
    let height = ry.max(0) as u32 * 2 + 1;
    if let Some(fill) = pen.fill {
        canvas.fill_arc(x, y, width, height, 0, 360, fill, clip);
    }
    canvas.draw_arc(x, y, width, height, 0, 360, pen.outline, clip);
}

pub const METHODS: &[Method] = methods![
    add_ref,
    release,
    set_background,
    get_background,
    set_color,
    get_color,
    set_fill_mode,
    get_fill_mode,
    set_fill_color,
    get_fill_color,
    set_point_size,
    get_point_size,
    set_clip,
    get_clip,
    set_viewport,
    get_viewport,
    clear_viewport,
    set_paint_mode,
    get_paint_mode,
    get_color_depth,
    draw_point,
    draw_line,
    draw_rect,
    draw_circle,
    draw_arc,
    draw_pie,
    draw_ellipse,
    draw_triangle,
    draw_polygon,
    draw_polyline,
    clear_rect,
    enable_double_buffer,
    update,
    translate,
    pan,
    stretch_blt,
    set_algorithm_hint,
    get_algorithm_hint,
    set_destination,
    get_destination,
    set_stroke_style,
    get_stroke_style,
    draw_elliptical_arc,
    draw_round_rectangle,
];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IGRAPHICS_AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IGRAPHICS_Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        let graphics: Graphics = read_generic(core, this)?;
        Bitmap::release(core, graphics.destination)?;
        Allocator::free(core, this, size_of::<Graphics>() as u32)?;
    }
    Ok(refs)
}

stub!(set_background, "IGRAPHICS_SetBackground", (this, red, green, blue), 0);

stub!(get_background, "IGRAPHICS_GetBackground", (this, red, green, blue));

async fn set_color(core: &mut ArmCore, _: &mut Context, this: u32, red: u32, green: u32, blue: u32, alpha: u32) -> Result<u32> {
    tracing::debug!("IGRAPHICS_SetColor({this:#x}, {red:#x}, {green:#x}, {blue:#x}, {alpha:#x})");
    let mut graphics: Graphics = read_generic(core, this)?;
    let value = u32::from_le_bytes([alpha as u8, red as u8, green as u8, blue as u8]);
    let old = replace(&mut graphics.color, value);
    write_generic(core, this, graphics)?;
    Ok(old)
}

stub!(get_color, "IGRAPHICS_GetColor", (this, red, green, blue, alpha));

async fn set_fill_mode(core: &mut ArmCore, _: &mut Context, this: u32, enabled: u32) -> Result<u32> {
    tracing::debug!("IGRAPHICS_SetFillMode({this:#x}, {enabled:#x})");
    let mut graphics: Graphics = read_generic(core, this)?;
    // Values other than TRUE turn the fill mode off.
    graphics.fill = u32::from(enabled == 1);
    write_generic(core, this, graphics)?;
    Ok(graphics.fill)
}

async fn get_fill_mode(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IGRAPHICS_GetFillMode({this:#x})");
    Ok(read_generic::<Graphics, _>(core, this)?.fill)
}

async fn set_fill_color(core: &mut ArmCore, _: &mut Context, this: u32, red: u32, green: u32, blue: u32, alpha: u32) -> Result<u32> {
    tracing::debug!("IGRAPHICS_SetFillColor({this:#x}, {red:#x}, {green:#x}, {blue:#x}, {alpha:#x})");
    let mut graphics: Graphics = read_generic(core, this)?;
    let value = u32::from_le_bytes([alpha as u8, red as u8, green as u8, blue as u8]);
    let old = replace(&mut graphics.fill_color, value);
    write_generic(core, this, graphics)?;
    Ok(old)
}

stub!(get_fill_color, "IGRAPHICS_GetFillColor", (this, red, green, blue, alpha));

stub!(set_point_size, "IGRAPHICS_SetPointSize", (this, size), 0);

stub!(get_point_size, "IGRAPHICS_GetPointSize", (this), 0);

async fn set_clip(core: &mut ArmCore, _: &mut Context, this: u32, shape: u32, flags: u32) -> Result<u32> {
    tracing::debug!("IGRAPHICS_SetClip({this:#x}, {shape:#x}, {flags:#x})");
    let clip: ClipShape = if shape == 0 { Zeroable::zeroed() } else { read_generic(core, shape)? };
    if !matches!(clip.kind, CLIPPING_NONE | CLIPPING_RECT) {
        tracing::warn!("stub IGRAPHICS_SetClip shape {}", clip.kind);
        return Ok(0);
    }
    if flags != 0 {
        tracing::warn!("stub IGRAPHICS_SetClip flags {flags:#x}");
    }
    let mut graphics: Graphics = read_generic(core, this)?;
    graphics.clip = clip;
    write_generic(core, this, graphics)?;
    Ok(1)
}

async fn get_clip(core: &mut ArmCore, _: &mut Context, this: u32, shape: u32) -> Result<u32> {
    tracing::debug!("IGRAPHICS_GetClip({this:#x}, {shape:#x})");
    write_generic(core, shape, read_generic::<Graphics, _>(core, this)?.clip)?;
    Ok(1)
}

stub!(set_viewport, "IGRAPHICS_SetViewport", (this, rect, flags), 0);

stub!(get_viewport, "IGRAPHICS_GetViewport", (this, rect, framed), 0);

stub!(clear_viewport, "IGRAPHICS_ClearViewport", (this));

stub!(set_paint_mode, "IGRAPHICS_SetPaintMode", (this, mode), 0);

stub!(get_paint_mode, "IGRAPHICS_GetPaintMode", (this), 0);

stub!(get_color_depth, "IGRAPHICS_GetColorDepth", (this), 0);

stub!(draw_point, "IGRAPHICS_DrawPoint", (this, point), 0);

async fn draw_line(core: &mut ArmCore, _: &mut Context, this: u32, line: u32) -> Result<u32> {
    tracing::debug!("IGRAPHICS_DrawLine({this:#x}, {line:#x})");
    let line: Line = read_generic(core, line)?;
    Graphics::draw(core, this, |canvas, clip, pen| {
        canvas.draw_line(line.sx.into(), line.sy.into(), line.ex.into(), line.ey.into(), pen.outline, clip)
    })
}

async fn draw_rect(core: &mut ArmCore, _: &mut Context, this: u32, rect: u32) -> Result<u32> {
    tracing::debug!("IGRAPHICS_DrawRect({this:#x}, {rect:#x})");
    let rect: Clip = read_generic::<Rect, _>(core, rect)?.into();
    Graphics::draw(core, this, |canvas, clip, pen| {
        if let Some(fill) = pen.fill {
            canvas.fill_rect(rect.x, rect.y, rect.width, rect.height, fill, clip);
        }
        canvas.draw_rect(rect.x, rect.y, rect.width, rect.height, pen.outline, clip);
    })
}

async fn draw_circle(core: &mut ArmCore, _: &mut Context, this: u32, circle: u32) -> Result<u32> {
    tracing::debug!("IGRAPHICS_DrawCircle({this:#x}, {circle:#x})");
    let circle: Circle = read_generic(core, circle)?;
    Graphics::draw(core, this, |canvas, clip, pen| {
        paint_ellipse(canvas, clip, pen, (circle.cx, circle.cy), (circle.r, circle.r))
    })
}

stub!(draw_arc, "IGRAPHICS_DrawArc", (this, arc), 0);

stub!(draw_pie, "IGRAPHICS_DrawPie", (this, pie), 0);

async fn draw_ellipse(core: &mut ArmCore, _: &mut Context, this: u32, ellipse: u32) -> Result<u32> {
    tracing::debug!("IGRAPHICS_DrawEllipse({this:#x}, {ellipse:#x})");
    let ellipse: Ellipse = read_generic(core, ellipse)?;
    Graphics::draw(core, this, |canvas, clip, pen| {
        paint_ellipse(canvas, clip, pen, (ellipse.cx, ellipse.cy), (ellipse.wx, ellipse.wy))
    })
}

stub!(draw_triangle, "IGRAPHICS_DrawTriangle", (this, triangle), 0);

stub!(draw_polygon, "IGRAPHICS_DrawPolygon", (this, polygon), 0);

stub!(draw_polyline, "IGRAPHICS_DrawPolyline", (this, polyline), 0);

stub!(clear_rect, "IGRAPHICS_ClearRect", (this, rect), 0);

stub!(enable_double_buffer, "IGRAPHICS_EnableDoubleBuffer", (this, enabled), 0);

stub!(update, "IGRAPHICS_Update", (this));

stub!(translate, "IGRAPHICS_Translate", (this, x, y));

stub!(pan, "IGRAPHICS_Pan", (this, x, y));

stub!(stretch_blt, "IGRAPHICS_StretchBlt", (this, x, y, width, height, bitmap, operation));

stub!(set_algorithm_hint, "IGRAPHICS_SetAlgorithmHint", (this, hint));

stub!(get_algorithm_hint, "IGRAPHICS_GetAlgorithmHint", (this), 0);

async fn set_destination(core: &mut ArmCore, ctx: &mut Context, this: u32, bitmap: u32) -> Result<u32> {
    tracing::debug!("IGRAPHICS_SetDestination({this:#x}, {bitmap:#x})");
    let bitmap = if bitmap == 0 {
        let state: Shell = read_generic(core, ctx.shell)?;
        read_generic::<Display, _>(core, state.display)?.device
    } else {
        bitmap
    };
    let mut graphics: Graphics = read_generic(core, this)?;
    Bitmap::retain(core, bitmap)?;
    Bitmap::release(core, graphics.destination)?;
    graphics.destination = bitmap;
    write_generic(core, this, graphics)?;
    Ok(SUCCESS)
}

async fn get_destination(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IGRAPHICS_GetDestination({this:#x})");
    Ok(read_generic::<Graphics, _>(core, this)?.destination)
}

stub!(set_stroke_style, "IGRAPHICS_SetStrokeStyle", (this, style), 0);

stub!(get_stroke_style, "IGRAPHICS_GetStrokeStyle", (this), 0);

stub!(draw_elliptical_arc, "IGRAPHICS_DrawEllipticalArc", (this, rect, start, sweep), 0);

stub!(draw_round_rectangle, "IGRAPHICS_DrawRoundRectangle", (this, rect, width, height), 0);
