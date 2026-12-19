use alloc::{format, vec::Vec};

use encoding_rs::EUC_KR;

use wie_backend::{
    System,
    canvas::{Canvas, Clip, Color, ImageBufferCanvas, PixelType, Rasterizer, Rgb8Pixel, Rgb565Pixel, TextAlignment, VecImageBuffer, string_width},
};
use wie_util::{Result, WieError};

use super::abi::GraphicsFn;
use super::memory::{cells, string};
use crate::{
    media::{Vdi, master_color, nearest_index, palette_color, rgb_entry},
    vm::Vm,
};

type Surface = ImageBufferCanvas<VecImageBuffer<Rgb8Pixel>>;

pub struct Graphics {
    buffers: [Surface; 2],
    active: usize,
    presented: Surface,
    bounds: Clip,
    clip: Clip,
    color: Color,
    gamma: i32,
    alpha: i32,
    zoom: i32,
    mirror: i32,
    rotation: i32,
    font: TextStyle,
}

#[derive(Clone, Copy)]
struct TextStyle {
    size: i32,
    fore: i32,
    back: i32,
    align: i32,
    style: i32,
}

impl Graphics {
    pub fn new(width: u32, height: u32) -> Self {
        let surface = || ImageBufferCanvas::new(VecImageBuffer::new(width, height));
        let bounds = Clip { x: 0, y: 0, width, height };
        Self {
            buffers: [surface(), surface()],
            active: 0,
            presented: surface(),
            bounds,
            clip: bounds,
            color: Rgb8Pixel::to_color(0),
            gamma: 3,
            alpha: 0,
            zoom: 0,
            mirror: 0,
            rotation: 0,
            font: TextStyle {
                size: 2,
                fore: 3,
                back: 0,
                align: 0,
                style: 0,
            },
        }
    }

    pub fn redraw(&self, system: &System) {
        system.platform().screen().paint(self.presented.image());
    }

