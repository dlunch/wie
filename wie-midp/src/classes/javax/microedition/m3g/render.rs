use alloc::{boxed::Box, vec, vec::Vec};

use wie_backend::canvas::{ArgbPixel, Color, Image, PixelType, VecImageBuffer};

use super::scene::{Compose, Data, IDENTITY, Matrix, Result, Scene, Texture, Vector, VertexAttribute, dot, inverse, multiply, normalize, transform};

#[derive(Default)]
pub(super) struct Overrides {
    pub texture: Option<(Box<dyn Image>, u8)>,
    pub texture_changed: bool,
    pub compose: Option<Compose>,
}

struct PositionedNode {
    index: usize,
    matrix: Matrix,
    alpha: f32,
}

struct Camera {
    view: Matrix,
    perspective: bool,
    half_width: f32,
    half_height: f32,
    near: f32,
    far: f32,
}

struct Light {
    color: [f32; 3],
    direction: Option<Vector>,
    position: Option<Vector>,
}

struct Vertex {
    x: f32,
    y: f32,
    inverse_w: f32,
    depth: f32,
    uv: [f32; 2],
    rgb: [f32; 3],
}

struct Surface<'a> {
    texture: Option<(&'a dyn Image, Texture)>,
    compose: Compose,
    culling: u8,
    winding: u8,
    alpha: f32,
}

pub(super) struct Viewport {
    pub width: u32,
    pub height: u32,
}

struct Frame {
    pixels: Vec<u32>,
    depths: Vec<f32>,
    width: usize,
    height: usize,
}

