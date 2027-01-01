//! An object's leaves (what its `Cutout` materials draw) and its wood (the rest).

use glam::{Mat4, Vec3};

use rusty_components::mesh::{clip_runs, material_runs};
use rusty_components::RenderMode;
use rusty_lighting::plant::{faces_of, tint, Face, Tint};

use crate::bake::impostor::subject::Subject;

pub(super) struct Measured {
    pub leaves: Vec<Face>,
    pub wood: Vec<Face>,
    pub color: Vec3,
    /// The entity that names the shape: one drawing wood, whose own rays the shape's trunk
    /// takes over.
    pub wearer: u32,
    /// From the object's space to the wearer's.
    pub to_wearer: Mat4,
}

impl Measured {
    pub(super) fn of(subject: &Subject) -> Result<Self, String> {
        let scene = &subject.colour;
        let (mut leaves, mut wood) = (Vec::new(), Vec::new());
        let (mut leaf_sum, mut wood_sum) = (Vec3::ZERO, Vec3::ZERO);
        let mut wearer = None;
        for (copy, source) in subject.copies() {
            let place = scene.world.local_to_world(copy);
            let mesh = scene.world.mesh(copy).ok_or("its mesh is gone")?;
            let slots = scene.world.material(copy).map(|m| m.materials.len());
            let runs = clip_runs(mesh.index_ranges(), mesh.indices.len() as u32);
            for (slot, run) in material_runs(runs, slots) {
                let material = scene.material_entry_at(copy, slot).map(|(_, m)| m.clone());
                let material = material.unwrap_or_default();
                let corners = &mesh.indices[run.start as usize..run.end as usize];
                let (faces, [white, painted]) = faces_of(&mesh.vertices, corners, place);
                let vertex = match material.vertex_colors {
                    true => painted,
                    false => white,
                };
                let map = Tint::of(&material).and_then(|t| t.mean());
                let sum = tint(&material, map) * vertex;
                let leafy = material.render_mode == RenderMode::Cutout;
                if !leafy && !wearer.is_some_and(|(_, _, wooden)| wooden) {
                    wearer = Some((source, place, true));
                }
                match leafy {
                    true => (leaves.extend(faces), leaf_sum += sum),
                    false => (wood.extend(faces), wood_sum += sum),
                };
            }
            wearer.get_or_insert((source, place, false));
        }
        if leaves.is_empty() {
            // A bush of solid leaves: all of it is the crown.
            (leaves, leaf_sum) = (std::mem::take(&mut wood), wood_sum);
        }
        let (wearer, place, _) = wearer.ok_or("it shows no mesh")?;
        let to_wearer = place.inverse();
        let area: f32 = leaves.iter().map(|(_, area)| area).sum();
        match area.is_finite() && area > 0.0 && to_wearer.is_finite() {
            true => Ok(Self {
                leaves,
                wood,
                color: leaf_sum / area,
                wearer,
                to_wearer,
            }),
            false => Err("its meshes have no size".into()),
        }
    }
}