    pub fn call(&mut self, op: GraphicsFn, args: &[i32], vm: &mut Vm, system: &System) -> Result<i32> {
        use GraphicsFn::*;

        let canvas = &mut self.buffers[self.active];
        match op {
            GetLcdInfo => {
                let info = cells(vm, args[0], 4)?;
                let (width, height) = (self.bounds.width as i32, self.bounds.height as i32);
                // MGL_LCD_16BIT_COLOR, the device format used by GetPixel and PutPixelDev.
                vm.cells[info].copy_from_slice(&[width * height * 2, width, height, 6]);
            }
            GetWhite => return Ok(0),
            GetBlack => return Ok(3),
            GetTransparent => return Ok(4),
            GetColor => return Ok(if self.color.a == 0 { 4 } else { nearest_index(self.color) }),
            GetActiveBuffer => return Ok(self.active as i32),
            GetGamma => return Ok(self.gamma),
            GetImageZoom => return Ok(self.zoom),
            GetImageMirror => return Ok(self.mirror),
            GetImageRotate => return Ok(self.rotation),
            SetImageRotate => self.rotation = args[0],
            SetColor => self.color = master_color(args[0])?,
            SetColorRGB => self.color = rgb(vm, args)?,
            SetGamma => self.gamma = args[0].clamp(0, 6),
            SetImageAlpha => self.alpha = args[0],
            SetImageZoom => self.zoom = args[0],
            SetImageMirror => self.mirror = args[0],
            GetImageAlpha => return Ok(self.alpha),
            SetClip => self.clip = rectangle(args[0], args[1], args[2], args[3]).intersect(&self.bounds),
            ResetClip => self.clip = self.bounds,
            GetClip => {
                let c = self.clip;
                let area = cells(vm, args[0], 4)?;
                vm.cells[area].copy_from_slice(&[c.x, c.y, c.x + c.width as i32 - 1, c.y + c.height as i32 - 1]);
            }
            ClearWhite | ClearBlack | ClearRGB | Clear => {
                let color = match op {
                    ClearWhite => Rgb8Pixel::to_color(0xffffff),
                    ClearBlack => Rgb8Pixel::to_color(0),
                    ClearRGB => rgb(vm, args)?,
                    _ => master_color(args[0])?,
                };
                canvas.fill_rect(0, 0, self.bounds.width, self.bounds.height, color, self.bounds);
            }
            ClearPartial | ClearPartialRGB => {
                let color = if op == ClearPartial {
                    master_color(args[4])?
                } else {
                    rgb(vm, &args[4..])?
                };
                let Clip { x, y, width, height } = rectangle(args[0], args[1], args[2], args[3]);
                canvas.fill_rect(x, y, width, height, color, self.bounds);
            }
            PutPixel | PutPixelRGB | PutPixelDev => {
                let color = match op {
                    PutPixelRGB => rgb(vm, &args[2..])?,
                    PutPixelDev => Rgb565Pixel::to_color(args[2] as u16),
                    _ => master_color(args[2])?,
                };
                canvas.put_pixel(args[0], args[1], color, self.clip);
            }
            GetPixel => {
                return Ok(canvas.get_pixel(args[0], args[1]).map_or(0, |c| i32::from(Rgb565Pixel::from_color(c))));
            }
            GetPixelRGB => {
                let out = cells(vm, args[2], 3)?;
                if let Some(c) = canvas.get_pixel(args[0], args[1]) {
                    vm.cells[out].copy_from_slice(&[c.r.into(), c.g.into(), c.b.into()]);
                }
            }
            RGBToDev => return Ok(i32::from(Rgb565Pixel::from_color(rgb(vm, args)?))),
            CvtColorRGB | RGBToIndex => return Ok(nearest_index(rgb(vm, args)?)),
            DrawLine => canvas.draw_line(args[0], args[1], args[2], args[3], self.color, self.clip),
            DrawHLine => canvas.draw_line(args[0], args[2], args[1], args[2], self.color, self.clip),
            DrawVLine => canvas.draw_line(args[0], args[1], args[0], args[2], self.color, self.clip),
            DrawRect | FillRect | FillRectEx | DrawRectRound | FillRectRound | InvertRect => {
                let Clip { x, y, width, height } = rectangle(args[0], args[1], args[2], args[3]);
                match op {
                    DrawRect => canvas.draw_rect(x, y, width, height, self.color, self.clip),
                    FillRect => canvas.fill_rect(x, y, width, height, self.color, self.clip),
                    FillRectEx => {
                        let area = rectangle(args[0], args[1], args[2], args[3]).intersect(&self.clip);
                        for py in area.y..area.y + area.height as i32 {
                            for px in area.x..area.x + area.width as i32 {
                                composite(canvas, px, py, self.color, Alpha::Factor(args[4]));
                            }
                        }
                    }
                    DrawRectRound | FillRectRound => {
                        let diameter = args[4].max(0) as u32 * 2;
                        if op == DrawRectRound {
                            canvas.draw_round_rect(x, y, width, height, diameter, diameter, self.color, self.clip);
                        } else {
                            canvas.fill_round_rect(x, y, width, height, diameter, diameter, self.color, self.clip);
                        }
                    }
                    _ => canvas.invert_rect(x, y, width, height, self.clip),
                }
            }
            DrawPoly | FillPoly => {
                let count = args[2].max(0) as usize;
                if count < 3 {
                    return Ok(0);
                }
                let xs = &vm.cells[cells(vm, args[0], count)?];
                let ys = &vm.cells[cells(vm, args[1], count)?];
                let points = xs.iter().copied().zip(ys.iter().copied()).collect::<Vec<_>>();
                if op == DrawPoly {
                    canvas.draw_polygon(&points, self.color, self.clip);
                    return Ok(0);
                }
                let mut intersections = Vec::with_capacity(count);
                for y in self.clip.y..self.clip.y + self.clip.height as i32 {
                    intersections.clear();
                    for (&(x0, y0), &(x1, y1)) in points.iter().zip(points.iter().cycle().skip(1)) {
                        if (y0 <= y && y < y1) || (y1 <= y && y < y0) {
                            let t = (f64::from(y) - f64::from(y0)) / (f64::from(y1) - f64::from(y0));
                            intersections.push(f64::from(x0) + t * (f64::from(x1) - f64::from(x0)));
                        }
                    }
                    intersections.sort_unstable_by(f64::total_cmp);
                    for span in intersections.as_chunks::<2>().0 {
                        canvas.draw_line(span[0].ceil() as i32, y, span[1].floor() as i32, y, self.color, self.clip);
                    }
                }
                canvas.draw_polygon(&points, self.color, self.clip);
            }
            DrawEllipse | FillEllipse => {
                let x = args[0].saturating_sub(args[2]);
                let y = args[1].saturating_sub(args[3]);
                let w = args[2].max(0) as u32 * 2 + 1;
                let h = args[3].max(0) as u32 * 2 + 1;
                if op == FillEllipse {
                    canvas.fill_arc(x, y, w, h, 0, 360, self.color, self.clip)
                } else {
                    canvas.draw_arc(x, y, w, h, 0, 360, self.color, self.clip)
                }
            }
            GetFont => return Ok(self.font.size),
            GetFontStyle => return Ok(self.font.style),
            GetFontAlign => return Ok(self.font.align),
            GetFontColor => {
                let colors = cells(vm, args[0], 2)?;
                vm.cells[colors].copy_from_slice(&[self.font.fore, self.font.back]);
            }
            SetStrTypeRGB | SetStrColorRGB => {
                let offset = usize::from(op == SetStrTypeRGB);
                self.font.fore = nearest_index(rgb(vm, &args[offset..])?);
                self.font.back = nearest_index(rgb(vm, &args[offset + 1..])?);
                if op == SetStrTypeRGB {
                    self.font.size = args[0];
                    self.font.align = args[3];
                }
            }
            SetFontType | SetStrType => {
                self.font.size = args[0];
                self.font.fore = args[1];
                self.font.back = args[2];
                self.font.align = args[3];
            }
            SetFont | SetStrFont => self.font.size = args[0],
            SetFontColor | SetStrColor => {
                self.font.fore = args[0];
                self.font.back = args[1];
            }
            SetFontAlign | SetStrAlign => self.font.align = args[0],
            SetFontStyle => self.font.style = args[0],
            GetFontWidth | GetFontHeight => {
                let (width, height) = font_metrics(self.font.size);
                return Ok(if op == GetFontWidth { width } else { height });
            }
            DrawText | DrawTextSolid | DrawStr | DrawStrSolid | DrawStr2 | DrawStrSolid2 | DrawStrEx | GetStrWidth => {
                let mut style = self.font;
                let media = if op == GetStrWidth { args[0] } else { args[2] };
                let text = EUC_KR.decode_without_bom_handling(string(vm, media)?).0;
                let mut solid = matches!(op, DrawTextSolid | DrawStrSolid | DrawStrSolid2);
                match op {
                    DrawStrEx => {
                        solid = args[3] != 0;
                        style = TextStyle {
                            size: args[4],
                            fore: args[5],
                            back: args[6],
                            align: args[7],
                            style: args[8],
                        };
                    }
                    DrawText | DrawTextSolid => style.size = 2,
                    DrawStr2 | DrawStrSolid2 => style.style = args[3],
                    _ => {}
                }
                let (_, height) = font_metrics(style.size);
                let pt = height as f32 * 0.75;
                let font = system.platform().font();
                let width = string_width(font, &text, pt).ceil() as i32;
                if op == GetStrWidth {
                    return Ok(width);
                }
                let x = args[0].saturating_sub(match style.align {
                    1 => width / 2,
                    2 => width,
                    _ => 0,
                });
                let y = args[1];
                let fore = master_color(style.fore)?;
                if solid && style.back != 4 {
                    canvas.fill_rect(x, y, width as u32, height as u32, master_color(style.back)?, self.clip);
                }
                if fore.a != 0 {
                    let mut text_canvas = TextCanvas {
                        canvas,
                        top: y,
                        height,
                        style: style.style,
                        clip: self.clip,
                    };
                    text_canvas.draw_text_sized(font, &text, x, y, TextAlignment::Left, fore, self.clip, pt);
                    if style.style & 4 != 0 {
                        let baseline = y.saturating_add(height - 1);
                        canvas.draw_line(x, baseline, x.saturating_add(width.saturating_sub(1)), baseline, fore, self.clip);
                    }
                }
            }
            SetPalette => {
                let kind = vm.cells[cells(vm, args[1], 1)?.start];
                let count = match kind {
                    2 | 5 => 2,
                    3 | 6 => 4,
                    4 | 7 => 16,
                    8 => 256,
                    _ => return Err(WieError::Unimplemented(format!("palette type {kind}"))),
                };
                let src = cells(vm, args[1], count + 1)?;
                let dst = cells(vm, args[0], src.len())?;
                vm.cells.copy_within(src, dst.start);
            }
            GetPaletteColor | SetPaletteColor => {
                let Some(image) = vm.media.entries.get(args[0] as usize) else {
                    return Ok(-1);
                };
                let bytes = &mut vm.media.bytes[image.extent.clone()];
                let value = if op == SetPaletteColor { Some(args[2]) } else { None };
                return Ok(palette_color(bytes, args[1], value));
            }
            GetPaletteColorRGB | SetPaletteColorRGB => {
                let output = if op == GetPaletteColorRGB { Some(cells(vm, args[2], 3)?) } else { None };
                let Some(image) = vm.media.entries.get(args[0] as usize) else {
                    return Ok(-1);
                };
                let bytes = &mut vm.media.bytes[image.extent.clone()];
                let offset = rgb_entry(bytes, args[1]);
                if let Some(output) = output {
                    let output = &mut vm.cells[output];
                    let Some(o) = offset else {
                        output.fill(0);
                        return Ok(-1);
                    };
                    for (dst, &byte) in output.iter_mut().zip(&bytes[o..o + 3]) {
                        *dst = i32::from(byte);
                    }
                } else {
                    let Some(o) = offset else {
                        return Ok(-1);
                    };
                    for (dst, &value) in bytes[o..o + 3].iter_mut().zip(&args[2..5]) {
                        *dst = value as u8;
                    }
                }
                return Ok(0);
            }
            CopyImage
            | CopyImageDir
            | CopyImagePal
            | CopyImageDirPal
            | CopyImageEx
            | CopyImagePalEx
            | CopyImageEx2
            | CopyImagePalEx2
            | CopyImageTile
            | StretchCopyImage
            | StretchCopyImageDir
            | StretchCopyImagePal
            | StretchCopyImageDirPal
            | StretchCopyImagePalEx
            | StretchCopyImageEx
            | StretchCopyImageHS
            | StretchCopyImageHSDir
            | StretchCopyImageHSPal
            | StretchCopyImageHSDirPal
            | StretchCopyImageHSPalEx
            | StretchCopyImageHSEx => {
                let tile = op == CopyImageTile;
                let (index, dest, size) = match op {
                    CopyImageTile => (args[0], None, None),
                    CopyImage | CopyImageDir | CopyImagePal | CopyImageDirPal | CopyImageEx | CopyImagePalEx | CopyImageEx2 | CopyImagePalEx2 => {
                        (args[2], None, None)
                    }
                    StretchCopyImageHS
                    | StretchCopyImageHSDir
                    | StretchCopyImageHSPal
                    | StretchCopyImageHSDirPal
                    | StretchCopyImageHSPalEx
                    | StretchCopyImageHSEx => (args[4], None, Some((args[2], args[3]))),
                    _ => (args[4], Some(rectangle(args[0], args[1], args[2], args[3])), None),
                };
                let bytes = vm.media.body(index)?;
                let mut alpha = Alpha::Factor(self.alpha);
                let mut zoom = self.zoom;
                let mut mirror = self.mirror;
                let mut rotation = Rotation::Factor(self.rotation);
                match op {
                    CopyImageDir | CopyImageDirPal => mirror = args[3],
                    CopyImageEx | CopyImagePalEx | CopyImageEx2 | CopyImagePalEx2 | CopyImageTile => {
                        let offset = args.len() - 4;
                        let value = args[offset];
                        if matches!(op, CopyImageEx2 | CopyImagePalEx2) {
                            alpha = Alpha::Opacity((value.clamp(0, 100) * 255 / 100) as u8);
                            rotation = Rotation::Degrees(args[offset + 3]);
                        } else {
                            alpha = Alpha::Factor(value);
                            rotation = Rotation::Factor(args[offset + 3]);
                        }
                        zoom = args[offset + 1];
                        mirror = args[offset + 2];
                    }
                    StretchCopyImageDir | StretchCopyImageDirPal | StretchCopyImageHSDir | StretchCopyImageHSDirPal => mirror = args[5],
                    StretchCopyImageEx | StretchCopyImageHSEx | StretchCopyImagePalEx | StretchCopyImageHSPalEx => {
                        (alpha, mirror, rotation) = (Alpha::Factor(args[5]), args[6], Rotation::Factor(args[7]));
                    }
                    _ => {}
                }
                let palette = match op {
                    CopyImagePal | CopyImagePalEx | CopyImagePalEx2 => Some(args[3]),
                    CopyImageDirPal
                    | StretchCopyImagePal
                    | StretchCopyImageDirPal
                    | StretchCopyImagePalEx
                    | StretchCopyImageHSPal
                    | StretchCopyImageHSDirPal
                    | StretchCopyImageHSPalEx => args.last().copied(),
                    _ => None,
                };
                let palette = if let Some(addr) = palette {
                    Some(&vm.cells[cells(vm, addr, 1)?.start..])
                } else {
                    None
                };
                let Some(vdi) = Vdi::parse(bytes, palette, self.gamma)? else {
                    return Ok(0);
                };
                let region = if tile {
                    rectangle(args[1], args[2], args[3], args[4])
                } else {
                    self.clip
                };
                let anchor = if tile { (args[1], args[2]) } else { (args[0], args[1]) };
                let transform = Blit {
                    alpha,
                    zoom,
                    mirror: mirror != 0,
                    rotation,
                    anchor,
                    dest,
                    size,
                    tile,
                };
                transform.draw(canvas, &vdi, self.clip.intersect(&region))?;
            }
            SaveLCD | RestoreLCD | CopyLCD => {
                let (fore, back) = self.buffers.split_at_mut(1);
                let (src, dst) = if op == SaveLCD || (op == CopyLCD && args[0] == 0) {
                    (&fore[0], &mut back[0])
                } else {
                    (&back[0], &mut fore[0])
                };
                dst.draw(0, 0, self.bounds.width, self.bounds.height, src.image(), 0, 0, self.bounds);
            }
            ScrollLCD => {
                let canvas = &mut self.buffers[usize::from(args[0] == 1)];
                let w = self.bounds.width as i64;
                let h = self.bounds.height as i64;
                let pixels = canvas.image().colors();
                for y in 0..h {
                    for x in 0..w {
                        let (mut sx, mut sy) = (x - i64::from(args[1]), y - i64::from(args[2]));
                        if args[3] != 0 {
                            (sx, sy) = (sx.rem_euclid(w), sy.rem_euclid(h));
                        }
                        let color = if (0..w).contains(&sx) && (0..h).contains(&sy) {
                            pixels[(sy * w + sx) as usize]
                        } else {
                            Rgb8Pixel::to_color(0xffffff)
                        };
                        canvas.write_sample(x as i32, y as i32, color, false);
                    }
                }
            }
            SetActiveBuffer => self.active = usize::from(args[0] == 1),
            Flush | FlushPartial => {
                let area = if op == Flush {
                    self.bounds
                } else {
                    rectangle(args[0], args[1], args[2], args[3]).intersect(&self.bounds)
                };
                self.presented.draw(
                    area.x,
                    area.y,
                    area.width,
                    area.height,
                    self.buffers[0].image(),
                    area.x,
                    area.y,
                    self.bounds,
                );
                self.redraw(system);
            }
        }
        Ok(0)
    }
}

