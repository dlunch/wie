use alloc::vec::Vec;

use hashbrown::HashSet;

use super::{Clip, Color, FONT_SIZE, Font, GlyphFont, Image, ScaleFont, TextAlignment, blit_rows, clamp_span, clip_segment, point_in_sweep};

/// Geometry shared by immediate canvases and consumers of ordered pixel writes.
#[allow(clippy::too_many_arguments)]
pub trait Rasterizer {
    fn width(&self) -> u32;
    fn height(&self) -> u32;
    fn write_sample(&mut self, x: i32, y: i32, color: Color, blend: bool);

    fn plot(&mut self, x: i32, y: i32, color: Color, clip: &Clip) {
        if x < 0 || y < 0 || (x as u32) >= self.width() || (y as u32) >= self.height() {
            return;
        }
        let x = x as i64;
        let y = y as i64;
        if x < clip.x as i64 || x >= clip.x as i64 + clip.width as i64 || y < clip.y as i64 || y >= clip.y as i64 + clip.height as i64 {
            return;
        }
        self.write_sample(x as i32, y as i32, color, false);
    }

    fn stroke_arc(&mut self, cx: f32, cy: f32, a: f32, b: f32, start_deg: f32, sweep_deg: f32, color: Color, clip: &Clip) {
        let radius = a.max(b).max(1.0);
        let sweep_rad = sweep_deg.to_radians();
        let start_rad = start_deg.to_radians();
        // the visible portion of any arc is bounded by the image perimeter, so cap
        // the step count; otherwise a guest-supplied huge radius spins for minutes
        let max_steps = 16 * (self.width() as i64 + self.height() as i64).max(1);
        let steps = ((sweep_rad.abs() * radius).ceil() as i64 * 2).clamp(1, max_steps) as i32;

        for i in 0..=steps {
            let theta = start_rad + sweep_rad * (i as f32) / (steps as f32);
            let px = (cx + a * theta.cos()).round() as i32;
            let py = (cy - b * theta.sin()).round() as i32;
            self.plot(px, py, color, clip);
        }
    }

    fn put_pixel(&mut self, x: i32, y: i32, color: Color, clip: Clip) {
        self.plot(x, y, color, &clip);
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: u32, h: u32, color: Color, clip: Clip) {
        let area = Clip { x, y, width: w, height: h }.intersect(&clip).intersect(&Clip {
            x: 0,
            y: 0,
            width: self.width(),
            height: self.height(),
        });
        if area.width == 0 {
            return;
        }
        for py in area.y..area.y + area.height as i32 {
            self.fill_row(area.x, py, area.width, color);
        }
    }

    /// Fill an in-bounds span. Guest callbacks can observe the order of individual writes.
    fn fill_row(&mut self, x: i32, y: i32, width: u32, color: Color) {
        for i in 0..width {
            self.write_sample(x + i as i32, y, color, false);
        }
    }

