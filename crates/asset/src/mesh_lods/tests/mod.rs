mod dropped;
mod honest;
mod refused;
mod runs;
mod shapes;
mod skinned;
mod solid;

mod turned;

use glam::Vec3;

use super::MeshLod;
use crate::mesh_data::SubMesh;

/// With its levels made, as an import makes them.
fn levelled(mut sub: SubMesh) -> SubMesh {
    super::apply(&mut sub, true);
    sub
}

fn levels(sub: &SubMesh) -> &[MeshLod] {
    sub.lods.as_ref().map_or(&[], |l| &l.levels)
}

fn counts(sub: &SubMesh) -> Vec<usize> {
    levels(sub).iter().map(|l| l.indices.len() / 3).collect()
}

fn at(sub: &SubMesh, i: u32) -> Vec3 {
    sub.vertices[i as usize].position.into()
}

fn corners(sub: &SubMesh, t: &[u32]) -> [Vec3; 3] {
    [at(sub, t[0]), at(sub, t[1]), at(sub, t[2])]
}

fn area(sub: &SubMesh, triangles: &[u32]) -> f32 {
    let one = |t: &[u32]| {
        let [a, b, c] = corners(sub, t);
        (b - a).cross(c - a).length() * 0.5
    };
    triangles.chunks_exact(3).map(one).sum()
}
