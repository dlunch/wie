mod animation;
mod loader;
mod render;
pub mod scene;

use alloc::vec::Vec;
use core::mem;

use bitflags::bitflags;
use glam::{Mat4, Vec4};
use wie_backend::canvas::{ArgbPixel, Clip, PixelType};
use wie_m3g_core::{
    geometry::Ray,
    projection::{Projection, ProjectionParams},
};
use wie_util::Result;

use self::scene::{Background, Handle, Kind, Scene, Transformable};
use super::{
    Argument, Context, R_FAIL, ReturnValue,
    files::{read_file, recover_storage_failure},
    memory::cells,
};
use crate::vm::Vm;

// The result of an engine call that succeeds.
const R_OK: i32 = 0;

// The handle types of swv_engine_getHandleType.
const TYPE_GROUP: i32 = 8;
const TYPE_MESH: i32 = 14;

bitflags! {
    /// The colours of a material that swv_material_setColor sets.
    #[derive(Clone, Copy, Debug)]
    pub struct MaterialColors: i32 {
        const AMBIENT = 1024;
        const DIFFUSE = 2048;
        const EMISSIVE = 4096;
        const SPECULAR = 8192;
    }
}

impl Argument for MaterialColors {
    fn from_cell(cell: i32) -> Self {
        Self::from_bits_retain(cell)
    }
}

impl Argument for Handle {
    fn from_cell(cell: i32) -> Self {
        Self(cell)
    }
}

impl ReturnValue for Handle {
    fn into_cell(self) -> i32 {
        self.0
    }
}

fn store(vm: &mut Vm, address: i32, value: impl ReturnValue) -> Result<()> {
    let cell = cells(vm, address, 1)?.start;
    vm.cells[cell] = value.into_cell();
    Ok(())
}

fn load_floats<const N: usize>(vm: &Vm, address: i32) -> Result<[f32; N]> {
    let start = cells(vm, address, N)?.start;
    Ok(core::array::from_fn(|index| f32::from_cell(vm.cells[start + index])))
}

fn store_floats(vm: &mut Vm, address: i32, values: &[f32]) -> Result<()> {
    let cells = cells(vm, address, values.len())?;
    for (cell, &value) in vm.cells[cells].iter_mut().zip(values) {
        *cell = value.into_cell();
    }
    Ok(())
}

/// Stores a handle that the script has to release.
fn store_handle(context: &mut Context<'_>, address: i32, handle: Handle) -> Result<()> {
    context.library.scene.hold(handle);
    store(context.vm, address, handle)
}

pub async fn engine_initialize(_context: &mut Context<'_>) -> Result<i32> {
    tracing::debug!("swv_engine_initialize()");

    Ok(R_OK)
}

pub async fn engine_uninitialize(context: &mut Context<'_>) -> Result<()> {
    tracing::debug!("swv_engine_uninitialize()");

    context.library.scene = Scene::default();
    Ok(())
}

pub async fn engine_release_handle(context: &mut Context<'_>, handle: Handle) -> Result<()> {
    tracing::debug!("swv_engine_releaseHandle({handle:?})");

    context.library.scene.release(handle);
    Ok(())
}

pub async fn engine_get_handle_type(context: &mut Context<'_>, handle: Handle, type_out: i32) -> Result<()> {
    tracing::debug!("swv_engine_getHandleType({handle:?}, {type_out})");

    let handle_type = match context.library.scene.kind(handle) {
        Some(Kind::Group { .. }) => TYPE_GROUP,
        Some(Kind::Mesh(_)) => TYPE_MESH,
        _ => {
            tracing::warn!("Unknown Swerve handle type of {handle:?}");
            return Ok(());
        }
    };
    store(context.vm, type_out, handle_type)
}

pub async fn loader_load(context: &mut Context<'_>, name: i32, count_out: i32) -> Result<i32> {
    tracing::debug!("swv_loader_load({name}, {count_out})");

    store(context.vm, count_out, 0)?;
    let Some(data) = recover_storage_failure("swv_loader_load", None, read_file(context, name)).await? else {
        return Ok(0);
    };
    let roots = match loader::load(&mut context.library.scene, &data) {
        Ok(roots) => roots,
        Err(error) => {
            tracing::warn!("File {name} is not a valid M3G file: {error:?}");
            return Ok(0);
        }
    };
    let array = context.library.heap.allocate(context.vm, roots.len() as i32);
    if array == 0 {
        return Ok(0);
    }
    store(context.vm, count_out, roots.len() as i32)?;
    for (address, root) in (array..).zip(roots) {
        store_handle(context, address, root)?;
    }
    Ok(array)
}

pub async fn graphics3d_get_instance(context: &mut Context<'_>, handle_out: i32) -> Result<i32> {
    tracing::debug!("swv_graphics3d_getInstance({handle_out})");

    store_handle(context, handle_out, Handle::GRAPHICS3D)?;
    Ok(R_OK)
}