pub(super) fn render(
    scene: &Scene<'_>,
    images: &[Option<Box<dyn Image>>],
    overrides: &[Overrides],
    time: i32,
    viewport: Viewport,
) -> Result<VecImageBuffer<ArgbPixel>> {
    let width = viewport.width as usize;
    let height = viewport.height as usize;
    let count = width
        .checked_mul(height)
        .filter(|&n| n <= 4 * 1024 * 1024)
        .ok_or("M3G viewport is too large")?;
    let Data::World {
        ref children,
        camera,
        background,
    } = scene.get(scene.world)?.data
    else {
        return Err("M3G render target is not a World");
    };
    let mut nodes = Vec::new();
    position_nodes(scene, children, IDENTITY, 1.0, time as f32, &mut nodes)?;
    let Data::Camera {
        projection,
        fovy,
        aspect,
        near,
        far,
        ..
    } = scene.get(camera)?.data
    else {
        return Err("M3G world has no camera");
    };
    let eye = nodes.iter().find(|n| n.index == camera).ok_or("M3G camera is outside the world")?;
    let perspective = projection == 50;
    let half_height = if perspective {
        libm::tanf(fovy * core::f32::consts::PI / 360.0)
    } else {
        fovy / 2.0
    };
    if half_height <= 0.0 || aspect <= 0.0 || far <= near || (perspective && near <= 0.0) {
        return Err("Invalid M3G camera frustum");
    }
    let camera = Camera {
        view: inverse(eye.matrix)?,
        perspective,
        half_width: half_height * aspect,
        half_height,
        near,
        far,
    };

    let background = match scene.get(background)?.data {
        Data::Background { color, clear: true } => ArgbPixel::from_color(color),
        _ => 0,
    };
    let mut frame = Frame {
        pixels: vec![background; count],
        depths: vec![f32::INFINITY; count],
        width,
        height,
    };
    let lights: Vec<Light> = nodes
        .iter()
        .filter_map(|n| {
            let Data::Light { color, mode, intensity, .. } = scene.objects[n.index].data else {
                return None;
            };
            Some(Light {
                color: [color.r, color.g, color.b].map(|c| intensity * c as f32 / 255.0),
                direction: (mode == 129).then(|| normalize(transform(n.matrix, [0.0, 0.0, 1.0], 0.0))),
                position: (mode == 130 || mode == 131).then(|| transform(n.matrix, [0.0; 3], 1.0)),
            })
        })
        .collect();

    for n in &nodes {
        let Data::Mesh { buffer, ref submeshes, .. } = scene.get(n.index)?.data else {
            continue;
        };
        if n.alpha <= 0.0 {
            continue;
        }
        let Data::VertexBuffer {
            color,
            positions,
            normals,
            texture,
        } = scene.get(buffer)?.data
        else {
            return Err("M3G mesh lacks vertex data");
        };
        let Data::Vertices(ref pos) = scene.get(positions.index)?.data else {
            return Err("M3G mesh lacks vertex positions");
        };
        let normal_array = match &scene.get(normals)?.data {
            Data::Vertices(n) => n.as_slice(),
            _ => &[],
        };
        let uv_array = if let Some(attr) = texture {
            match &scene.get(attr.index)?.data {
                Data::Vertices(uv) => uv.as_slice(),
                _ => &[],
            }
        } else {
            &[]
        };
        let world_positions: Vec<Vector> = pos.iter().map(|v| transform(n.matrix, attribute(positions, *v), 1.0)).collect();
        let eye_positions: Vec<Vector> = world_positions.iter().map(|v| transform(camera.view, *v, 1.0)).collect();

        for &(indices, appearance) in submeshes {
            let Data::Triangles(ref triangles) = scene.get(indices)?.data else {
                return Err("M3G mesh lacks indices");
            };
            let (compose, texture_id, material, polygon) = match scene.get(appearance)?.data {
                Data::Appearance {
                    compose,
                    texture,
                    material,
                    polygon,
                } => (compose, texture, material, polygon),
                _ => (0, 0, 0, 0),
            };
            let base_compose = match scene.get(compose)?.data {
                Data::Compose(c) => c,
                _ => Compose::default(),
            };
            let override_ = overrides.get(appearance);
            let compose = override_.and_then(|a| a.compose).unwrap_or(base_compose);
            let texture_binding = if let Some((image, blend)) = override_.and_then(|a| a.texture.as_ref()) {
                Some((
                    image.as_ref(),
                    Texture {
                        image: 0,
                        transform: IDENTITY,
                        blend: *blend,
                        wrap_s: 241,
                        wrap_t: 241,
                    },
                ))
            } else if override_.is_some_and(|a| a.texture_changed) {
                None
            } else if let Data::Texture(texture) = scene.get(texture_id)?.data {
                images.get(texture.image).and_then(Option::as_deref).map(|image| (image, texture))
            } else {
                None
            };
            let (culling, winding) = match scene.get(polygon)?.data {
                Data::Polygon { culling, winding } => (culling, winding),
                _ => (160, 168),
            };

            let material = &scene.get(material)?.data;
            let alpha = n.alpha
                * match material {
                    Data::Material { diffuse, .. } => diffuse.a,
                    _ => color.a,
                } as f32
                / 255.0;
            let surface = Surface {
                compose,
                texture: texture_binding,
                culling,
                winding,
                alpha,
            };
            let vertices: Vec<Option<Vertex>> = eye_positions
                .iter()
                .enumerate()
                .map(|(index, &eye)| {
                    let depth = -eye[2];
                    if depth < camera.near || depth > camera.far {
                        return None;
                    }
                    let inverse_w = if camera.perspective { 1.0 / depth } else { 1.0 };
                    let uv = texture.zip(uv_array.get(index)).map(|(attr, &v)| attribute(attr, v)).unwrap_or([0.0; 3]);
                    let uv = surface.texture.map(|(_, t)| transform(t.transform, uv, 1.0)).unwrap_or(uv);
                    let normal = normal_array
                        .get(index)
                        .map(|&v| normalize(transform(n.matrix, v, 0.0)))
                        .unwrap_or([0.0, 0.0, 1.0]);
                    Some(Vertex {
                        x: (0.5 + 0.5 * eye[0] * inverse_w / camera.half_width) * width as f32,
                        y: (0.5 - 0.5 * eye[1] * inverse_w / camera.half_height) * height as f32,
                        depth: if camera.perspective { -inverse_w } else { depth },
                        inverse_w,
                        uv: [uv[0], uv[1]],
                        rgb: shade(material, color, normal, world_positions[index], &lights),
                    })
                })
                .collect();
            for &[a, b, c] in triangles {
                if let (Some(Some(a)), Some(Some(b)), Some(Some(c))) = (vertices.get(a), vertices.get(b), vertices.get(c)) {
                    frame.draw([a, b, c], &surface);
                }
            }
        }
    }
    Ok(VecImageBuffer::from_raw(viewport.width, viewport.height, frame.pixels))
}

