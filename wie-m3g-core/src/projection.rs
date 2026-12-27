use glam::{Mat4, dcamera::rh::proj::opengl};

#[derive(Clone, Copy)]
pub enum Projection {
    Generic(Mat4),
    Parallel(ProjectionParams),
    Perspective(ProjectionParams),
}

#[derive(Clone, Copy)]
pub struct ProjectionParams {
    /// The field of view in degrees of a perspective projection, or the height of a parallel one.
    pub fov_y_or_height: f32,
    pub aspect_ratio: f32,
    pub near: f32,
    pub far: f32,
}

impl Projection {
    pub const GENERIC: i32 = 48;
    pub const PARALLEL: i32 = 49;
    pub const PERSPECTIVE: i32 = 50;

    pub fn type_code(&self) -> i32 {
        match self {
            Self::Generic(_) => Self::GENERIC,
            Self::Parallel(_) => Self::PARALLEL,
            Self::Perspective(_) => Self::PERSPECTIVE,
        }
    }

    /// The projection matrix, or `None` when the clipping planes coincide.
    pub fn matrix(&self) -> Option<Mat4> {
        // Build in double precision so 2 * near * far can exceed f32::MAX before division.
        match self {
            Self::Generic(matrix) => Some(*matrix),
            Self::Parallel(params) | Self::Perspective(params) if params.near == params.far => None,
            Self::Parallel(params) => {
                let y = f64::from(params.fov_y_or_height) * 0.5;
                let x = y * f64::from(params.aspect_ratio);
                Some(opengl::orthographic(-x, x, -y, y, params.near.into(), params.far.into()).as_mat4())
            }
            Self::Perspective(params) => {
                let fov_y = f64::from(params.fov_y_or_height).to_radians();
                Some(opengl::perspective(fov_y, params.aspect_ratio.into(), params.near.into(), params.far.into()).as_mat4())
            }
        }
    }
}