pub async fn graphics3d_get_width(context: &mut Context<'_>, graphics: Handle, width_out: i32) -> Result<()> {
    tracing::debug!("swv_graphics3d_getWidth({graphics:?}, {width_out})");

    let Some(Kind::Graphics3D(graphics)) = context.library.scene.kind(graphics) else {
        return Ok(());
    };
    store(context.vm, width_out, graphics.width as i32)
}

pub async fn graphics3d_get_height(context: &mut Context<'_>, graphics: Handle, height_out: i32) -> Result<()> {
    tracing::debug!("swv_graphics3d_getHeight({graphics:?}, {height_out})");

    let Some(Kind::Graphics3D(graphics)) = context.library.scene.kind(graphics) else {
        return Ok(());
    };
    store(context.vm, height_out, graphics.height as i32)
}

pub async fn graphics3d_set_back_buffer_data(
    context: &mut Context<'_>,
    graphics: Handle,
    width: i32,
    height: i32,
    pitch: i32,
    pixels: i32,
) -> Result<i32> {
    tracing::debug!("swv_graphics3d_setBackBufferData({graphics:?}, {width}, {height}, {pitch}, {pixels})");

    if pixels != 0 {
        tracing::warn!("Drawing to the LCD instead of the back buffer {pixels}");
    }
    let Some(Kind::Graphics3D(graphics)) = context.library.scene.kind_mut(graphics) else {
        return Ok(R_FAIL);
    };
    graphics.width = width as u32;
    graphics.height = height as u32;
    graphics.viewport = Clip {
        x: 0,
        y: 0,
        width: width as u32,
        height: height as u32,
    };
    Ok(R_OK)
}

pub async fn graphics3d_set_viewport(context: &mut Context<'_>, graphics: Handle, x: i32, y: i32, width: i32, height: i32) -> Result<i32> {
    tracing::debug!("swv_graphics3d_setViewport({graphics:?}, {x}, {y}, {width}, {height})");

    let Some(Kind::Graphics3D(graphics)) = context.library.scene.kind_mut(graphics) else {
        return Ok(R_FAIL);
    };
    graphics.viewport = Clip {
        x,
        y,
        width: width as u32,
        height: height as u32,
    };
    Ok(R_OK)
}

pub async fn graphics3d_render_world(context: &mut Context<'_>, graphics: Handle, world: Handle) -> Result<i32> {
    tracing::debug!("swv_graphics3d_renderWorld({graphics:?}, {world:?})");

    let library = &mut *context.library;
    let Some(Kind::Graphics3D(graphics)) = library.scene.kind(graphics) else {
        return Ok(R_FAIL);
    };
    library.scene.render_world(graphics, world, library.graphics.canvas());
    Ok(R_OK)
}

pub async fn background_create(context: &mut Context<'_>, handle_out: i32) -> Result<i32> {
    tracing::debug!("swv_background_create({handle_out})");

    let background = Background {
        color: ArgbPixel::to_color(0),
        color_clear: true,
        depth_clear: true,
    };
    let handle = context.library.scene.insert(Kind::Background(background).into());
    store_handle(context, handle_out, handle)?;
    Ok(R_OK)
}

pub async fn background_set_color_clear_enable(context: &mut Context<'_>, background: Handle, enable: i32) -> Result<()> {
    tracing::debug!("swv_background_setColorClearEnable({background:?}, {enable})");

    if let Some(Kind::Background(background)) = context.library.scene.kind_mut(background) {
        background.color_clear = enable != 0;
    }
    Ok(())
}

pub async fn background_set_color(context: &mut Context<'_>, background: Handle, argb: i32) -> Result<()> {
    tracing::debug!("swv_background_setColor({background:?}, {argb})");

    if let Some(Kind::Background(background)) = context.library.scene.kind_mut(background) {
        background.color = ArgbPixel::to_color(argb as u32);
    }
    Ok(())
}

pub async fn world_get_background(context: &mut Context<'_>, world: Handle, background_out: i32) -> Result<()> {
    tracing::debug!("swv_world_getBackground({world:?}, {background_out})");

    let Some(Kind::World(world)) = context.library.scene.kind(world) else {
        return Ok(());
    };
    let background = world.background;
    store_handle(context, background_out, background)
}

pub async fn world_get_active_camera(context: &mut Context<'_>, world: Handle, camera_out: i32) -> Result<()> {
    tracing::debug!("swv_world_getActiveCamera({world:?}, {camera_out})");

    let Some(Kind::World(world)) = context.library.scene.kind(world) else {
        return Ok(());
    };
    let camera = world.active_camera;
    store_handle(context, camera_out, camera)
}