fn position_nodes(scene: &Scene<'_>, children: &[usize], parent: Matrix, opacity: f32, time: f32, out: &mut Vec<PositionedNode>) -> Result<()> {
    // References in the file point to earlier objects. Keeping the parent index
    // in the traversal prevents invalid cycles from recursing indefinitely.
    let mut pending: Vec<_> = children.iter().rev().map(|&i| (i, scene.world, parent, opacity)).collect();
    while let Some((index, parent_index, matrix, alpha)) = pending.pop() {
        if index >= parent_index || out.len() >= scene.objects.len() {
            return Err("Invalid M3G scene graph");
        }
        let object = scene.get(index)?;
        let node = match &object.data {
            Data::Group(node, _) | Data::Mesh { node, .. } | Data::Camera { node, .. } | Data::Light { node, .. } => *node,
            _ => return Err("Invalid M3G node"),
        };
        let (local, local_alpha) = scene.animated_matrix(node, &object.tracks, time)?;
        let matrix = multiply(matrix, local);
        let alpha = alpha * local_alpha;
        out.push(PositionedNode { index, matrix, alpha });
        if let Data::Group(_, ref children) = object.data {
            pending.extend(children.iter().rev().map(|&child| (child, index, matrix, alpha)));
        }
    }
    Ok(())
}

fn attribute(attr: VertexAttribute, v: Vector) -> Vector {
    core::array::from_fn(|i| v[i] * attr.scale + attr.bias[i])
}

fn rgb(color: Color) -> [f32; 3] {
    [color.r, color.g, color.b].map(|v| v as f32 / 255.0)
}

fn shade(material: &Data<'_>, default: Color, normal: Vector, position: Vector, lights: &[Light]) -> [f32; 3] {
    let Data::Material { ambient, diffuse, emissive } = *material else {
        return rgb(default);
    };
    let ambient = rgb(ambient);
    let diffuse = rgb(diffuse);
    let mut result = rgb(emissive);
    for light in lights {
        let (material, weight) = if let Some(direction) = light.direction {
            (diffuse, dot(normal, direction).max(0.0))
        } else if let Some(source) = light.position {
            let direction = normalize(core::array::from_fn(|i| source[i] - position[i]));
            (diffuse, dot(normal, direction).max(0.0))
        } else {
            (ambient, 1.0)
        };
        for i in 0..3 {
            result[i] += material[i] * light.color[i] * weight;
        }
    }
    result.map(|v| v.clamp(0.0, 1.0))
}

fn edge(a: &Vertex, b: &Vertex, x: f32, y: f32) -> f32 {
    (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x)
}

impl Frame {
    fn draw(&mut self, [a, b, c]: [&Vertex; 3], state: &Surface<'_>) {
        let area = edge(a, b, c.x, c.y);
        if !area.is_finite() || area.abs() < 0.000001 {
            return;
        }
        let front = (area < 0.0) == (state.winding == 168);
        if (state.culling == 160 && !front) || (state.culling == 161 && front) {
            return;
        }

        let min_x = clamp_screen(a.x.min(b.x).min(c.x), self.width);
        let max_x = clamp_screen(a.x.max(b.x).max(c.x) + 1.0, self.width);
        let min_y = clamp_screen(a.y.min(b.y).min(c.y), self.height);
        let max_y = clamp_screen(a.y.max(b.y).max(c.y) + 1.0, self.height);
        let inv_area = 1.0 / area;
        for y in min_y..max_y {
            for x in min_x..max_x {
                let sx = x as f32 + 0.5;
                let sy = y as f32 + 0.5;
                let wa = edge(b, c, sx, sy) * inv_area;
                let wb = edge(c, a, sx, sy) * inv_area;
                let wc = 1.0 - wa - wb;
                if wa < 0.0 || wb < 0.0 || wc < 0.0 {
                    continue;
                }
                let depth = wa * a.depth + wb * b.depth + wc * c.depth;
                let i = y * self.width + x;
                if state.compose.depth_test && depth > self.depths[i] {
                    continue;
                }

                let lit = core::array::from_fn(|ch| wa * a.rgb[ch] + wb * b.rgb[ch] + wc * c.rgb[ch]);
                let mut rgb = lit;
                let mut alpha = state.alpha;
                if let Some((image, texture)) = state.texture {
                    let (u, v, w) = (wa * a.inverse_w, wb * b.inverse_w, wc * c.inverse_w);
                    let uv: [f32; 2] = core::array::from_fn(|j| (u * a.uv[j] + v * b.uv[j] + w * c.uv[j]) / (u + v + w));
                    let pixel = image.get_pixel(texel(uv[0], image.width(), texture.wrap_s), texel(uv[1], image.height(), texture.wrap_t));
                    let tex = [pixel.r, pixel.g, pixel.b].map(|v| v as f32 / 255.0);
                    let tex_alpha = pixel.a as f32 / 255.0;
                    match texture.blend {
                        228 => rgb = tex,
                        224 => rgb = core::array::from_fn(|i| (lit[i] + tex[i]).min(1.0)),
                        226 => rgb = core::array::from_fn(|i| lit[i] * (1.0 - tex_alpha) + tex[i] * tex_alpha),
                        _ => rgb = core::array::from_fn(|i| lit[i] * tex[i]),
                    }
                    if texture.blend != 226 {
                        alpha *= tex_alpha;
                    }
                }
                if alpha <= state.compose.alpha_test as f32 / 255.0 && state.compose.alpha_test != 0 {
                    continue;
                }
                if state.compose.depth_write {
                    self.depths[i] = depth;
                }
                let old = ArgbPixel::to_color(self.pixels[i]);
                let rgba = composite(rgb, alpha, old, state.compose);
                self.pixels[i] = ArgbPixel::from_color(rgba);
            }
        }
    }
}