    fn draw_line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, color: Color, clip: Clip) {
        rasterize_line((x1, y1), (x2, y2), (self.width(), self.height()), |x, y| self.plot(x, y, color, &clip));
    }

    fn draw_polyline(&mut self, points: &[(i32, i32)], color: Color, clip: Clip) {
        stroke_edges(self, points.iter().zip(points.iter().skip(1)), color, clip);
    }

    fn draw_polygon(&mut self, points: &[(i32, i32)], color: Color, clip: Clip) {
        if let &[(x1, y1), (x2, y2)] = points {
            return self.draw_line(x1, y1, x2, y2, color, clip);
        }
        stroke_edges(self, points.iter().zip(points.iter().cycle().skip(1)), color, clip);
    }

    fn fill_polygon(&mut self, points: &[(i32, i32)], color: Color, clip: Clip) {
        let clip = clip.intersect(&Clip {
            x: 0,
            y: 0,
            width: self.width(),
            height: self.height(),
        });
        let mut intersections = Vec::new();
        for y in clip.y..clip.y + clip.height as i32 {
            let scan = f64::from(y) + 0.5;
            intersections.clear();
            for (&(x1, y1), &(x2, y2)) in points.iter().zip(points.iter().cycle().skip(1)) {
                // Half-open edges count a vertex shared by two scanline crossings only once.
                if scan >= f64::from(y1.min(y2)) && scan < f64::from(y1.max(y2)) {
                    let fraction = (scan - f64::from(y1)) / (f64::from(y2) - f64::from(y1));
                    intersections.push(f64::from(x1) + fraction * (f64::from(x2) - f64::from(x1)));
                }
            }
            intersections.sort_unstable_by(f64::total_cmp);
            for &[left, right] in intersections.as_chunks::<2>().0 {
                let left = ((left - 0.5).ceil() as i32).max(clip.x);
                let right = ((right - 0.5).ceil() as i32).min(clip.x + clip.width as i32);
                if right > left {
                    self.fill_row(left, y, (right - left) as u32, color);
                }
            }
        }
    }

    fn fill_triangle(&mut self, points: [(i32, i32); 3], color: Color, clip: Clip) {
        let clip = clip.intersect(&Clip {
            x: 0,
            y: 0,
            width: self.width(),
            height: self.height(),
        });
        if clip.width == 0 || clip.height == 0 {
            return;
        }

        let [(_, y1), (_, y2), (_, y3)] = points;
        let top = clip.y.max(y1.min(y2).min(y3));
        let bottom = clip.y.saturating_add_unsigned(clip.height - 1).min(y1.max(y2).max(y3));
        let clip_right = clip.x.saturating_add_unsigned(clip.width - 1);
        for y in top..=bottom {
            let mut left_edge = i32::MAX;
            let mut right_edge = i32::MIN;
            for (&(x1, y1), &(x2, y2)) in points.iter().zip(points.iter().cycle().skip(1)) {
                if y < y1.min(y2) || y > y1.max(y2) {
                    continue;
                }

                let (left, right) = if y1 == y2 {
                    (x1.min(x2), x1.max(x2))
                } else {
                    let slope = (f64::from(x2) - f64::from(x1)) / (f64::from(y2) - f64::from(y1));
                    let x = f64::from(x1) + (f64::from(y) - f64::from(y1)) * slope;
                    // A shallow edge can cover several pixels in one row.
                    let radius = slope.abs().max(1.0) / 2.0;
                    (
                        ((x - radius).ceil() as i32).max(x1.min(x2)),
                        ((x + radius).floor() as i32).min(x1.max(x2)),
                    )
                };
                left_edge = left_edge.min(left);
                right_edge = right_edge.max(right);
            }
            let left = left_edge.max(clip.x);
            let right = right_edge.min(clip_right);
            if left <= right {
                self.fill_row(left, y, (right as u32 - left as u32) + 1, color);
            }
        }
    }

    fn draw_rect(&mut self, x: i32, y: i32, w: u32, h: u32, color: Color, clip: Clip) {
        if w == 0 || h == 0 {
            return;
        }

        // degenerate rect is a line; also avoids plotting pixels twice, which would
        // cancel out in xor mode
        if w == 1 || h == 1 {
            return self.fill_rect(x, y, w, h, color, clip);
        }

        let width = self.width();
        let height = self.height();
        let right = x as i64 + w as i64 - 1;
        let bottom = y as i64 + h as i64 - 1;

        for px in clamp_span(x, w, width) {
            self.plot(px, y, color, &clip);
            if bottom < height as i64 {
                self.plot(px, bottom as i32, color, &clip);
            }
        }

        let py_start = (y as i64 + 1).max(0);
        let py_end = bottom.min(height as i64);
        for py in py_start..py_end {
            self.plot(x, py as i32, color, &clip);
            if right < width as i64 {
                self.plot(right as i32, py as i32, color, &clip);
            }
        }
    }

    fn draw_arc(&mut self, x: i32, y: i32, w: u32, h: u32, start_angle: i32, arc_angle: i32, color: Color, clip: Clip) {
        draw_arc(self, x, y, w, h, start_angle, arc_angle, color, clip)
    }

    fn fill_arc(&mut self, x: i32, y: i32, w: u32, h: u32, start_angle: i32, arc_angle: i32, color: Color, clip: Clip) {
        if w == 0 || h == 0 {
            return;
        }

        let a = (w as f32 - 1.0) / 2.0;
        let b = (h as f32 - 1.0) / 2.0;
        let cx = x as f32 + a;
        let cy = y as f32 + b;
        let da = a.max(0.5);
        let db = b.max(0.5);
        let start = start_angle as f32;
        let sweep = arc_angle as f32;

        for py in clamp_span(y, h, self.height()) {
            for px in clamp_span(x, w, self.width()) {
                let nx = (px as f32 - cx) / da;
                let ny = (py as f32 - cy) / db;
                if nx * nx + ny * ny > 1.0 {
                    continue;
                }
                if !point_in_sweep(px as f32, py as f32, cx, cy, start, sweep) {
                    continue;
                }
                self.plot(px, py, color, &clip);
            }
        }
    }

    fn draw(&mut self, dx: i32, dy: i32, w: u32, h: u32, src: &dyn Image, sx: i32, sy: i32, clip: Clip) {
        blit_rows(
            (dx, dy),
            (sx, sy),
            (w, h),
            (self.width(), self.height()),
            (src.width(), src.height()),
            clip,
            |dx, dy, sx, sy, width| self.draw_row(dx, dy, src, sx, sy, width),
        );
    }

    /// Draw an in-bounds span. Guest callbacks can observe the order of individual writes.
    fn draw_row(&mut self, dx: i32, dy: i32, src: &dyn Image, sx: i32, sy: i32, width: u32) {
        for i in 0..width {
            let offset = if dx > sx { width - 1 - i } else { i } as i32;
            self.write_sample(dx + offset, dy, src.get_pixel(sx + offset, sy), true);
        }
    }

    fn draw_text(&mut self, font: &Font, string: &str, x: i32, y: i32, text_alignment: TextAlignment, color: Color, clip: Clip) {
        self.draw_text_sized(font, string, x, y, text_alignment, color, clip, FONT_SIZE);
    }

    fn draw_text_sized(&mut self, font: &Font, string: &str, x: i32, y: i32, text_alignment: TextAlignment, color: Color, clip: Clip, size: f32) {
        let font = font.0.as_scaled(font.0.pt_to_px_scale(size).unwrap());

        let total_width = string.chars().map(|c| font.h_advance(font.scaled_glyph(c).id)).sum::<f32>();
        let x = match text_alignment {
            TextAlignment::Left => x,
            TextAlignment::Center => x - (total_width / 2.0) as i32,
            TextAlignment::Right => x - total_width as i32,
        };

        let right = clip.x as i64 + clip.width as i64;
        let bottom = clip.y as i64 + clip.height as i64;
        let mut position = 0.0;
        for c in string.chars() {
            if c.is_control() {
                continue;
            }

            let glyph = font.scaled_glyph(c);
            let h_advance = font.h_advance(glyph.id);

            if let Some(outlined_glyph) = font.outline_glyph(glyph) {
                outlined_glyph.draw(|glyph_x: u32, glyph_y, c| {
                    let bounds = outlined_glyph.px_bounds();
                    let px = x + (glyph_x as f32 + bounds.min.x + position) as i32;
                    let py = y + (glyph_y as f32 + bounds.min.y + size) as i32;
                    if px < clip.x || px as i64 >= right || py < clip.y || py as i64 >= bottom {
                        return;
                    }
                    self.write_sample(
                        px,
                        py,
                        Color {
                            a: (c * 255.0) as u8,
                            r: color.r,
                            g: color.g,
                            b: color.b,
                        },
                        true,
                    )
                });
            }

            position += h_advance;
        }
    }

    fn draw_round_rect(&mut self, x: i32, y: i32, w: u32, h: u32, arc_width: u32, arc_height: u32, color: Color, clip: Clip) {
        if w == 0 || h == 0 {
            return;
        }
        if arc_width == 0 || arc_height == 0 {
            return self.draw_rect(x, y, w, h, color, clip);
        }

        let rx = (arc_width.min(w) as f32 / 2.0).max(0.5);
        let ry = (arc_height.min(h) as f32 / 2.0).max(0.5);
        let rxi = rx.round() as i64;
        let ryi = ry.round() as i64;

        let width = self.width() as i64;
        let height = self.height() as i64;
        let left = x as i64;
        let right = x as i64 + w as i64 - 1;
        let top = y as i64;
        let bottom = y as i64 + h as i64 - 1;

        let px_start = (left + rxi).max(0);
        let px_end = (right - rxi + 1).min(width);
        for px in px_start..px_end {
            if (0..height).contains(&top) {
                self.plot(px as i32, top as i32, color, &clip);
            }
            if (0..height).contains(&bottom) {
                self.plot(px as i32, bottom as i32, color, &clip);
            }
        }

        let py_start = (top + ryi).max(0);
        let py_end = (bottom - ryi + 1).min(height);
        for py in py_start..py_end {
            if (0..width).contains(&left) {
                self.plot(left as i32, py as i32, color, &clip);
            }
            if (0..width).contains(&right) {
                self.plot(right as i32, py as i32, color, &clip);
            }
        }

        self.stroke_arc(right as f32 - rx, top as f32 + ry, rx, ry, 0.0, 90.0, color, &clip);
        self.stroke_arc(left as f32 + rx, top as f32 + ry, rx, ry, 90.0, 90.0, color, &clip);
        self.stroke_arc(left as f32 + rx, bottom as f32 - ry, rx, ry, 180.0, 90.0, color, &clip);
        self.stroke_arc(right as f32 - rx, bottom as f32 - ry, rx, ry, 270.0, 90.0, color, &clip);
    }

    fn fill_round_rect(&mut self, x: i32, y: i32, w: u32, h: u32, arc_width: u32, arc_height: u32, color: Color, clip: Clip) {
        if w == 0 || h == 0 {
            return;
        }
        if arc_width == 0 || arc_height == 0 {
            return self.fill_rect(x, y, w, h, color, clip);
        }

        let rx = (arc_width.min(w) as f32 / 2.0).max(0.5);
        let ry = (arc_height.min(h) as f32 / 2.0).max(0.5);

        let left_center = x as f32 + rx;
        let right_center = (x as i64 + w as i64 - 1) as f32 - rx;
        let top_center = y as f32 + ry;
        let bottom_center = (y as i64 + h as i64 - 1) as f32 - ry;

        for py in clamp_span(y, h, self.height()) {
            let cy = if (py as f32) < top_center {
                top_center
            } else if (py as f32) > bottom_center {
                bottom_center
            } else {
                py as f32
            };
            for px in clamp_span(x, w, self.width()) {
                let cx = if (px as f32) < left_center {
                    left_center
                } else if (px as f32) > right_center {
                    right_center
                } else {
                    px as f32
                };

                let nx = (px as f32 - cx) / rx;
                let ny = (py as f32 - cy) / ry;
                if nx * nx + ny * ny <= 1.0 {
                    self.plot(px, py, color, &clip);
                }
            }
        }
    }
}

