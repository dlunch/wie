use core::mem::{replace, size_of};

use bytemuck::{Pod, Zeroable};

use wie_core_arm::{Allocator, ArmCore};
use wie_util::{Result, read_generic, write_generic};

use crate::{Context, Method, Object, allocate};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Graphics {
    object: Object,
    color: u32,
    fill_color: u32,
}

pub fn new(core: &mut ArmCore, vt: u32) -> Result<u32> {
    allocate(
        core,
        Graphics {
            object: Object { vt, refs: 1 },
            color: 0,
            fill_color: 0,
        },
    )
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
];

async fn add_ref(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IGraphics.AddRef({this:#x})");
    Object::retain(core, this)
}

async fn release(core: &mut ArmCore, _: &mut Context, this: u32) -> Result<u32> {
    tracing::debug!("IGraphics.Release({this:#x})");
    let refs = Object::release(core, this)?;
    if refs == 0 {
        Allocator::free(core, this, size_of::<Graphics>() as u32)?;
    }
    Ok(refs)
}

stub!(set_background, "IGraphics.SetBackground", (this, red, green, blue), 0);

stub!(get_background, "IGraphics.GetBackground", (this, red, green, blue));

async fn set_color(core: &mut ArmCore, _: &mut Context, this: u32, red: u32, green: u32, blue: u32, alpha: u32) -> Result<u32> {
    tracing::debug!("IGraphics.SetColor({this:#x}, {red:#x}, {green:#x}, {blue:#x}, {alpha:#x})");
    let mut graphics: Graphics = read_generic(core, this)?;
    let value = u32::from_le_bytes([alpha as u8, red as u8, green as u8, blue as u8]);
    let old = replace(&mut graphics.color, value);
    write_generic(core, this, graphics)?;
    Ok(old)
}

stub!(get_color, "IGraphics.GetColor", (this, red, green, blue, alpha));

stub!(set_fill_mode, "IGraphics.SetFillMode", (this, enabled), 0);

stub!(get_fill_mode, "IGraphics.GetFillMode", (this), 0);

async fn set_fill_color(core: &mut ArmCore, _: &mut Context, this: u32, red: u32, green: u32, blue: u32, alpha: u32) -> Result<u32> {
    tracing::debug!("IGraphics.SetFillColor({this:#x}, {red:#x}, {green:#x}, {blue:#x}, {alpha:#x})");
    let mut graphics: Graphics = read_generic(core, this)?;
    let value = u32::from_le_bytes([alpha as u8, red as u8, green as u8, blue as u8]);
    let old = replace(&mut graphics.fill_color, value);
    write_generic(core, this, graphics)?;
    Ok(old)
}

stub!(get_fill_color, "IGraphics.GetFillColor", (this, red, green, blue, alpha));

stub!(set_point_size, "IGraphics.SetPointSize", (this, size), 0);

stub!(get_point_size, "IGraphics.GetPointSize", (this), 0);

stub!(set_clip, "IGraphics.SetClip", (this, shape, flags), 0);

stub!(get_clip, "IGraphics.GetClip", (this, shape), 0);

stub!(set_viewport, "IGraphics.SetViewport", (this, rect, flags), 0);

stub!(get_viewport, "IGraphics.GetViewport", (this, rect, framed), 0);

stub!(clear_viewport, "IGraphics.ClearViewport", (this));

stub!(set_paint_mode, "IGraphics.SetPaintMode", (this, mode), 0);

stub!(get_paint_mode, "IGraphics.GetPaintMode", (this), 0);

stub!(get_color_depth, "IGraphics.GetColorDepth", (this), 0);

stub!(draw_point, "IGraphics.DrawPoint", (this, point), 0);

stub!(draw_line, "IGraphics.DrawLine", (this, line), 0);

stub!(draw_rect, "IGraphics.DrawRect", (this, rect), 0);

stub!(draw_circle, "IGraphics.DrawCircle", (this, circle), 0);

stub!(draw_arc, "IGraphics.DrawArc", (this, arc), 0);

stub!(draw_pie, "IGraphics.DrawPie", (this, pie), 0);

stub!(draw_ellipse, "IGraphics.DrawEllipse", (this, ellipse), 0);

stub!(draw_triangle, "IGraphics.DrawTriangle", (this, triangle), 0);

stub!(draw_polygon, "IGraphics.DrawPolygon", (this, polygon), 0);

stub!(draw_polyline, "IGraphics.DrawPolyline", (this, polyline), 0);

stub!(clear_rect, "IGraphics.ClearRect", (this, rect), 0);

stub!(enable_double_buffer, "IGraphics.EnableDoubleBuffer", (this, enabled), 0);

stub!(update, "IGraphics.Update", (this));

stub!(translate, "IGraphics.Translate", (this, x, y));

stub!(pan, "IGraphics.Pan", (this, x, y));

stub!(stretch_blt, "IGraphics.StretchBlt", (this, x, y, width, height, bitmap, operation));

stub!(set_algorithm_hint, "IGraphics.SetAlgorithmHint", (this, hint));

stub!(get_algorithm_hint, "IGraphics.GetAlgorithmHint", (this), 0);
