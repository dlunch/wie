use wie_backend::canvas::Clip;
use wie_util::Result;

use super::{Alpha, Graphics, Surface, composite, rectangle};
use crate::{
    library::{Context, memory::cells},
    media::Vdi,
};

pub async fn copy_image(context: &mut Context<'_>, x: i32, y: i32, image: i32) -> Result<()> {
    tracing::debug!("CopyImage({x}, {y}, {image})");

    let blit = Blit::current(&context.library.graphics, (x, y));
    draw_image(context, image, None, blit)
}

pub async fn copy_image_dir(context: &mut Context<'_>, x: i32, y: i32, image: i32, mirror: i32) -> Result<()> {
    tracing::debug!("CopyImageDir({x}, {y}, {image}, {mirror})");

    let blit = Blit {
        mirror: mirror != 0,
        ..Blit::current(&context.library.graphics, (x, y))
    };
    draw_image(context, image, None, blit)
}

pub async fn copy_image_pal(context: &mut Context<'_>, x: i32, y: i32, image: i32, palette: i32) -> Result<()> {
    tracing::debug!("CopyImagePal({x}, {y}, {image}, {palette})");

    let blit = Blit::current(&context.library.graphics, (x, y));
    draw_image(context, image, Some(palette), blit)
}

pub async fn copy_image_dir_pal(context: &mut Context<'_>, x: i32, y: i32, image: i32, mirror: i32, palette: i32) -> Result<()> {
    tracing::debug!("CopyImageDirPal({x}, {y}, {image}, {mirror}, {palette})");

    let blit = Blit {
        mirror: mirror != 0,
        ..Blit::current(&context.library.graphics, (x, y))
    };
    draw_image(context, image, Some(palette), blit)
}

#[allow(clippy::too_many_arguments)]
pub async fn copy_image_ex(context: &mut Context<'_>, x: i32, y: i32, image: i32, alpha: i32, zoom: i32, mirror: i32, rotation: i32) -> Result<()> {
    tracing::debug!("CopyImageEx({x}, {y}, {image}, {alpha}, {zoom}, {mirror}, {rotation})");

    let blit = Blit {
        alpha: Alpha::Factor(alpha),
        zoom,
        mirror: mirror != 0,
        rotation: Rotation::Factor(rotation),
        ..Blit::current(&context.library.graphics, (x, y))
    };
    draw_image(context, image, None, blit)
}

#[allow(clippy::too_many_arguments)]
pub async fn copy_image_pal_ex(
    context: &mut Context<'_>,
    x: i32,
    y: i32,
    image: i32,
    palette: i32,
    alpha: i32,
    zoom: i32,
    mirror: i32,
    rotation: i32,
) -> Result<()> {
    tracing::debug!("CopyImagePalEx({x}, {y}, {image}, {palette}, {alpha}, {zoom}, {mirror}, {rotation})");

    let blit = Blit {
        alpha: Alpha::Factor(alpha),
        zoom,
        mirror: mirror != 0,
        rotation: Rotation::Factor(rotation),
        ..Blit::current(&context.library.graphics, (x, y))
    };
    draw_image(context, image, Some(palette), blit)
}

#[allow(clippy::too_many_arguments)]
pub async fn copy_image_ex2(context: &mut Context<'_>, x: i32, y: i32, image: i32, opacity: i32, zoom: i32, mirror: i32, degrees: i32) -> Result<()> {
    tracing::debug!("CopyImageEx2({x}, {y}, {image}, {opacity}, {zoom}, {mirror}, {degrees})");

    let blit = Blit {
        alpha: Alpha::Opacity((opacity.clamp(0, 100) * 255 / 100) as u8),
        zoom,
        mirror: mirror != 0,
        rotation: Rotation::Degrees(degrees),
        ..Blit::current(&context.library.graphics, (x, y))
    };
    draw_image(context, image, None, blit)
}

#[allow(clippy::too_many_arguments)]
pub async fn copy_image_pal_ex2(
    context: &mut Context<'_>,
    x: i32,
    y: i32,
    image: i32,
    palette: i32,
    opacity: i32,
    zoom: i32,
    mirror: i32,
    degrees: i32,
) -> Result<()> {
    tracing::debug!("CopyImagePalEx2({x}, {y}, {image}, {palette}, {opacity}, {zoom}, {mirror}, {degrees})");

    let blit = Blit {
        alpha: Alpha::Opacity((opacity.clamp(0, 100) * 255 / 100) as u8),
        zoom,
        mirror: mirror != 0,
        rotation: Rotation::Degrees(degrees),
        ..Blit::current(&context.library.graphics, (x, y))
    };
    draw_image(context, image, Some(palette), blit)
}