pub async fn world_set_active_camera(context: &mut Context<'_>, world: Handle, camera: Handle) -> Result<i32> {
    tracing::debug!("swv_world_setActiveCamera({world:?}, {camera:?})");

    let Some(Kind::World(world)) = context.library.scene.kind_mut(world) else {
        return Ok(R_FAIL);
    };
    let previous = mem::replace(&mut world.active_camera, camera);
    context.library.scene.replace_reference(previous, camera);
    Ok(R_OK)
}

pub async fn world_set_background(context: &mut Context<'_>, world: Handle, background: Handle) -> Result<()> {
    tracing::debug!("swv_world_setBackground({world:?}, {background:?})");

    let Some(Kind::World(world)) = context.library.scene.kind_mut(world) else {
        return Ok(());
    };
    let previous = mem::replace(&mut world.background, background);
    context.library.scene.replace_reference(previous, background);
    Ok(())
}

pub async fn camera_get_projection_params(context: &mut Context<'_>, camera: Handle, capacity: i32, params_out: i32, type_out: i32) -> Result<i32> {
    tracing::debug!("swv_camera_getProjectionParams({camera:?}, {capacity}, {params_out}, {type_out})");

    let Some(Kind::Camera(projection)) = context.library.scene.kind(camera) else {
        return Ok(R_FAIL);
    };
    if let Projection::Parallel(params) | Projection::Perspective(params) = projection {
        let params = [params.fov_y_or_height, params.aspect_ratio, params.near, params.far];
        store_floats(context.vm, params_out, &params[..params.len().min(capacity as usize)])?;
    }
    store(context.vm, type_out, projection.type_code())?;
    Ok(R_OK)
}

pub async fn camera_set_perspective(
    context: &mut Context<'_>,
    camera: Handle,
    fov_y_degrees: f32,
    aspect_ratio: f32,
    near: f32,
    far: f32,
) -> Result<i32> {
    tracing::debug!("swv_camera_setPerspective({camera:?}, {fov_y_degrees}, {aspect_ratio}, {near}, {far})");

    let Some(Kind::Camera(projection)) = context.library.scene.kind_mut(camera) else {
        return Ok(R_FAIL);
    };
    *projection = Projection::Perspective(ProjectionParams {
        fov_y_or_height: fov_y_degrees,
        aspect_ratio,
        near,
        far,
    });
    Ok(R_OK)
}

pub async fn camera_get_projection_transform(context: &mut Context<'_>, camera: Handle, transform: Handle, type_out: i32) -> Result<i32> {
    tracing::debug!("swv_camera_getProjectionTransform({camera:?}, {transform:?}, {type_out})");

    let Some(Kind::Camera(projection)) = context.library.scene.kind(camera) else {
        return Ok(R_FAIL);
    };
    let type_code = projection.type_code();
    let Some(projection) = projection.matrix() else {
        return Ok(R_FAIL);
    };
    let Some(Kind::Transform(matrix)) = context.library.scene.kind_mut(transform) else {
        return Ok(R_FAIL);
    };
    *matrix = projection;
    store(context.vm, type_out, type_code)?;
    Ok(R_OK)
}

pub async fn transform_create(context: &mut Context<'_>, handle_out: i32) -> Result<i32> {
    tracing::debug!("swv_transform_create({handle_out})");

    let handle = context.library.scene.insert(Kind::Transform(Mat4::IDENTITY).into());
    store_handle(context, handle_out, handle)?;
    Ok(R_OK)
}

pub async fn transform_invert(context: &mut Context<'_>, transform: Handle) -> Result<i32> {
    tracing::debug!("swv_transform_invert({transform:?})");

    let Some(Kind::Transform(matrix)) = context.library.scene.kind_mut(transform) else {
        return Ok(R_FAIL);
    };
    let Some(inverse) = matrix.try_inverse() else {
        return Ok(R_FAIL);
    };
    *matrix = inverse;
    Ok(R_OK)
}

pub async fn transform_transform_points(context: &mut Context<'_>, transform: Handle, float_count: i32, vectors: i32) -> Result<i32> {
    tracing::debug!("swv_transform_transformPoints({transform:?}, {float_count}, {vectors})");

    let Some(Kind::Transform(matrix)) = context.library.scene.kind(transform) else {
        return Ok(R_FAIL);
    };
    let range = cells(context.vm, vectors, float_count as usize)?;
    for vector in context.vm.cells[range].as_chunks_mut::<4>().0 {
        let transformed = *matrix * Vec4::from_array(core::array::from_fn(|index| f32::from_cell(vector[index])));
        vector.copy_from_slice(&transformed.to_array().map(ReturnValue::into_cell));
    }
    Ok(R_OK)
}

