pub mod rasterizer;
pub mod vertex;

use alloc::vec::Vec;

use crate::canvas::{Canvas, Clip, Color};

pub struct Target<'a> {
    canvas: &'a mut dyn Canvas,
    depth: Option<&'a mut [f32]>,
    pub depth_range: (f32, f32),
    alpha: bool,
    clip: Clip,
    bounds: Clip,
    viewport: Clip,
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
}

#[cfg(test)]
mod test {
    use alloc::{vec, vec::Vec};

    use glam::{Mat4, Vec3, Vec4};

    use crate::canvas::{ArgbPixel, Canvas, Clip, ImageBufferCanvas, PixelType, Rgb565Pixel, VecImageBuffer};

    use super::{
        Target,
        rasterizer::{BlendFactor, Combine, Cull, Falloff, Fog, FragmentState, Texture, Wrap},
        vertex::{Light, LightSource, Material, Spot, Vertex, VertexState, draw},
    };

    const VIEWPORT: Clip = Clip {
        x: 0,
        y: 0,
        width: 4,
        height: 4,
    };

    fn quad(z: f32, color: Vec4) -> [Vertex; 4] {
        [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(x, y)| Vertex {
            position: Vec4::new(x, y, z, 1.0),
            color,
            normal: Vec3::Z,
            tex_coords: [Vec3::new((x + 1.0) / 2.0, 0.0, 1.0); 2],
        })
    }

