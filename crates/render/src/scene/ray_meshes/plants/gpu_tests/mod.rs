//! That a plant's shape is the right one, or none, whatever was edited under it.

mod edits;
mod groups;

use glam::Vec3;

use crate::rays::probe::trace_tops;
use crate::Renderer;
use rusty_components::mesh::MeshData;
use rusty_components::{MaterialAsset, MaterialComponent, RenderMode};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

fn leaf() -> MaterialAsset {
    MaterialAsset {
        render_mode: RenderMode::Cutout,
        base_color: [0.1, 0.4, 0.05],
        transmission: 0.5,
        ..Default::default()
    }
}

fn slab(size: f32) -> MeshData {
    let (vertices, indices) = rusty_components::mesh::primitives::generate_box(size, size, size);
    MeshData {
        positions: vertices.iter().map(|v| v.position).collect(),
        indices,
        ..Default::default()
    }
}

/// Plants of the scene mesh `crown`, a 2 m box, 10 m apart.
fn wood(count: u32) -> (Scene, Vec<u32>) {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    scene.materials.insert("leaf".into(), leaf());
    scene.define_mesh("crown", slab(2.0)).unwrap();
    let ids = (0..count).map(|i| {
        let id = create_entity(&mut scene, "Plant", Some(Primitive::Box));
        let fresh = rusty_scene::mesh_library::resolve_shared(&scene, "crown").unwrap();
        rusty_scene::mesh_library::put_shared(&mut scene, id, fresh);
        let worn = MaterialComponent::new("leaf".to_string());
        scene.world.set_material(id, Some(worn));
        scene.world.transform_mut(id).unwrap().position.x = i as f32 * 10.0;
        scene.world.set_static(id, true);
        id
    });
    let ids = ids.collect();
    (scene, ids)
}

/// How high rays meet what stands at `x`.
fn top(r: &mut Renderer, scene: &Scene, x: f32) -> Option<f32> {
    r.extract_scene(scene);
    let ray = [(Vec3::new(x + 0.01, 10.0, 0.02), Vec3::NEG_Y, 50.0)];
    trace_tops(r, scene, &ray, true)[0].0.map(|h| 10.0 - h.t)
}

fn color(r: &Renderer, scene: &Scene, id: u32) -> Option<[f32; 3]> {
    let rs = r.retained.scene(scene.id())?;
    Some(rs.ray_meshes.of(rs.object(id)?)?.color)
}

/// Its crown fills 0.85 of the mesh.
fn about(found: Option<f32>, want: f32) -> bool {
    found.is_some_and(|f| (f - want).abs() < 0.02)
}