pub async fn transform_transform(
    context: &mut Context<'_>,
    transform: Handle,
    vertices: Handle,
    vertex_count: i32,
    vectors_out: i32,
    w: i32,
) -> Result<i32> {
    tracing::debug!("swv_transform_transform({transform:?}, {vertices:?}, {vertex_count}, {vectors_out}, {w})");

    let (Some(Kind::Transform(matrix)), Some(Kind::VertexArray(vertices))) =
        (context.library.scene.kind(transform), context.library.scene.kind(vertices))
    else {
        return Ok(R_FAIL);
    };
    let w = if w != 0 { 1.0 } else { 0.0 };
    let transformed: Vec<f32> = vertices
        .vectors()
        .take(vertex_count as usize)
        .flat_map(|vertex| (*matrix * vertex.extend(w)).to_array())
        .collect();
    store_floats(context.vm, vectors_out, &transformed)?;
    Ok(R_OK)
}

pub async fn node_get_transform_to(context: &mut Context<'_>, node: Handle, target: Handle, transform: Handle, found_out: i32) -> Result<i32> {
    tracing::debug!("swv_node_getTransformTo({node:?}, {target:?}, {transform:?}, {found_out})");

    let matrix = context.library.scene.transform_to(node, target);
    store(context.vm, found_out, i32::from(matrix.is_some()))?;
    if let (Some(matrix), Some(Kind::Transform(transform))) = (matrix, context.library.scene.kind_mut(transform)) {
        *transform = matrix;
    }
    Ok(R_OK)
}

pub async fn node_get_parent(context: &mut Context<'_>, node: Handle, parent_out: i32) -> Result<()> {
    tracing::debug!("swv_node_getParent({node:?}, {parent_out})");

    let Some(node) = context.library.scene.node(node) else { return Ok(()) };
    let parent = node.parent;
    store_handle(context, parent_out, parent)
}

pub async fn node_is_rendering_enabled(context: &mut Context<'_>, node: Handle, enabled_out: i32) -> Result<()> {
    tracing::debug!("swv_node_isRenderingEnabled({node:?}, {enabled_out})");

    let Some(node) = context.library.scene.node(node) else { return Ok(()) };
    store(context.vm, enabled_out, i32::from(node.rendering))
}

pub async fn node_set_rendering_enable(context: &mut Context<'_>, node: Handle, enable: i32) -> Result<()> {
    tracing::debug!("swv_node_setRenderingEnable({node:?}, {enable})");

    if let Some(node) = context.library.scene.node_mut(node) {
        node.rendering = enable != 0;
    }
    Ok(())
}

pub async fn node_set_picking_enable(context: &mut Context<'_>, node: Handle, enable: i32) -> Result<()> {
    tracing::debug!("swv_node_setPickingEnable({node:?}, {enable})");

    if let Some(node) = context.library.scene.node_mut(node) {
        node.picking = enable != 0;
    }
    Ok(())
}

pub async fn node_set_alpha_factor(context: &mut Context<'_>, node: Handle, alpha: f32) -> Result<i32> {
    tracing::debug!("swv_node_setAlphaFactor({node:?}, {alpha})");

    let Some(node) = context.library.scene.node_mut(node) else {
        return Ok(R_FAIL);
    };
    node.alpha = alpha;
    Ok(R_OK)
}

pub async fn node_align(context: &mut Context<'_>, node: Handle, reference: Handle) -> Result<i32> {
    tracing::debug!("swv_node_align({node:?}, {reference:?})");

    context.library.scene.align(node, reference);
    Ok(R_OK)
}

pub async fn transformable_get_composite_transform(context: &mut Context<'_>, transformable: Handle, transform: Handle) -> Result<i32> {
    tracing::debug!("swv_transformable_getCompositeTransform({transformable:?}, {transform:?})");

    let Some(transformable) = context.library.scene.transformable(transformable) else {
        return Ok(R_FAIL);
    };
    let composite = transformable.composite();
    let Some(Kind::Transform(matrix)) = context.library.scene.kind_mut(transform) else {
        return Ok(R_FAIL);
    };
    *matrix = composite;
    Ok(R_OK)
}

pub async fn transformable_get_translation(context: &mut Context<'_>, transformable: Handle, vector_out: i32) -> Result<()> {
    tracing::debug!("swv_transformable_getTranslation({transformable:?}, {vector_out})");

    let Some(transformable) = context.library.scene.transformable(transformable) else {
        return Ok(());
    };
    store_floats(context.vm, vector_out, &transformable.translation.to_array())
}

pub async fn transformable_set_translation(context: &mut Context<'_>, transformable: Handle, vector: i32) -> Result<i32> {
    tracing::debug!("swv_transformable_setTranslation({transformable:?}, {vector})");

    let Some(transformable) = context.library.scene.transformable_mut(transformable) else {
        return Ok(R_FAIL);
    };
    transformable.translation = load_floats(context.vm, vector)?.into();
    Ok(R_OK)
}

pub async fn transformable_set_scale(context: &mut Context<'_>, transformable: Handle, vector: i32) -> Result<i32> {
    tracing::debug!("swv_transformable_setScale({transformable:?}, {vector})");

    let Some(transformable) = context.library.scene.transformable_mut(transformable) else {
        return Ok(R_FAIL);
    };
    transformable.scale = load_floats(context.vm, vector)?.into();
    Ok(R_OK)
}