fn composite(src: [f32; 3], alpha: f32, old: Color, state: Compose) -> Color {
    if !state.color_write {
        return Color {
            a: if state.alpha_write { channel(alpha) } else { old.a },
            ..old
        };
    }
    let dst = rgb(old);
    let dst_alpha = old.a as f32 / 255.0;
    let (out, out_alpha) = match state.blend {
        64 => {
            let a = alpha + dst_alpha * (1.0 - alpha);
            let c = if a == 0.0 {
                [0.0; 3]
            } else {
                core::array::from_fn(|i| (src[i] * alpha + dst[i] * dst_alpha * (1.0 - alpha)) / a)
            };
            (c, a)
        }
        65 => (core::array::from_fn(|i| dst[i] + src[i] * alpha), alpha + dst_alpha),
        66 | 67 => {
            let scale = if state.blend == 67 { 2.0 } else { 1.0 };
            (core::array::from_fn(|i| dst[i] * src[i] * scale), dst_alpha * alpha * scale)
        }
        _ => (src, alpha),
    };
    let [r, g, b] = out.map(channel);
    Color {
        r,
        g,
        b,
        a: if state.alpha_write { channel(out_alpha) } else { old.a },
    }
}

fn channel(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

fn texel(u: f32, size: u32, mode: u8) -> i32 {
    let coordinate = if mode == 241 { u - libm::floorf(u) } else { u.clamp(0.0, 1.0) };
    ((coordinate * size as f32) as u32).min(size - 1) as i32
}

fn clamp_screen(position: f32, dimension: usize) -> usize {
    (position as usize).min(dimension)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearer_triangle_occludes_a_later_triangle() {
        let mut frame = Frame {
            width: 8,
            height: 8,
            pixels: vec![0; 64],
            depths: vec![f32::INFINITY; 64],
        };
        let state = Surface {
            texture: None,
            compose: Compose::default(),
            culling: 162,
            winding: 168,
            alpha: 1.0,
        };
        let triangle = |rgb, depth| {
            [(0.0, 0.0), (7.0, 0.0), (0.0, 7.0)].map(|(x, y)| Vertex {
                x,
                y,
                rgb,
                depth,
                uv: [0.0; 2],
                inverse_w: 1.0,
            })
        };
        let [a, b, c] = triangle([1.0, 0.0, 0.0], 1.0);
        frame.draw([&a, &b, &c], &state);
        let [a, b, c] = triangle([0.0, 0.0, 1.0], 2.0);
        frame.draw([&a, &b, &c], &state);
        assert_eq!(frame.pixels[9], 0xffff0000);
        assert_eq!(frame.pixels[63], 0);
    }
}
