//! stored-format: `assets/ray_meshes/<name>.glb`, a shape no camera draws
//!
//! `Editor.BakeRayMesh`: a trunk and a crown in an object's bounds, its leaves' mean colour.

mod measure;
mod shape;

use rusty_edit::authoring::rendering::mesh as ops;
use rusty_scene::Scene;

use super::impostor::{check_name, subject::Subject, write};
use measure::Measured;

pub const DIR: &str = "assets/ray_meshes";
pub const DEFAULT_FILL: f32 = 0.85;

/// `fill` is the crown's share of its leaves' bounds, each way. The entity that names the shape.
pub fn bake_ray_mesh(scene: &mut Scene, id: u32, name: &str, fill: f32) -> Result<u32, String> {
    check_name(name)?;
    if scene.is_playing() {
        return Err("it edits the scene: Stop first".into());
    }
    if !(fill > 0.0 && fill <= 1.0) {
        return Err("fill must be over 0 and at most 1".into());
    }
    let subject = Subject::of(scene, id)?;
    let measured = Measured::of(&subject)?;
    let wearer = measured.wearer;
    let shape = shape::Shape::of(&measured, fill);
    std::fs::create_dir_all(DIR).map_err(|e| format!("{DIR}: {e}"))?;
    let file = format!("{DIR}/{name}.glb");
    write(&file, &shape.glb(name))?;
    rusty_asset::import_and_sync_sidecar(std::path::Path::new(&file))
        .map_err(|e| format!("{file}: {e}"))?;
    let mut mesh = (scene.world.mesh_mut(wearer)).ok_or("its mesh is gone")?;
    ops::set_ray_mesh(&mut mesh, &format!("{file}::{name}"));
    ops::set_ray_mesh_color(&mut mesh, measured.color.to_array());
    Ok(wearer)
}

#[cfg(test)]
mod tests;