pub async fn transformable_get_orientation(context: &mut Context<'_>, transformable: Handle, angle_axis_out: i32) -> Result<()> {
    tracing::debug!("swv_transformable_getOrientation({transformable:?}, {angle_axis_out})");

    let Some(transformable) = context.library.scene.transformable(transformable) else {
        return Ok(());
    };
    let (axis, angle) = transformable.orientation.to_axis_angle();
    store_floats(context.vm, angle_axis_out, &[angle.to_degrees(), axis.x, axis.y, axis.z])
}

pub async fn transformable_set_orientation(context: &mut Context<'_>, transformable: Handle, rotation: i32) -> Result<i32> {
    tracing::debug!("swv_transformable_setOrientation({transformable:?}, {rotation})");

    let Some(transformable) = context.library.scene.transformable_mut(transformable) else {
        return Ok(R_FAIL);
    };
    transformable.orientation = Transformable::rotation(load_floats(context.vm, rotation)?);
    Ok(R_OK)
}

pub async fn transformable_pre_rotate(context: &mut Context<'_>, transformable: Handle, rotation: i32) -> Result<i32> {
    tracing::debug!("swv_transformable_preRotate({transformable:?}, {rotation})");

    let Some(transformable) = context.library.scene.transformable_mut(transformable) else {
        return Ok(R_FAIL);
    };
    let rotation = Transformable::rotation(load_floats(context.vm, rotation)?);
    transformable.orientation = (rotation * transformable.orientation).normalize();
    Ok(R_OK)
}

pub async fn group_get_child(context: &mut Context<'_>, group: Handle, index: i32, child_out: i32) -> Result<i32> {
    tracing::debug!("swv_group_getChild({group:?}, {index}, {child_out})");

    let child = context.library.scene.children(group).get(index as usize).copied();
    store_handle(context, child_out, child.unwrap_or(Handle::NULL))?;
    Ok(R_OK)
}

pub async fn group_get_child_count(context: &mut Context<'_>, group: Handle, count_out: i32) -> Result<()> {
    tracing::debug!("swv_group_getChildCount({group:?}, {count_out})");

    let count = context.library.scene.children(group).len();
    store(context.vm, count_out, count as i32)
}

pub async fn group_pick_node(
    context: &mut Context<'_>,
    group: Handle,
    scope: i32,
    origin: i32,
    direction: i32,
    intersection: Handle,
    hit_out: i32,
) -> Result<i32> {
    tracing::debug!("swv_group_pickNode({group:?}, {scope}, {origin}, {direction}, {intersection:?}, {hit_out})");

    let ray = Ray {
        origin: load_floats(context.vm, origin)?.into(),
        direction: load_floats(context.vm, direction)?.into(),
    };
    let hit = context.library.scene.pick(group, scope, ray);
    store(context.vm, hit_out, i32::from(hit.is_some()))?;
    let Some(Kind::RayIntersection(intersection)) = context.library.scene.kind_mut(intersection) else {
        return Ok(R_FAIL);
    };
    if hit.is_some() {
        *intersection = hit;
    }
    Ok(R_OK)
}

pub async fn rayintersection_create(context: &mut Context<'_>, handle_out: i32) -> Result<i32> {
    tracing::debug!("swv_rayintersection_create({handle_out})");

    let handle = context.library.scene.insert(Kind::RayIntersection(None).into());
    store_handle(context, handle_out, handle)?;
    Ok(R_OK)
}

pub async fn rayintersection_get_distance(context: &mut Context<'_>, intersection: Handle, distance_out: i32) -> Result<()> {
    tracing::debug!("swv_rayintersection_getDistance({intersection:?}, {distance_out})");

    let Some(Kind::RayIntersection(Some(intersection))) = context.library.scene.kind(intersection) else {
        return Ok(());
    };
    store(context.vm, distance_out, intersection.distance)
}

pub async fn rayintersection_get_submesh_index(context: &mut Context<'_>, intersection: Handle, submesh_out: i32) -> Result<()> {
    tracing::debug!("swv_rayintersection_getSubmeshIndex({intersection:?}, {submesh_out})");

    let Some(Kind::RayIntersection(Some(intersection))) = context.library.scene.kind(intersection) else {
        return Ok(());
    };
    store(context.vm, submesh_out, intersection.submesh as i32)
}

pub async fn rayintersection_get_intersected(context: &mut Context<'_>, intersection: Handle, node_out: i32) -> Result<()> {
    tracing::debug!("swv_rayintersection_getIntersected({intersection:?}, {node_out})");

    let node = match context.library.scene.kind(intersection) {
        Some(Kind::RayIntersection(Some(intersection))) => intersection.node,
        _ => Handle::NULL,
    };
    store_handle(context, node_out, node)
}

