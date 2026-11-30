use alloc::{vec, vec::Vec};

use wie_backend::canvas::Color;

pub(super) type Result<T> = core::result::Result<T, &'static str>;
pub(super) type Matrix = [[f32; 4]; 4];
pub(super) type Vector = [f32; 3];

pub(super) const IDENTITY: Matrix = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

const MAGIC: &[u8] = b"\xabJSR184\xbb\r\n\x1a\n";
const MAX_SCENE_BYTES: usize = 16 * 1024 * 1024;

pub(super) fn unpack(file: &[u8]) -> Result<Vec<u8>> {
    let mut sections = Reader(file.strip_prefix(MAGIC).ok_or("Invalid M3G signature")?);
    let mut scene = Vec::new();
    while !sections.0.is_empty() {
        let section = sections.0;
        let compression = sections.byte()?;
        let size = sections.u32()?.checked_sub(13).ok_or("Invalid M3G section size")?;
        let length = sections.u32()?;
        let bytes = sections.take(size)?;
        let checksum = sections.u32()? as u32;
        if miniz_oxide::mz_adler32_oxide(miniz_oxide::MZ_ADLER32_INIT, &section[..size + 9]) != checksum {
            return Err("Invalid M3G section checksum");
        }
        if length > MAX_SCENE_BYTES - scene.len() {
            return Err("M3G scene is too large");
        }

        match compression {
            0 if length == bytes.len() => scene.extend_from_slice(bytes),
            1 => {
                let data = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(bytes, length).map_err(|_| "Invalid M3G compressed section")?;
                if data.len() != length {
                    return Err("Invalid M3G uncompressed length");
                }
                scene.extend_from_slice(&data);
            }
            _ => return Err("Unsupported or invalid M3G section"),
        }
    }
    Ok(scene)
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (head, tail) = self.0.split_at_checked(n).ok_or("Truncated M3G object")?;
        self.0 = tail;
        Ok(head)
    }

    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<usize> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()) as usize)
    }

    fn u32(&mut self) -> Result<usize> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()) as usize)
    }

    fn float(&mut self) -> Result<f32> {
        let x = f32::from_le_bytes(self.take(4)?.try_into().unwrap());
        if !x.is_finite() {
            return Err("Non-finite M3G number");
        }
        Ok(x)
    }

    fn vector(&mut self) -> Result<Vector> {
        Ok([self.float()?, self.float()?, self.float()?])
    }

    fn color(&mut self, has_alpha: bool) -> Result<Color> {
        let [r, g, b] = self.take(3)?.try_into().unwrap();
        let a = if has_alpha { self.byte()? } else { 255 };
        Ok(Color { r, g, b, a })
    }

    fn count(&mut self, element_bytes: usize) -> Result<usize> {
        let count = self.u32()?;
        if count > self.0.len() / element_bytes {
            return Err("Invalid M3G array length");
        }
        Ok(count)
    }

    fn indices(&mut self) -> Result<Vec<usize>> {
        let len = self.count(4)?;
        (0..len).map(|_| self.u32()).collect()
    }

    fn transformable(&mut self) -> Result<Node> {
        let (mut translation, mut scale, mut rotation) = ([0.0; 3], [1.0; 3], [0.0, 0.0, 0.0, 1.0]);
        if self.byte()? != 0 {
            translation = self.vector()?;
            scale = self.vector()?;
            let half_angle = self.float()? * core::f32::consts::PI / 360.0;
            let axis = normalize(self.vector()?);
            let sine = libm::sinf(half_angle);
            rotation = [axis[0] * sine, axis[1] * sine, axis[2] * sine, libm::cosf(half_angle)];
        }

        let mut extra = IDENTITY;
        if self.byte()? != 0 {
            for row in &mut extra {
                for value in row {
                    *value = self.float()?;
                }
            }
        }

        Ok(Node {
            translation,
            scale,
            rotation,
            extra,
            visible: true,
            alpha: 1.0,
        })
    }

    fn node(&mut self) -> Result<Node> {
        let mut node = self.transformable()?;
        node.visible = self.byte()? != 0;
        self.take(1)?;
        node.alpha = self.byte()? as f32 / 255.0;
        self.take(4)?;
        if self.byte()? != 0 {
            self.take(10)?; // Alignment target types and object references.
        }
        Ok(node)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Node {
    translation: Vector,
    scale: Vector,
    rotation: [f32; 4],
    extra: Matrix,
    pub visible: bool,
    pub alpha: f32,
}

impl Node {
    fn matrix(self) -> Matrix {
        let [x, y, z, w] = self.rotation;
        let mut m = [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y - z * w),
                2.0 * (x * z + y * w),
                self.translation[0],
            ],
            [
                2.0 * (x * y + z * w),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - x * w),
                self.translation[1],
            ],
            [
                2.0 * (x * z - y * w),
                2.0 * (y * z + x * w),
                1.0 - 2.0 * (x * x + y * y),
                self.translation[2],
            ],
            [0.0, 0.0, 0.0, 1.0],
        ];
        for row in &mut m[..3] {
            for (entry, scale) in row.iter_mut().zip(self.scale) {
                *entry *= scale;
            }
        }
        multiply(m, self.extra)
    }
}

