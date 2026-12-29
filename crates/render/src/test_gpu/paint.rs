//! A mesh's own colours, for a test to draw.

use rusty_scene::Scene;

/// Gives `id` a mesh of its own, its vertices coloured (the primitives' ids are shared), and has
/// its materials show them.
pub(crate) fn paint(
    scene: &mut Scene,
    id: u32,
    color: impl Fn(&rusty_components::mesh::Vertex) -> [u8; 4],
) {
    let mesh = scene.world.mesh(id).expect("a mesh").clone();
    let vertices = mesh.vertices.iter().map(|v| v.with_color(color(v)));
    let vertices: Vec<_> = vertices.collect();
    let name = rusty_core::hash::content(bytemuck::cast_slice(&vertices));
    let painted = rusty_scene::MeshComponent::new(
        format!("Painted {name:x}"),
        vertices,
        mesh.indices.clone(),
    );
    scene.world.set_mesh(id, Some(painted));
    show_paint(scene, id, true);
}

/// Whether `id`'s materials multiply its mesh's colours in.
pub(crate) fn show_paint(scene: &mut Scene, id: u32, on: bool) {
    scene.ensure_material_key(id);
    let keys = scene.world.material(id).map(|m| m.materials.clone());
    for key in keys.unwrap_or_default() {
        if let Some(material) = scene.materials.get_mut(&key) {
            material.vertex_colors = on;
        }
    }
}