pub async fn rayintersection_get_ray(context: &mut Context<'_>, intersection: Handle, capacity: i32, ray_out: i32) -> Result<i32> {
    tracing::debug!("swv_rayintersection_getRay({intersection:?}, {capacity}, {ray_out})");

    let Some(Kind::RayIntersection(Some(intersection))) = context.library.scene.kind(intersection) else {
        return Ok(R_FAIL);
    };
    let Ray { origin, direction } = intersection.ray;
    let ray = [origin.x, origin.y, origin.z, direction.x, direction.y, direction.z];
    store_floats(context.vm, ray_out, &ray[..ray.len().min(capacity as usize)])?;
    Ok(R_OK)
}

pub async fn mesh_get_vertex_buffer(context: &mut Context<'_>, mesh: Handle, vertices_out: i32) -> Result<()> {
    tracing::debug!("swv_mesh_getVertexBuffer({mesh:?}, {vertices_out})");

    let Some(Kind::Mesh(mesh)) = context.library.scene.kind(mesh) else {
        return Ok(());
    };
    let vertices = mesh.vertices;
    store_handle(context, vertices_out, vertices)
}

pub async fn mesh_set_appearance(context: &mut Context<'_>, mesh: Handle, submesh: i32, appearance: Handle) -> Result<i32> {
    tracing::debug!("swv_mesh_setAppearance({mesh:?}, {submesh}, {appearance:?})");

    let Some(Kind::Mesh(mesh)) = context.library.scene.kind_mut(mesh) else {
        return Ok(R_FAIL);
    };
    let Some(submesh) = mesh.submeshes.get_mut(submesh as usize) else {
        return Ok(R_FAIL);
    };
    let previous = mem::replace(&mut submesh.appearance, appearance);
    context.library.scene.replace_reference(previous, appearance);
    Ok(R_OK)
}

pub async fn vertexbuffer_get_positions(
    context: &mut Context<'_>,
    buffer: Handle,
    capacity: i32,
    scale_bias_out: i32,
    array_out: i32,
) -> Result<i32> {
    tracing::debug!("swv_vertexbuffer_getPositions({buffer:?}, {capacity}, {scale_bias_out}, {array_out})");

    let Some(Kind::VertexBuffer(buffer)) = context.library.scene.kind(buffer) else {
        return Ok(R_FAIL);
    };
    let positions = &buffer.positions;
    let array = positions.array;
    let scale_bias = [positions.scale, positions.bias.x, positions.bias.y, positions.bias.z];
    store_floats(context.vm, scale_bias_out, &scale_bias[..scale_bias.len().min(capacity as usize)])?;
    store_handle(context, array_out, array)?;
    Ok(R_OK)
}

pub async fn vertexbuffer_get_vertex_count(context: &mut Context<'_>, buffer: Handle, count_out: i32) -> Result<()> {
    tracing::debug!("swv_vertexbuffer_getVertexCount({buffer:?}, {count_out})");

    let Some(count) = context.library.scene.vertex_count(buffer) else {
        return Ok(());
    };
    store(context.vm, count_out, count as i32)
}

pub async fn vertexbuffer_set_default_color(context: &mut Context<'_>, buffer: Handle, argb: i32) -> Result<()> {
    tracing::debug!("swv_vertexbuffer_setDefaultColor({buffer:?}, {argb})");

    if let Some(Kind::VertexBuffer(buffer)) = context.library.scene.kind_mut(buffer) {
        buffer.default_color = ArgbPixel::to_color(argb as u32);
    }
    Ok(())
}

pub async fn appearance_get_material(context: &mut Context<'_>, appearance: Handle, material_out: i32) -> Result<()> {
    tracing::debug!("swv_appearance_getMaterial({appearance:?}, {material_out})");

    let Some(Kind::Appearance(appearance)) = context.library.scene.kind(appearance) else {
        return Ok(());
    };
    let material = appearance.material;
    store_handle(context, material_out, material)
}

pub async fn appearance_get_texture(context: &mut Context<'_>, appearance: Handle, unit: i32, texture_out: i32) -> Result<i32> {
    tracing::debug!("swv_appearance_getTexture({appearance:?}, {unit}, {texture_out})");

    let Some(Kind::Appearance(appearance)) = context.library.scene.kind(appearance) else {
        return Ok(R_FAIL);
    };
    let texture = appearance.textures.get(unit as usize).copied();
    store_handle(context, texture_out, texture.unwrap_or(Handle::NULL))?;
    Ok(R_OK)
}

pub async fn material_set_color(context: &mut Context<'_>, material: Handle, targets: MaterialColors, argb: i32) -> Result<i32> {
    tracing::debug!("swv_material_setColor({material:?}, {targets:?}, {argb})");

    let Some(Kind::Material(material)) = context.library.scene.kind_mut(material) else {
        return Ok(R_FAIL);
    };
    let color = Vec4::from(ArgbPixel::to_color(argb as u32));
    if targets.contains(MaterialColors::AMBIENT) {
        material.ambient = color.truncate();
    }
    if targets.contains(MaterialColors::DIFFUSE) {
        material.diffuse = color;
    }
    if targets.contains(MaterialColors::EMISSIVE) {
        material.emissive = color.truncate();
    }
    if targets.contains(MaterialColors::SPECULAR) {
        material.specular = color.truncate();
    }
    Ok(R_OK)
}

