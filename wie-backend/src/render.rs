pub mod fragment;
pub mod lighting;
pub mod rasterizer;
pub mod target;
pub mod texture;
pub mod vertex;

use glam::Vec4;

use crate::canvas::Color;

impl From<Color> for Vec4 {
    fn from(color: Color) -> Self {
        Self::new(color.r as f32, color.g as f32, color.b as f32, color.a as f32) / 255.0
    }
}

#[cfg(test)]
mod test {
    use alloc::{vec, vec::Vec};

    use glam::{Mat4, Vec3, Vec4};

    use crate::canvas::{ArgbPixel, Canvas, Clip, ImageBufferCanvas, PixelType, Rgb565Pixel, VecImageBuffer};

    use super::{
        fragment::{BlendEquation, BlendFactor, Cull, Falloff, Fog, FragmentState},
        lighting::{Light, LightSource, Material, Spot},
        rasterizer::{ScreenVertex, line},
        target::Target,
        texture::{Combine, Texture, Wrap},
        vertex::{Vertex, VertexState, draw},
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
    fn line_interpolates_colour_and_leaves_out_its_end_point() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::new(4, 4));
        let mut target = Target::new(&mut canvas, None, false, VIEWPORT, VIEWPORT);
        let [start, end] = [(0.5, Vec4::new(1.0, 0.0, 0.0, 1.0)), (3.5, Vec4::new(0.0, 1.0, 0.0, 1.0))].map(|(xy, color)| ScreenVertex {
            position: Vec3::new(xy, xy, 0.0),
            inv_w: 1.0,
            colors: [color; 2],
            eye_z: 0.0,
            tex_coords: [Vec3::ZERO; 2],
        });
        line(&mut target, [start, end], &FragmentState::default());
        let diagonal: Vec<_> = (0..4).map(|i| ArgbPixel::from_color(canvas.image().get_pixel(i, i))).collect();
        assert_eq!(diagonal, [0xffff0000, 0xffaa5500, 0xff55aa00, 0]);
    }

    #[test]
    fn reverse_subtract_takes_the_source_from_the_destination_and_stops_at_zero() {
        let mut canvas = ImageBufferCanvas::new(VecImageBuffer::<ArgbPixel>::from_raw(4, 4, vec![0xff804020; 16]));
        let mut target = Target::new(&mut canvas, None, false, VIEWPORT, VIEWPORT);
        let state = FragmentState {
            blend: (BlendFactor::One, BlendFactor::One),
            blend_equation: BlendEquation::ReverseSubtract,
            ..Default::default()
        };
        let color = Vec4::from(ArgbPixel::to_color(0xff408000));
        draw(&mut target, &quad(0.0, color), &[[0, 1, 2], [2, 1, 3]], &VertexState::default(), &state);
        assert_eq!(ArgbPixel::from_color(canvas.image().get_pixel(1, 1)), 0xff400020);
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
        assert_eq!(ArgbPixel::from_color(canvas.image().get_pixel(0, 3)), 0);
        assert_eq!(ArgbPixel::from_color(canvas.image().get_pixel(3, 0)), 0xff800000);
        let mut target = Target::new(&mut canvas, Some(&mut depth), true, VIEWPORT, VIEWPORT);
        fragments.cull = Cull::Front;
        draw(&mut target, &vertices, &indices, &vertex, &fragments);
        assert_eq!(ArgbPixel::from_color(canvas.image().get_pixel(0, 3)), 0xff80ff00);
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