pub(super) struct Object<'a> {
    pub id: i32,
    pub tracks: Vec<usize>,
    pub data: Data<'a>,
}

#[derive(Clone, Copy)]
pub(super) struct Compose {
    pub blend: u8,
    pub alpha_test: u8,
    pub depth_test: bool,
    pub depth_write: bool,
    pub color_write: bool,
    pub alpha_write: bool,
}

impl Default for Compose {
    fn default() -> Self {
        Self {
            blend: 68,
            alpha_test: 0,
            depth_test: true,
            depth_write: true,
            color_write: true,
            alpha_write: true,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Texture {
    pub transform: Matrix,
    pub image: usize,
    pub blend: u8,
    pub wrap_s: u8,
    pub wrap_t: u8,
}

#[derive(Clone, Copy)]
pub(super) struct VertexAttribute {
    pub index: usize,
    pub bias: Vector,
    pub scale: f32,
}

pub(super) struct Keyframes {
    pub duration: i32,
    interpolation: u8,
    repeat: u8,
    keys: Vec<(f32, Vec<f32>)>,
}

impl Keyframes {
    fn sample(&self, mut time: f32) -> Option<Vec<f32>> {
        if self.repeat == 193 && self.duration > 0 {
            time %= self.duration as f32;
            if time < 0.0 {
                time += self.duration as f32;
            }
        }
        let first = self.keys.first()?;
        if time <= first.0 {
            return Some(first.1.clone());
        }
        let Some((index, right)) = self.keys.iter().enumerate().find(|(_, key)| time <= key.0) else {
            return Some(self.keys.last()?.1.clone());
        };
        let left = &self.keys[index - 1];
        if self.interpolation == 180 || right.0 == left.0 {
            return Some(left.1.clone());
        }
        let a = (time - left.0) / (right.0 - left.0);
        let sign = if matches!(self.interpolation, 177 | 179) && left.1.iter().zip(&right.1).map(|(l, r)| l * r).sum::<f32>() < 0.0 {
            -1.0
        } else {
            1.0
        };
        Some(left.1.iter().zip(&right.1).map(|(l, r)| l * (1.0 - a) + a * r * sign).collect())
    }
}

pub(super) enum Data<'a> {
    Other,
    External(&'a str),
    World {
        children: Vec<usize>,
        camera: usize,
        background: usize,
    },
    Group(Node, Vec<usize>),
    Mesh {
        node: Node,
        buffer: usize,
        submeshes: Vec<(usize, usize)>,
    },
    Camera {
        node: Node,
        projection: u8,
        fovy: f32,
        aspect: f32,
        near: f32,
        far: f32,
    },
    Background {
        color: Color,
        clear: bool,
    },
    Light {
        node: Node,
        color: Color,
        mode: u8,
        intensity: f32,
    },
    Vertices(Vec<Vector>),
    VertexBuffer {
        color: Color,
        positions: VertexAttribute,
        normals: usize,
        texture: Option<VertexAttribute>,
    },
    Triangles(Vec<[usize; 3]>),
    Texture(Texture),
    Appearance {
        compose: usize,
        texture: usize,
        material: usize,
        polygon: usize,
    },
    Compose(Compose),
    Polygon {
        culling: u8,
        winding: u8,
    },
    Material {
        ambient: Color,
        diffuse: Color,
        emissive: Color,
    },
    Controller {
        speed: f32,
        weight: f32,
        start: i32,
        end: i32,
        reference: f32,
        world: i32,
    },
    Track {
        frames: usize,
        controller: usize,
        property: usize,
    },
    Keyframes(Keyframes),
}

pub(super) struct Scene<'a> {
    pub objects: Vec<Object<'a>>,
    pub world: usize,
}

impl<'a> Scene<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self> {
        let mut input = Reader(bytes);
        let mut objects = vec![Object {
            id: 0,
            tracks: Vec::new(),
            data: Data::Other,
        }];
        let mut world = 0;
        while !input.0.is_empty() {
            let kind = input.byte()?;
            let length = input.u32()?;
            let mut r = Reader(input.take(length)?);
            if kind == 255 {
                let url = r.0.strip_suffix(&[0]).ok_or("Invalid M3G external reference")?;
                let name = core::str::from_utf8(url).map_err(|_| "Invalid M3G resource name")?;
                objects.push(Object {
                    id: 0,
                    tracks: Vec::new(),
                    data: Data::External(name),
                });
                continue;
            }
            if kind == 0 {
                objects.push(Object {
                    id: 0,
                    tracks: Vec::new(),
                    data: Data::Other,
                });
                continue;
            }
            let id = r.u32()? as i32;
            let tracks = r.indices()?;
            let parameters = r.count(8)?;
            for _ in 0..parameters {
                r.take(4)?;
                let size = r.u32()?;
                r.take(size)?;
            }
            let data = match kind {
                1 => Data::Controller {
                    speed: r.float()?,
                    weight: r.float()?,
                    start: r.u32()? as i32,
                    end: r.u32()? as i32,
                    reference: r.float()?,
                    world: r.u32()? as i32,
                },
                2 => Data::Track {
                    frames: r.u32()?,
                    controller: r.u32()?,
                    property: r.u32()?,
                },
                3 => {
                    r.take(1)?;
                    let compose = r.u32()?;
                    r.take(4)?; // Fog.
                    let polygon = r.u32()?;
                    let material = r.u32()?;
                    let texture = r.indices()?.first().copied().unwrap_or(0);
                    Data::Appearance {
                        compose,
                        texture,
                        material,
                        polygon,
                    }
                }
                4 => {
                    let color = r.color(true)?;
                    r.take(23)?;
                    Data::Background {
                        color,
                        clear: r.byte()? != 0,
                    }
                }
                5 => {
                    let node = r.node()?;
                    let projection = r.byte()?;
                    if !matches!(projection, 49 | 50) {
                        return Err("Unsupported M3G camera projection");
                    }
                    Data::Camera {
                        node,
                        projection,
                        fovy: r.float()?,
                        aspect: r.float()?,
                        near: r.float()?,
                        far: r.float()?,
                    }
                }
                6 => Data::Compose(Compose {
                    depth_test: r.byte()? != 0,
                    depth_write: r.byte()? != 0,
                    color_write: r.byte()? != 0,
                    alpha_write: r.byte()? != 0,
                    blend: r.byte()?,
                    alpha_test: r.byte()?,
                }),
                9 => Data::Group(r.node()?, r.indices()?),
                11 => Data::Triangles(read_strips(r)?),
                12 => {
                    let node = r.node()?;
                    r.take(12)?; // Attenuation.
                    Data::Light {
                        node,
                        color: r.color(false)?,
                        mode: r.byte()?,
                        intensity: r.float()?,
                    }
                }
                14 => {
                    let node = r.node()?;
                    let buffer = r.u32()?;
                    let n = r.count(8)?;
                    let submeshes = (0..n).map(|_| Ok((r.u32()?, r.u32()?))).collect::<Result<_>>()?;
                    Data::Mesh { node, buffer, submeshes }
                }
                13 => {
                    let ambient = r.color(false)?;
                    let diffuse = r.color(true)?;
                    let emissive = r.color(false)?;
                    Data::Material { ambient, diffuse, emissive }
                }
                17 => {
                    let transform = r.transformable()?.matrix();
                    let image = r.u32()?;
                    r.take(3)?; // Blend color for FUNC_BLEND.
                    Data::Texture(Texture {
                        transform,
                        image,
                        blend: r.byte()?,
                        wrap_s: r.byte()?,
                        wrap_t: r.byte()?,
                    })
                }
                19 => Data::Keyframes(read_keyframes(r)?),
                8 => {
                    let culling = r.byte()?;
                    r.take(1)?;
                    Data::Polygon { culling, winding: r.byte()? }
                }
                20 => Data::Vertices(read_vertices(r)?),
                21 => {
                    let color = r.color(true)?;
                    let positions = read_attribute(&mut r)?;
                    let normals = r.u32()?;
                    r.take(4)?; // Optional vertex colors.
                    let count = r.count(20)?;
                    let texture = if count != 0 { Some(read_attribute(&mut r)?) } else { None };
                    Data::VertexBuffer {
                        color,
                        positions,
                        normals,
                        texture,
                    }
                }
                22 => {
                    r.node()?;
                    world = objects.len();
                    Data::World {
                        children: r.indices()?,
                        camera: r.u32()?,
                        background: r.u32()?,
                    }
                }
                _ => return Err("Unsupported M3G object"),
            };
            objects.push(Object { id, tracks, data });
        }
        if world == 0 {
            return Err("M3G scene has no World");
        }
        Ok(Self { objects, world })
    }