fn rectangle(x1: i32, y1: i32, x2: i32, y2: i32) -> Clip {
    Clip {
        x: x1,
        y: y1,
        width: (i64::from(x2) - i64::from(x1) + 1).clamp(0, i64::from(u32::MAX)) as u32,
        height: (i64::from(y2) - i64::from(y1) + 1).clamp(0, i64::from(u32::MAX)) as u32,
    }
}

fn rgb(vm: &Vm, args: &[i32]) -> Result<Color> {
    // GVM passes an RGB array where GNEX passes three separate components.
    let args = if vm.gnex { args } else { &vm.cells[cells(vm, args[0], 3)?] };
    Ok(Color {
        a: 255,
        r: args[0] as u8,
        g: args[1] as u8,
        b: args[2] as u8,
    })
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

#[derive(Clone, Copy)]
enum Alpha {
    Factor(i32),
    Opacity(u8),
}

fn composite(canvas: &mut Surface, x: i32, y: i32, mut color: Color, alpha: Alpha) {
    if color.a == 0 {
        return;
    }
    match alpha {
        Alpha::Factor(mode @ (4 | 5)) => {
            let Some(background) = canvas.get_pixel(x, y) else {
                return;
            };
            if mode == 4 {
                color = Color {
                    a: 255,
                    r: !background.r,
                    g: !background.g,
                    b: !background.b,
                };
            } else {
                color = Color {
                    a: 255,
                    r: color.r ^ background.r,
                    g: color.g ^ background.g,
                    b: color.b ^ background.b,
                };
            }
        }
        Alpha::Opacity(value) => color.a = value,
        Alpha::Factor(1) => color.a = 191,
        Alpha::Factor(2) => color.a = 128,
        Alpha::Factor(3) => color.a = 64,
        _ => {}
    }
    canvas.write_sample(x, y, color, color.a < 255);
}

enum Rotation {
    Factor(i32),
    Degrees(i32),
}

struct Blit {
    alpha: Alpha,
    zoom: i32,
    mirror: bool,
    rotation: Rotation,
    anchor: (i32, i32),
    dest: Option<Clip>,
    size: Option<(i32, i32)>,
    tile: bool,
}

impl Blit {
    fn draw(&self, canvas: &mut Surface, image: &Vdi<'_>, clip: Clip) -> Result<()> {
        let (w, h) = (image.width, image.height);
        let hot_x = if self.mirror { w - 1 - image.hot_x } else { image.hot_x };
        let angle = match self.rotation {
            Rotation::Factor(turns @ 0..=3) => turns * 90,
            Rotation::Factor(degrees) | Rotation::Degrees(degrees) => degrees.rem_euclid(360),
        };
        let (sin, cos) = match angle {
            0 => (0.0, 1.0),
            90 => (1.0, 0.0),
            180 => (0.0, -1.0),
            270 => (-1.0, 0.0),
            a => libm::sincos(f64::from(a).to_radians()),
        };
        let left = 0.0_f64
            .min(-sin * f64::from(h))
            .min(cos * f64::from(w))
            .min(cos * f64::from(w) - sin * f64::from(h));
        let top = 0.0_f64
            .min(cos * f64::from(h))
            .min(sin * f64::from(w))
            .min(sin * f64::from(w) + cos * f64::from(h));
        let natural_w = (cos.abs() * f64::from(w) + sin.abs() * f64::from(h)).ceil() as i32;
        let natural_h = (sin.abs() * f64::from(w) + cos.abs() * f64::from(h)).ceil() as i32;
        let zoom = if self.zoom == 1 { 2 } else { 1 };
        let (dw, dh) = match (self.dest, self.size) {
            (Some(r), _) => (r.width.min(i32::MAX as _) as i32, r.height.min(i32::MAX as _) as i32),
            (_, Some(size)) => size,
            _ => (natural_w * zoom, natural_h * zoom),
        };
        if dw <= 0 || dh <= 0 || clip.width == 0 || clip.height == 0 {
            return Ok(());
        }
        let (origin_x, origin_y) = if self.tile || self.dest.is_some() {
            self.anchor
        } else {
            let x = f64::from(hot_x) + 0.5;
            let y = f64::from(image.hot_y) + 0.5;
            let hx = ((cos * x - sin * y - left).floor() * f64::from(dw) / f64::from(natural_w)).floor() as i32;
            let hy = ((sin * x + cos * y - top).floor() * f64::from(dh) / f64::from(natural_h)).floor() as i32;
            (self.anchor.0.saturating_sub(hx), self.anchor.1.saturating_sub(hy))
        };
        let visible = if self.tile {
            clip
        } else {
            clip.intersect(&Clip {
                x: origin_x,
                y: origin_y,
                width: dw as u32,
                height: dh as u32,
            })
        };
        for y in visible.y..visible.y + visible.height as i32 {
            let dy = (i64::from(y) - i64::from(origin_y)).rem_euclid(i64::from(dh));
            for x in visible.x..visible.x + visible.width as i32 {
                let dx = (i64::from(x) - i64::from(origin_x)).rem_euclid(i64::from(dw));
                let (mut sx, sy) = if angle == 0 {
                    ((dx * i64::from(w) / i64::from(dw)) as i32, (dy * i64::from(h) / i64::from(dh)) as i32)
                } else {
                    let rx = (dx as f64 + 0.5) * f64::from(natural_w) / f64::from(dw) + left;
                    let ry = (dy as f64 + 0.5) * f64::from(natural_h) / f64::from(dh) + top;
                    ((cos * rx + sin * ry).floor() as i32, (-sin * rx + cos * ry).floor() as i32)
                };
                if (0..w).contains(&sx) && (0..h).contains(&sy) {
                    if self.mirror {
                        sx = w - 1 - sx;
                    }
                    composite(canvas, x, y, image.pixel(sx, sy)?, self.alpha);
                }
            }
        }
        Ok(())
    }
}