pub async fn image2d_get_width(context: &mut Context<'_>, image: Handle, width_out: i32) -> Result<()> {
    tracing::debug!("swv_image2d_getWidth({image:?}, {width_out})");

    let Some(Kind::Image2D(image)) = context.library.scene.kind(image) else {
        return Ok(());
    };
    store(context.vm, width_out, image.width as i32)
}

pub async fn image2d_get_height(context: &mut Context<'_>, image: Handle, height_out: i32) -> Result<()> {
    tracing::debug!("swv_image2d_getHeight({image:?}, {height_out})");

    let Some(Kind::Image2D(image)) = context.library.scene.kind(image) else {
        return Ok(());
    };
    store(context.vm, height_out, image.height as i32)
}

pub async fn object3d_find(context: &mut Context<'_>, object: Handle, user_id: i32, found_out: i32) -> Result<()> {
    tracing::debug!("swv_object3d_find({object:?}, {user_id}, {found_out})");

    let scene = &context.library.scene;
    let mut reachable = scene.reachable(object).into_iter();
    let found = reachable.find(|&handle| scene.object(handle).is_some_and(|object| object.user_id == user_id));
    let found = found.unwrap_or(Handle::NULL);
    store_handle(context, found_out, found)
}

pub async fn object3d_get_user_id(context: &mut Context<'_>, object: Handle, user_id_out: i32) -> Result<()> {
    tracing::debug!("swv_object3d_getUserID({object:?}, {user_id_out})");

    let Some(object) = context.library.scene.object(object) else {
        return Ok(());
    };
    store(context.vm, user_id_out, object.user_id)
}

pub async fn object3d_animate(context: &mut Context<'_>, object: Handle, world_time: i32, validity_out: i32) -> Result<i32> {
    tracing::debug!("swv_object3d_animate({object:?}, {world_time}, {validity_out})");

    store(context.vm, validity_out, context.library.scene.animate(object, world_time))?;
    Ok(R_OK)
}

pub async fn object3d_get_user_parameter(context: &mut Context<'_>, object: Handle, id: i32, capacity: i32, media: i32, size_out: i32) -> Result<()> {
    tracing::debug!("swv_object3d_getUserParameter({object:?}, {id}, {capacity}, {media}, {size_out})");

    let Some(object) = context.library.scene.object(object) else {
        return Ok(());
    };
    let parameter = object.user_parameters.get(&id).map_or(&[][..], Vec::as_slice);
    let copied = parameter.len().min(capacity as usize);
    let target = context.vm.media.byte_range(media, 0, copied)?;
    context.vm.media.bytes[target].copy_from_slice(&parameter[..copied]);
    store(context.vm, size_out, parameter.len() as i32)
}

pub async fn object3d_set_user_parameter(context: &mut Context<'_>, object: Handle, id: i32, size: i32, media: i32) -> Result<i32> {
    tracing::debug!("swv_object3d_setUserParameter({object:?}, {id}, {size}, {media})");

    let Some(object) = context.library.scene.object_mut(object) else {
        return Ok(R_FAIL);
    };
    let source = context.vm.media.byte_range(media, 0, size as usize)?;
    object.user_parameters.insert(id, context.vm.media.bytes[source].to_vec());
    Ok(R_OK)
}

pub async fn animationcontroller_get_active_interval_start(context: &mut Context<'_>, controller: Handle, start_out: i32) -> Result<()> {
    tracing::debug!("swv_animationcontroller_getActiveIntervalStart({controller:?}, {start_out})");

    let Some(Kind::AnimationController(controller)) = context.library.scene.kind(controller) else {
        return Ok(());
    };
    store(context.vm, start_out, controller.active_start)
}

pub async fn animationcontroller_get_active_interval_end(context: &mut Context<'_>, controller: Handle, end_out: i32) -> Result<()> {
    tracing::debug!("swv_animationcontroller_getActiveIntervalEnd({controller:?}, {end_out})");

    let Some(Kind::AnimationController(controller)) = context.library.scene.kind(controller) else {
        return Ok(());
    };
    store(context.vm, end_out, controller.active_end)
}

pub async fn animationcontroller_set_active_interval(context: &mut Context<'_>, controller: Handle, start: i32, end: i32) -> Result<i32> {
    tracing::debug!("swv_animationcontroller_setActiveInterval({controller:?}, {start}, {end})");

    let Some(Kind::AnimationController(controller)) = context.library.scene.kind_mut(controller) else {
        return Ok(R_FAIL);
    };
    controller.active_start = start;
    controller.active_end = end;
    Ok(R_OK)
}