    pub fn get(&self, index: usize) -> Result<&Object<'a>> {
        self.objects.get(index).ok_or("Invalid M3G object reference")
    }

    pub fn animated_matrix(&self, mut node: Node, tracks: &[usize], time: f32) -> Result<(Matrix, f32)> {
        for &track in tracks {
            let Data::Track {
                frames,
                controller,
                property,
            } = self.get(track)?.data
            else {
                continue;
            };
            let Data::Keyframes(ref frames) = self.get(frames)?.data else { continue };
            let Data::Controller {
                speed,
                weight,
                start,
                end,
                reference,
                world,
            } = self.get(controller)?.data
            else {
                continue;
            };
            if weight == 0.0 || (start != end && (time < start as f32 || time >= end as f32)) {
                continue;
            }
            let Some(values) = frames.sample(reference + speed * (time - world as f32)) else {
                continue;
            };
            match (property, values.as_slice()) {
                (256, [alpha]) => node.alpha = alpha.clamp(0.0, 1.0),
                (268, [x, y, z, w]) => {
                    let n = libm::sqrtf(x * x + y * y + z * z + w * w);
                    if n > 0.0 {
                        node.rotation = [x / n, y / n, z / n, w / n];
                    }
                }
                (270, [x, y, z]) => node.scale = [*x, *y, *z],
                (270, [size]) => node.scale = [*size; 3],
                (275, [x, y, z]) => node.translation = [*x, *y, *z],
                (276, [visible]) if *visible < 0.5 => node.alpha = 0.0,
                _ => (),
            }
        }
        Ok((node.matrix(), if node.visible { node.alpha } else { 0.0 }))
    }
}

