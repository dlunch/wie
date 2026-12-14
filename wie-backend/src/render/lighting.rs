use glam::{Vec3, Vec4};

#[derive(Clone, Copy)]
pub enum LightSource {
    Ambient,
    Directional { toward_light: Vec3 },
    Point { position: Vec3, attenuation: Vec3, spot: Option<Spot> },
}

#[derive(Clone, Copy)]
pub struct Spot {
    pub direction: Vec3,
    pub cutoff_cos: f32,
    pub exponent: f32,
}

#[derive(Clone, Copy)]
pub struct Light {
    pub source: LightSource,
    pub intensity: Vec3,
}

pub struct Material {
    pub ambient: Vec3,
    pub diffuse: Vec4,
    pub emissive: Vec3,
    pub specular: Vec3,
    pub shininess: f32,
    pub track_color: bool,
}

impl Material {
    pub fn shade(&self, lights: &[Light], local_viewer: bool, position: Vec3, normal: Vec3, color: Vec4) -> Vec4 {
        let (ambient, diffuse) = if self.track_color {
            (color.truncate(), color)
        } else {
            (self.ambient, self.diffuse)
        };
        let viewer = if local_viewer { (-position).normalize_or_zero() } else { Vec3::Z };
        let mut result = self.emissive;
        for light in lights {
            let mut intensity = light.intensity;
            let direction = match light.source {
                LightSource::Ambient => {
                    result += intensity * ambient;
                    continue;
                }
                LightSource::Directional { toward_light } => toward_light,
                LightSource::Point {
                    position: origin,
                    attenuation,
                    spot,
                } => {
                    let delta = origin - position;
                    let d = delta.length();
                    let direction = delta.normalize_or_zero();
                    if let Some(spot) = spot {
                        let cos = spot.direction.dot(-direction);
                        if cos < spot.cutoff_cos {
                            continue;
                        }
                        intensity *= libm::powf(cos.min(1.0), spot.exponent);
                    }
                    intensity /= attenuation.dot(Vec3::new(1.0, d, d * d));
                    direction
                }
            };
            let cosine = normal.dot(direction);
            if cosine > 0.0 {
                let halfway = (direction + viewer).normalize_or_zero();
                let specular = libm::powf(normal.dot(halfway).clamp(0.0, 1.0), self.shininess);
                result += intensity * (cosine * diffuse.truncate() + specular * self.specular);
            }
        }
        result.clamp(Vec3::ZERO, Vec3::ONE).extend(diffuse.w)
    }
}