#[allow(clippy::too_many_arguments)]
pub async fn copy_image_tile(
    context: &mut Context<'_>,
    image: i32,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    alpha: i32,
    zoom: i32,
    mirror: i32,
    rotation: i32,
) -> Result<()> {
    tracing::debug!("CopyImageTile({image}, {x1}, {y1}, {x2}, {y2}, {alpha}, {zoom}, {mirror}, {rotation})");

    let blit = Blit {
        alpha: Alpha::Factor(alpha),
        zoom,
        mirror: mirror != 0,
        rotation: Rotation::Factor(rotation),
        tile: Some(rectangle(x1, y1, x2, y2)),
        ..Blit::current(&context.library.graphics, (x1, y1))
    };
    draw_image(context, image, None, blit)
}

pub async fn stretch_copy_image(context: &mut Context<'_>, x1: i32, y1: i32, x2: i32, y2: i32, image: i32) -> Result<()> {
    tracing::debug!("StretchCopyImage({x1}, {y1}, {x2}, {y2}, {image})");

    let blit = Blit::stretched(&context.library.graphics, x1, y1, x2, y2);
    draw_image(context, image, None, blit)
}

pub async fn stretch_copy_image_dir(context: &mut Context<'_>, x1: i32, y1: i32, x2: i32, y2: i32, image: i32, mirror: i32) -> Result<()> {
    tracing::debug!("StretchCopyImageDir({x1}, {y1}, {x2}, {y2}, {image}, {mirror})");

    let blit = Blit {
        mirror: mirror != 0,
        ..Blit::stretched(&context.library.graphics, x1, y1, x2, y2)
    };
    draw_image(context, image, None, blit)
}

pub async fn stretch_copy_image_pal(context: &mut Context<'_>, x1: i32, y1: i32, x2: i32, y2: i32, image: i32, palette: i32) -> Result<()> {
    tracing::debug!("StretchCopyImagePal({x1}, {y1}, {x2}, {y2}, {image}, {palette})");

    let blit = Blit::stretched(&context.library.graphics, x1, y1, x2, y2);
    draw_image(context, image, Some(palette), blit)
}

#[allow(clippy::too_many_arguments)]
pub async fn stretch_copy_image_dir_pal(
    context: &mut Context<'_>,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    image: i32,
    mirror: i32,
    palette: i32,
) -> Result<()> {
    tracing::debug!("StretchCopyImageDirPal({x1}, {y1}, {x2}, {y2}, {image}, {mirror}, {palette})");

    let blit = Blit {
        mirror: mirror != 0,
        ..Blit::stretched(&context.library.graphics, x1, y1, x2, y2)
    };
    draw_image(context, image, Some(palette), blit)
}

#[allow(clippy::too_many_arguments)]
pub async fn stretch_copy_image_ex(
    context: &mut Context<'_>,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    image: i32,
    alpha: i32,
    mirror: i32,
    rotation: i32,
) -> Result<()> {
    tracing::debug!("StretchCopyImageEx({x1}, {y1}, {x2}, {y2}, {image}, {alpha}, {mirror}, {rotation})");

    let blit = Blit {
        alpha: Alpha::Factor(alpha),
        mirror: mirror != 0,
        rotation: Rotation::Factor(rotation),
        ..Blit::stretched(&context.library.graphics, x1, y1, x2, y2)
    };
    draw_image(context, image, None, blit)
}

#[allow(clippy::too_many_arguments)]
pub async fn stretch_copy_image_pal_ex(
    context: &mut Context<'_>,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    image: i32,
    alpha: i32,
    mirror: i32,
    rotation: i32,
    palette: i32,
) -> Result<()> {
    tracing::debug!("StretchCopyImagePalEx({x1}, {y1}, {x2}, {y2}, {image}, {alpha}, {mirror}, {rotation}, {palette})");

    let blit = Blit {
        alpha: Alpha::Factor(alpha),
        mirror: mirror != 0,
        rotation: Rotation::Factor(rotation),
        ..Blit::stretched(&context.library.graphics, x1, y1, x2, y2)
    };
    draw_image(context, image, Some(palette), blit)
}

pub async fn stretch_copy_image_hs(context: &mut Context<'_>, x: i32, y: i32, width: i32, height: i32, image: i32) -> Result<()> {
    tracing::debug!("StretchCopyImageHS({x}, {y}, {width}, {height}, {image})");

    let blit = Blit::sized(&context.library.graphics, x, y, width, height);
    draw_image(context, image, None, blit)
}

pub async fn stretch_copy_image_hs_dir(context: &mut Context<'_>, x: i32, y: i32, width: i32, height: i32, image: i32, mirror: i32) -> Result<()> {
    tracing::debug!("StretchCopyImageHSDir({x}, {y}, {width}, {height}, {image}, {mirror})");

    let blit = Blit {
        mirror: mirror != 0,
        ..Blit::sized(&context.library.graphics, x, y, width, height)
    };
    draw_image(context, image, None, blit)
}

