//! The warning a bake planned with very many light probes gives before it traces.

use glam::Vec3;

use rusty_lighting::lightmap::{BakeMesh, BakeScene};
use rusty_scene::Scene;

/// A 1 km city wants about this many.
const MANY: usize = 250_000;
/// What a baked probe takes in `<scene>.lighting.json`.
const FILE_BYTES: usize = 850;
/// Meshes named.
const NAMED: usize = 3;

pub(super) fn warning(scene: &Scene, probes: usize) -> Option<String> {
    if probes <= MANY {
        return None;
    }
    let mut meshes: Vec<(f32, f32, u32)> = BakeScene::gather(scene, &|_, _| None)
        .meshes
        .iter()
        .filter_map(footprint)
        .collect();
    meshes.sort_by(|a, b| (b.0 * b.1).total_cmp(&(a.0 * a.1)).then(a.2.cmp(&b.2)));
    let named = meshes.iter().take(NAMED).map(|&(x, z, id)| {
        let name = scene.world.name(id).map(|n| n.to_string());
        let name = name.unwrap_or_default();
        format!("'{name}' (id {id}, {x:.0} x {z:.0} m)")
    });
    let named: Vec<String> = named.collect();
    Some(format!(
        "{probes} light probes planned, about {} MB of lighting file. Largest static \
         meshes: {}. For fewer, raise probeSpacing (Lighting.Bake(8)) or take far scenery out of \
         the static set (Scene.SetStatic(id, false)).",
        probes.saturating_mul(FILE_BYTES) / 1_000_000,
        named.join(", "),
    ))
}

/// Its width and depth, and its entity.
fn footprint(mesh: &BakeMesh) -> Option<(f32, f32, u32)> {
    let (lo, hi) = (mesh.positions.iter().copied().filter(|p| p.is_finite()))
        .map(|p| (p, p))
        .reduce(|a: (Vec3, Vec3), b| (a.0.min(b.0), a.1.max(b.1)))?;
    Some((hi.x - lo.x, hi.z - lo.z, mesh.entity))
}

#[cfg(test)]
#[path = "many_tests.rs"]
mod tests;