fn read_attribute(r: &mut Reader<'_>) -> Result<VertexAttribute> {
    Ok(VertexAttribute {
        index: r.u32()?,
        bias: r.vector()?,
        scale: r.float()?,
    })
}

fn read_vertices(mut r: Reader<'_>) -> Result<Vec<Vector>> {
    let width = r.byte()?;
    let components = r.byte()? as usize;
    let encoding = r.byte()?;
    let count = r.u16()?;
    if !matches!(width, 1 | 2) || !(2..=3).contains(&components) || encoding > 1 {
        return Err("Unsupported M3G vertex array format");
    }
    let mut previous = [0_i16; 3];
    let mut vertices = Vec::with_capacity(count);
    for _ in 0..count {
        let mut vertex = [0.0; 3];
        for j in 0..components {
            let v = if width == 1 { r.byte()? as i8 as i16 } else { r.u16()? as i16 };
            previous[j] = if encoding == 0 { v } else { previous[j].wrapping_add(v) };
            if width == 1 {
                previous[j] = previous[j] as i8 as i16;
            }
            vertex[j] = previous[j] as f32;
        }
        vertices.push(vertex);
    }
    Ok(vertices)
}

fn read_strips(mut r: Reader<'_>) -> Result<Vec<[usize; 3]>> {
    let encoding = r.byte()?;
    let width = match encoding & 127 {
        0 => 4,
        1 => 1,
        2 => 2,
        _ => return Err("Unsupported M3G index encoding"),
    };
    let index = |r: &mut Reader<'_>| match width {
        1 => Ok(r.byte()? as usize),
        2 => r.u16(),
        _ => r.u32(),
    };
    let (indices, first) = if encoding & 128 != 0 {
        let count = r.count(width)?;
        ((0..count).map(|_| index(&mut r)).collect::<Result<Vec<_>>>()?, 0)
    } else {
        (Vec::new(), index(&mut r)?)
    };
    let strips = r.indices()?;
    let mut triangles = Vec::new();
    let mut offset = 0usize;
    for len in strips {
        let end = offset.checked_add(len).ok_or("Invalid M3G strip length")?;
        let valid_indices = if encoding & 128 != 0 {
            end <= indices.len()
        } else {
            end.checked_sub(1).is_none_or(|last| first.checked_add(last).is_some())
        };
        if end > 1_000_000 || !valid_indices {
            return Err("Invalid M3G strip length");
        }
        let at = |i: usize| if encoding & 128 != 0 { indices[offset + i] } else { first + offset + i };
        for i in 2..len {
            let (a, b) = if i & 1 == 0 { (at(i - 2), at(i - 1)) } else { (at(i - 1), at(i - 2)) };
            triangles.push([a, b, at(i)]);
        }
        offset = end;
    }
    Ok(triangles)
}

