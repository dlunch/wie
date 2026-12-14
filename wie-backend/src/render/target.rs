use alloc::vec::Vec;
use core::ops::Range;

use crate::canvas::{Canvas, Clip, Color};

pub struct Target<'a> {
    canvas: &'a mut dyn Canvas,
    depth: Option<&'a mut [f32]>,
    pub depth_range: (f32, f32),
    alpha: bool,
    clip: Clip,
    bounds: Clip,
    pub viewport: Clip,
}

impl<'a> Target<'a> {
    /// Depth storage covers the clip in row-major order, independent of the viewport.
    pub fn new(canvas: &'a mut dyn Canvas, depth: Option<&'a mut [f32]>, alpha: bool, viewport: Clip, clip: Clip) -> Self {
        let bounds = viewport.intersect(&clip).intersect(&Clip {
            x: 0,
            y: 0,
            width: canvas.image().width(),
            height: canvas.image().height(),
        });
        Self {
            canvas,
            depth,
            depth_range: (0.0, 1.0),
            alpha,
            clip,
            bounds,
            viewport,
        }
    }

    pub fn clear(&mut self, color: Option<impl Fn(i32, i32) -> Color>, depth: bool) {
        let Clip { x, y, width, height } = self.bounds;
        if width == 0 || height == 0 {
            return;
        }
        let mut row = Vec::with_capacity(width as usize);
        for py in y..y + height as i32 {
            if depth && let Some(buffer) = &mut self.depth {
                let offset = (py - self.clip.y) as usize * self.clip.width as usize + (x - self.clip.x) as usize;
                buffer[offset..offset + width as usize].fill(1.0);
            }
            if let Some(sample) = &color {
                row.clear();
                for px in x..x + width as i32 {
                    let mut pixel = sample(px - self.viewport.x, py - self.viewport.y);
                    if !self.alpha {
                        pixel.a = 255;
                    }
                    row.push(pixel);
                }
                self.canvas.replace_row(x, py, &row);
            }
        }
    }

    /// Visit clipped rows with their canvas coordinates, pixels, matching depth values and alpha support.
    pub fn draw_rows(&mut self, x: Range<i32>, y: Range<i32>, mut draw: impl FnMut(i32, i32, &mut [Color], Option<&mut [f32]>, bool)) {
        let left = self.bounds.x.max(x.start);
        let right = (self.bounds.x + self.bounds.width as i32).min(x.end);
        if left >= right {
            return;
        }
        let top = self.bounds.y.max(y.start);
        let bottom = (self.bounds.y + self.bounds.height as i32).min(y.end);
        for y in top..bottom {
            let mut row = self.canvas.image().get_pixels(left, y, (right - left) as u32);
            let depth = self.depth.as_mut().map(|buffer| {
                let offset = (y - self.clip.y) as usize * self.clip.width as usize + (left - self.clip.x) as usize;
                &mut buffer[offset..offset + row.len()]
            });
            draw(left, y, &mut row, depth, self.alpha);
            self.canvas.replace_row(left, y, &row);
        }
    }
}