pub async fn animationcontroller_get_position(context: &mut Context<'_>, controller: Handle, world_time: i32, position_out: i32) -> Result<()> {
    tracing::debug!("swv_animationcontroller_getPosition({controller:?}, {world_time}, {position_out})");

    let Some(Kind::AnimationController(controller)) = context.library.scene.kind(controller) else {
        return Ok(());
    };
    store(context.vm, position_out, controller.position(world_time))
}

pub async fn animationcontroller_set_position(context: &mut Context<'_>, controller: Handle, position: f32, world_time: i32) -> Result<i32> {
    tracing::debug!("swv_animationcontroller_setPosition({controller:?}, {position}, {world_time})");

    let Some(Kind::AnimationController(controller)) = context.library.scene.kind_mut(controller) else {
        return Ok(R_FAIL);
    };
    controller.reference_position = position;
    controller.reference_world_time = world_time;
    Ok(R_OK)
}

pub async fn animationcontroller_get_weight(context: &mut Context<'_>, controller: Handle, weight_out: i32) -> Result<()> {
    tracing::debug!("swv_animationcontroller_getWeight({controller:?}, {weight_out})");

    let Some(Kind::AnimationController(controller)) = context.library.scene.kind(controller) else {
        return Ok(());
    };
    store(context.vm, weight_out, controller.weight)
}

pub async fn animationcontroller_set_weight(context: &mut Context<'_>, controller: Handle, weight: f32) -> Result<i32> {
    tracing::debug!("swv_animationcontroller_setWeight({controller:?}, {weight})");

    let Some(Kind::AnimationController(controller)) = context.library.scene.kind_mut(controller) else {
        return Ok(R_FAIL);
    };
    controller.weight = weight;
    Ok(R_OK)
}

#[cfg(test)]
mod tests {
    use alloc::{vec, vec::Vec};

    use glam::Vec3;
    use wie_m3g_core::geometry::Ray;

    use super::{loader, scene::Scene};

    fn words(values: &[u32]) -> Vec<u8> {
        values.iter().flat_map(|value| value.to_le_bytes()).collect()
    }

    fn record(object_type: u8, fields: &[&[u8]]) -> Vec<u8> {
        let data = fields.concat();
        [&[object_type][..], &words(&[data.len() as u32]), &data].concat()
    }

    fn section(records: &[Vec<u8>]) -> Vec<u8> {
        let data = records.concat();
        let length = data.len() as u32;
        [&[0][..], &words(&[length + 13, length]), &data, &words(&[0])].concat()
    }

    #[test]
    fn loaded_mesh_is_picked_where_its_animation_moves_it_and_freed_with_its_world() {
        let one = 1f32.to_bits();
        let ten = 10f32.to_bits();
        let common = &words(&[0, 0, 0])[..];
        let node = &[0, 0, 1, 1, 255, 255, 255, 255, 255, 0][..];
        let objects = section(&[
            record(20, &[common, &[1, 3, 0, 3, 0], &[0, 0, 0, 2, 0, 0, 0, 2, 0]]),
            record(21, &[common, &[255; 4], &words(&[2, 0, 0, 0, one, 0, 0, 0])]),
            record(11, &[common, &[1, 0], &words(&[1, 3])]),
            record(3, &[common, &[0], &words(&[0; 5])]),
            record(
                19,
                &[
                    common,
                    &[176, 192, 0],
                    &words(&[100, 0, 1, 3, 2]),
                    &words(&[0, 0, 0, 0]),
                    &words(&[100, 0, 0, ten]),
                ],
            ),
            record(1, &[common, &words(&[one, one, 0, 0, 0, 0])]),
            record(2, &[common, &words(&[6, 7, 275])]),
            record(14, &[&words(&[0, 1, 8, 0]), node, &words(&[3, 1, 4, 5])]),
            record(22, &[common, node, &words(&[1, 9, 0, 0])]),
        ]);
        let size = 12 + 30 + objects.len() as u32;
        let header = section(&[record(0, &[&[1, 0, 0], &words(&[size, size]), &[0]])]);
        let file = [&b"\xbbSWERVE\xab\r\n\x1a\n"[..], &header, &objects].concat();

        let mut scene = Scene::default();
        let roots = loader::load(&mut scene, &file).unwrap();
        let world = roots[0];
        let mesh = scene.children(world)[0];
        scene.hold(world);

        assert_eq!(roots, vec![world]);
        assert_eq!(scene.animate(world, 50), 0);
        let ray = Ray {
            origin: Vec3::new(0.5, 0.5, 15.0),
            direction: Vec3::NEG_Z,
        };
        let hit = scene.pick(world, -1, ray).unwrap();
        assert_eq!((hit.node, hit.distance), (mesh, 10.0));

        scene.release(world);
        assert!(scene.object(world).is_none() && scene.object(mesh).is_none());
    }
}