fn read_keyframes(mut r: Reader<'_>) -> Result<Keyframes> {
    let interpolation = r.byte()?;
    let repeat = r.byte()?;
    let encoding = r.byte()?;
    let duration = r.u32()? as i32;
    let first = r.u32()?;
    let last = r.u32()?;
    let components = r.u32()?;
    let count = r.u32()?;
    if components == 0 || components > 4 || encoding > 2 || count > r.0.len() / 4 {
        return Err("Unsupported M3G animation encoding");
    }
    let mut bias = [0.0; 4];
    let mut scale = [1.0; 4];
    if encoding != 0 {
        for b in &mut bias[..components] {
            *b = r.float()?;
        }
        for s in &mut scale[..components] {
            *s = r.float()?;
        }
    }
    let mut keys = Vec::new();
    for i in 0..count {
        let time = r.u32()? as f32;
        let mut values = Vec::with_capacity(components);
        for j in 0..components {
            values.push(match encoding {
                1 => bias[j] + scale[j] * r.byte()? as f32 / 255.0,
                2 => bias[j] + scale[j] * r.u16()? as f32 / 65535.0,
                _ => r.float()?,
            });
        }
        if first <= i && i <= last {
            keys.push((time, values));
        }
    }
    Ok(Keyframes {
        duration,
        interpolation,
        repeat,
        keys,
    })
}

pub(super) fn multiply(a: Matrix, b: Matrix) -> Matrix {
    core::array::from_fn(|i| core::array::from_fn(|j| (0..4).map(|k| a[i][k] * b[k][j]).sum()))
}

pub(super) fn transform(m: Matrix, v: Vector, w: f32) -> Vector {
    core::array::from_fn(|i| m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2] + m[i][3] * w)
}

pub(super) fn dot(a: Vector, b: Vector) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn cross(a: Vector, b: Vector) -> Vector {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub(super) fn normalize(v: Vector) -> Vector {
    let n = libm::sqrtf(dot(v, v));
    if n > 0.0 { v.map(|x| x / n) } else { v }
}

pub(super) fn inverse(m: Matrix) -> Result<Matrix> {
    let [a, b, c] = core::array::from_fn::<_, 3, _>(|i| [m[0][i], m[1][i], m[2][i]]);
    let determinant = dot(a, cross(b, c));
    if determinant.abs() < 0.000001 {
        return Err("Non-invertible M3G camera transform");
    }
    let position = [m[0][3], m[1][3], m[2][3]];
    let mut result = IDENTITY;
    for (i, column) in [cross(b, c), cross(c, a), cross(a, b)].into_iter().enumerate() {
        let row = column.map(|x| x / determinant);
        result[i] = [row[0], row[1], row[2], -dot(row, position)];
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_a_compressed_section_and_checks_its_integrity() {
        let objects = b"test scene objects";
        let compressed = miniz_oxide::deflate::compress_to_vec_zlib(objects, 6);
        let mut section = vec![1];
        section.extend_from_slice(&(compressed.len() as u32 + 13).to_le_bytes());
        section.extend_from_slice(&(objects.len() as u32).to_le_bytes());
        section.extend_from_slice(&compressed);
        let checksum = miniz_oxide::mz_adler32_oxide(miniz_oxide::MZ_ADLER32_INIT, &section);
        section.extend_from_slice(&checksum.to_le_bytes());

        let mut file = MAGIC.to_vec();
        file.extend(section);
        assert_eq!(unpack(&file).unwrap(), objects);
        assert!(unpack(&file[..file.len() - 1]).is_err());
        *file.last_mut().unwrap() ^= 1;
        assert_eq!(unpack(&file), Err("Invalid M3G section checksum"));
    }
}
