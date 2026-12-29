//! What a mesh's print hashes of its vertices.

use rusty_components::MeshComponent;
use rusty_core::hash::Content;

/// Hashed apart, as a [`super::Watch`] keeps each by the mesh's revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Geometry,
    /// The geometry with its colours, which is its own hash where nothing tints.
    Painted,
    /// 0 where none fades.
    Alpha,
    Uvs,
}

impl Part {
    pub fn hash(self, mesh: &MeshComponent) -> u64 {
        let mut hash = Content::default();
        match self {
            Self::Geometry => return geometry(mesh, false),
            Self::Painted => return geometry(mesh, true),
            Self::Alpha if mesh.vertices.iter().all(|v| v.color[3] == u8::MAX) => return 0,
            Self::Alpha => (mesh.vertices.iter()).for_each(|v| hash.write(&v.color[3..])),
            Self::Uvs => (mesh.vertices.iter().flat_map(|v| v.tex_coords))
                .for_each(|f| hash.write(&f.to_bits().to_le_bytes())),
        }
        hash.finish()
    }
}

fn geometry(mesh: &MeshComponent, painted: bool) -> u64 {
    let mut hash = Content::default();
    for v in &mesh.vertices {
        let floats = v.position.iter().chain(&v.normal).chain(&v.lightmap_uv);
        floats.for_each(|f| hash.write(&f.to_bits().to_le_bytes()));
    }
    if painted && mesh.has_vertex_colors() {
        (mesh.vertices.iter()).for_each(|v| hash.write(&v.color[..3]));
    }
    mesh.indices
        .iter()
        .for_each(|i| hash.write(&i.to_le_bytes()));
    hash.finish()
}