pub async fn stretch_copy_image_hs_pal(context: &mut Context<'_>, x: i32, y: i32, width: i32, height: i32, image: i32, palette: i32) -> Result<()> {
    tracing::debug!("StretchCopyImageHSPal({x}, {y}, {width}, {height}, {image}, {palette})");

    let blit = Blit::sized(&context.library.graphics, x, y, width, height);
    draw_image(context, image, Some(palette), blit)
}

#[allow(clippy::too_many_arguments)]
pub async fn stretch_copy_image_hs_dir_pal(
    context: &mut Context<'_>,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    image: i32,
    mirror: i32,
    palette: i32,
) -> Result<()> {
    tracing::debug!("StretchCopyImageHSDirPal({x}, {y}, {width}, {height}, {image}, {mirror}, {palette})");

    let blit = Blit {
        mirror: mirror != 0,
        ..Blit::sized(&context.library.graphics, x, y, width, height)
    };
    draw_image(context, image, Some(palette), blit)
}

#[allow(clippy::too_many_arguments)]
pub async fn stretch_copy_image_hs_ex(
    context: &mut Context<'_>,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    image: i32,
    alpha: i32,
    mirror: i32,
    rotation: i32,
) -> Result<()> {
    tracing::debug!("StretchCopyImageHSEx({x}, {y}, {width}, {height}, {image}, {alpha}, {mirror}, {rotation})");

    let blit = Blit {
        alpha: Alpha::Factor(alpha),
        mirror: mirror != 0,
        rotation: Rotation::Factor(rotation),
        ..Blit::sized(&context.library.graphics, x, y, width, height)
    };
    draw_image(context, image, None, blit)
}

#[allow(clippy::too_many_arguments)]
pub async fn stretch_copy_image_hs_pal_ex(
    context: &mut Context<'_>,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    image: i32,
    alpha: i32,
    mirror: i32,
    rotation: i32,
    palette: i32,
) -> Result<()> {
    tracing::debug!("StretchCopyImageHSPalEx({x}, {y}, {width}, {height}, {image}, {alpha}, {mirror}, {rotation}, {palette})");

    let blit = Blit {
        alpha: Alpha::Factor(alpha),
        mirror: mirror != 0,
        rotation: Rotation::Factor(rotation),
        ..Blit::sized(&context.library.graphics, x, y, width, height)
    };
    draw_image(context, image, Some(palette), blit)
}

/// Draws image media with an optional palette replacing its own, within the clip.
fn draw_image(context: &mut Context<'_>, image: i32, palette: Option<i32>, blit: Blit) -> Result<()> {
    let vm = &*context.vm;
    let bytes = vm.media.body(image)?;
    let palette = if let Some(address) = palette {
        Some(&vm.cells[cells(vm, address, 1)?.start..])
    } else {
        None
    };
    let graphics = &mut context.library.graphics;
    let Some(vdi) = Vdi::parse(bytes, palette, graphics.gamma)? else {
        return Ok(());
    };
    let clip = graphics.clip.intersect(&blit.tile.unwrap_or(graphics.clip));
    blit.draw(graphics.canvas(), &vdi, clip)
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
    /// The area a tiled image repeats over.
    tile: Option<Clip>,
}

impl Blit {
    /// Draws at the image's hot spot on `anchor` with the transform set by the SetImage* APIs.
    fn current(graphics: &Graphics, anchor: (i32, i32)) -> Self {
        Self {
            alpha: Alpha::Factor(graphics.alpha),
            zoom: graphics.zoom,
            mirror: graphics.mirror != 0,
            rotation: Rotation::Factor(graphics.rotation),
            anchor,
            dest: None,
            size: None,
            tile: None,
        }
    }

    /// Stretches over the rectangle from (`x1`, `y1`) to (`x2`, `y2`).
    fn stretched(graphics: &Graphics, x1: i32, y1: i32, x2: i32, y2: i32) -> Self {
        Self {
            dest: Some(rectangle(x1, y1, x2, y2)),
            ..Self::current(graphics, (x1, y1))
        }
    }

    /// Stretches to `width` by `height` with the image's hot spot on (`x`, `y`).
    fn sized(graphics: &Graphics, x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            size: Some((width, height)),
            ..Self::current(graphics, (x, y))
        }
    }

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
        let (origin_x, origin_y) = if self.tile.is_some() || self.dest.is_some() {
            self.anchor
        } else {
            let x = f64::from(hot_x) + 0.5;
            let y = f64::from(image.hot_y) + 0.5;
            let hx = ((cos * x - sin * y - left).floor() * f64::from(dw) / f64::from(natural_w)).floor() as i32;
            let hy = ((sin * x + cos * y - top).floor() * f64::from(dh) / f64::from(natural_h)).floor() as i32;
            (self.anchor.0.saturating_sub(hx), self.anchor.1.saturating_sub(hy))
        };
        let visible = if self.tile.is_some() {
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