fn stroke_edges<'a>(
    target: &mut (impl Rasterizer + ?Sized),
    edges: impl Iterator<Item = (&'a (i32, i32), &'a (i32, i32))>,
    color: Color,
    clip: Clip,
) {
    let bounds = (target.width(), target.height());
    let mut covered = HashSet::new();
    for (&start, &end) in edges {
        rasterize_line(start, end, bounds, |x, y| {
            // Apply the pixel operation once where edges meet or overlap.
            if covered.insert((x, y)) {
                target.plot(x, y, color, &clip);
            }
        });
    }
}

fn rasterize_line((x1, y1): (i32, i32), (x2, y2): (i32, i32), (width, height): (u32, u32), mut visit: impl FnMut(i32, i32)) {
    // pre-clip to image bounds: guest can pass extreme coordinates whose deltas
    // overflow i32 and whose bresenham walk would take billions of steps
    let Some((x1, y1, x2, y2)) = clip_segment(x1, y1, x2, y2, width, height) else {
        return;
    };

    // bresenham's line drawing
    let dx = (x2 - x1).abs();
    let dy = (y2 - y1).abs();
    let sx = if x1 < x2 { 1 } else { -1 };
    let sy = if y1 < y2 { 1 } else { -1 };
    let mut err = dx - dy;

    let mut x = x1;
    let mut y = y1;

    loop {
        visit(x, y);

        if x == x2 && y == y2 {
            break;
        }

        let e2 = 2 * err;
        if e2 > -dy {
            err -= dy;
            x += sx;
        }
        if e2 < dx {
            err += dx;
            y += sy;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_arc(target: &mut (impl Rasterizer + ?Sized), x: i32, y: i32, w: u32, h: u32, start_angle: i32, arc_angle: i32, color: Color, clip: Clip) {
    if w == 0 || h == 0 {
        return;
    }

    let a = (w as f32 - 1.0) / 2.0;
    let b = (h as f32 - 1.0) / 2.0;
    let cx = x as f32 + a;
    let cy = y as f32 + b;

    target.stroke_arc(cx, cy, a, b, start_angle as f32, arc_angle as f32, color, &clip);
}