    #[test]
    fn clipped_quad_blends_once_on_shared_edge() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<Rgb565Pixel>::new(4, 4));
        let mut depth = [1.0; 6];
        let clip = Clip {
            x: 1,
            y: 1,
            width: 2,
            height: 3,
        };
        let mut target = Target::new(&mut canvas, Some(&mut depth), false, VIEWPORT, clip);
        let state = FragmentState {
            blend: (BlendFactor::SourceAlpha, BlendFactor::OneMinusSourceAlpha),
            ..Default::default()
        };
        let mut vertices = quad(0.0, Vec4::new(1.0, 0.0, 0.0, 0.5));
        vertices[2].position.z = -2.0;
        vertices[3].position.z = -2.0;
        draw(&mut target, &vertices, &[[0, 1, 2], [2, 1, 3]], &VertexState::default(), &state);
        let red: Vec<_> = canvas.image().colors().iter().map(|p| p.r).collect();
        assert_eq!(red, [0, 0, 0, 0, 0, 0, 0, 0, 0, 132, 132, 0, 0, 132, 132, 0]);
    }

    #[test]
    fn perspective_sampling_and_alpha_test_precede_depth_write() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(4, 4));
        let mut depth = [1.0; 16];
        let mut target = Target::new(&mut canvas, Some(&mut depth), true, VIEWPORT, VIEWPORT);
        let texture = Texture {
            pixels: [ArgbPixel::to_color(0xffff0000), ArgbPixel::to_color(0x00ffffff)].into(),
            width: 2,
            height: 1,
            has_color: true,
            has_alpha: true,
            wrap_s: Wrap::Repeat,
            wrap_t: Wrap::Clamp,
            combine: Combine::Modulate,
        };
        let state = FragmentState {
            textures: [Some(texture), None],
            alpha_threshold: 1.0,
            ..Default::default()
        };
        let indices = [[0, 1, 2], [2, 1, 3]];
        let mut vertices = quad(0.0, Vec4::ONE);
        for v in &mut vertices {
            if v.position.x > 0.0 {
                v.position *= 3.0;
            }
            v.tex_coords[0].x -= 1.0;
        }
        draw(&mut target, &vertices, &indices, &VertexState::default(), &state);
        draw(
            &mut target,
            &quad(0.5, Vec4::Y),
            &indices,
            &VertexState::default(),
            &FragmentState::default(),
        );
        let row = canvas.image().get_pixels(0, 1, 4);
        assert_eq!(
            row.into_iter().map(ArgbPixel::from_color).collect::<Vec<_>>(),
            [0xffff0000, 0xffff0000, 0xffff0000, 0x0000ff00]
        );
    }

    #[test]
    fn equal_depth_and_independent_write_masks() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(4, 4));
        let mut depth = [0.5; 16];
        let mut target = Target::new(&mut canvas, Some(&mut depth), true, VIEWPORT, VIEWPORT);
        let indices = [[0, 1, 2], [2, 1, 3]];
        let mut state = FragmentState {
            alpha_write: false,
            depth_write: false,
            ..Default::default()
        };
        draw(&mut target, &quad(-1.0, Vec4::ONE), &indices, &VertexState::default(), &state);
        state.color_write = false;
        state.alpha_write = true;
        state.blend = (BlendFactor::SourceAlpha, BlendFactor::One);
        draw(&mut target, &quad(0.0, Vec4::splat(0.5)), &indices, &VertexState::default(), &state);
        assert_eq!(ArgbPixel::from_color(canvas.image().get_pixel(1, 1)), 0x40ffffff);
    }

    #[test]
    fn winding_selects_visible_side_and_reverses_lighting() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(4, 4));
        let mut depth = [1.0; 16];
        let mut target = Target::new(&mut canvas, Some(&mut depth), true, VIEWPORT, VIEWPORT);
        let vertex = VertexState {
            material: Some(Material {
                ambient: Vec3::X,
                diffuse: Vec4::new(0.0, 1.0, 0.0, 1.0),
                emissive: Vec3::ZERO,
                specular: Vec3::ZERO,
                shininess: 0.0,
                track_color: false,
            }),
            lights: vec![
                Light {
                    source: LightSource::Ambient,
                    intensity: Vec3::splat(0.5),
                },
                Light {
                    source: LightSource::Directional { toward_light: -Vec3::Z },
                    intensity: Vec3::ONE,
                },
            ],
            two_sided: true,
            ..Default::default()
        };
        let vertices = quad(0.0, Vec4::ONE);
        let mut fragments = FragmentState {
            clockwise: true,
            ..Default::default()
        };
        // The two halves have opposite winding.
        let indices = [[0, 1, 2], [2, 3, 1]];
        draw(&mut target, &vertices, &indices, &vertex, &fragments);
        assert_eq!(ArgbPixel::from_color(target.canvas.image().get_pixel(0, 3)), 0);
        assert_eq!(ArgbPixel::from_color(target.canvas.image().get_pixel(3, 0)), 0xff800000);
        fragments.cull = Cull::Front;
        draw(&mut target, &vertices, &indices, &vertex, &fragments);
        assert_eq!(ArgbPixel::from_color(target.canvas.image().get_pixel(0, 3)), 0xff80ff00);
    }

    #[test]
    fn flat_shading_preserves_clipped_provoking_vertex_and_fog_preserves_alpha() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(4, 4));
        let mut depth = [1.0; 16];
        let mut target = Target::new(&mut canvas, Some(&mut depth), true, VIEWPORT, VIEWPORT);
        let mut vertices = quad(-0.5, Vec4::ZERO);
        vertices[2].position.y = 2.0;
        vertices[2].color = Vec4::new(1.0, 0.0, 0.0, 0.25);
        let vertex = VertexState {
            model_view: Mat4::from_translation(Vec3::NEG_Z * 0.5),
            material: Some(Material {
                ambient: Vec3::ZERO,
                diffuse: Vec4::ZERO,
                emissive: Vec3::ZERO,
                specular: Vec3::ZERO,
                shininess: 1.0,
                track_color: true,
            }),
            lights: vec![Light {
                source: LightSource::Point {
                    position: Vec3::new(-1.0, 2.0, 0.0),
                    attenuation: Vec3::new(1.0, 1.0, 0.0),
                    spot: Some(Spot {
                        direction: -Vec3::Z,
                        cutoff_cos: 0.9,
                        exponent: 2.0,
                    }),
                },
                intensity: Vec3::ONE,
            }],
            flat: true,
            ..Default::default()
        };
        let state = FragmentState {
            fog: Some(Fog {
                color: Vec3::Z,
                falloff: Falloff::Linear { near: 0.0, far: 2.0 },
            }),
            ..Default::default()
        };
        draw(&mut target, &vertices, &[[0, 1, 2]], &vertex, &state);
        assert_eq!(ArgbPixel::from_color(canvas.image().get_pixel(0, 3)), 0x40400080);
    }
}
