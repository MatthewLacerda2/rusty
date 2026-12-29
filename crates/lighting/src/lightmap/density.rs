//! The lightmap density the next bake would give a mesh, for the `"LightmapDensity"` view.

use glam::Vec3;
use rusty_asset::MapRef;
use rusty_components::{MeshComponent, ReceiveGi, RenderMode};
use rusty_scene::lighting::settings::BakeSettings;
use rusty_scene::Scene;

use super::atlas::max_map_edge;
use super::gather::drawn_runs;
use super::input::{BakeMesh, BakeRun, BakeScene};
use super::maps::MapEncoding;
use super::raster::{lightmap_size, MIN_RESOLUTION};

impl BakeMesh {
    /// The bake's full mesh: its placed positions and normals, the UVs and flags.
    pub fn of_entity(
        scene: &Scene,
        id: u32,
        mesh: &MeshComponent,
        indices: Vec<u32>,
        runs: Vec<BakeRun>,
    ) -> Self {
        let matrix = scene.world.local_to_world(id);
        let normal_matrix = matrix.inverse().transpose();
        let mut bake = Self::placed(scene, id, mesh, indices, runs);
        bake.normals = mesh
            .vertices
            .iter()
            .map(|v| {
                let n = normal_matrix.transform_vector3(Vec3::from(v.normal));
                n.try_normalize().unwrap_or(Vec3::Y)
            })
            .collect();
        bake
    }

    /// What sizing reads: the placed positions, the lightmap UVs and the flags. No normals or
    /// colours, which only the bake's sampling reads.
    pub fn placed(
        scene: &Scene,
        id: u32,
        mesh: &MeshComponent,
        indices: Vec<u32>,
        runs: Vec<BakeRun>,
    ) -> Self {
        let matrix = scene.world.local_to_world(id);
        BakeMesh {
            entity: id,
            positions: mesh
                .vertices
                .iter()
                .map(|v| matrix.transform_point3(Vec3::from(v.position)))
                .collect(),
            lightmap_uvs: mesh.vertices.iter().map(|v| v.lightmap_uv.into()).collect(),
            indices,
            runs,
            cast_shadows: mesh.cast_shadows,
            scale_in_lightmap: mesh.scale_in_lightmap,
            // A light's own mesh draws unlit, so it would never read a lightmap.
            receive_gi: match scene.world.has_light(id) {
                true => ReceiveGi::LightProbes,
                false => mesh.receive_gi,
            },
            ..Default::default()
        }
    }
}

/// `asking`: how the materials that show the mesh's colours draw. An opaque one reads no alpha.
pub(super) fn read_colors(
    mesh: &MeshComponent,
    asking: impl Iterator<Item = RenderMode>,
) -> Vec<[u8; 4]> {
    let modes: Vec<RenderMode> = asking.collect();
    let see_through = modes.iter().any(|&m| m != RenderMode::Opaque);
    let fades = || mesh.vertices.iter().any(|v| v.color[3] != u8::MAX);
    let shows = !modes.is_empty() && mesh.has_vertex_colors();
    match shows || (see_through && fades()) {
        true => mesh.vertices.iter().map(|v| v.color).collect(),
        false => Vec::new(),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Density {
    pub edge: u32,
    pub clamped: bool,
}

impl BakeScene {
    pub fn density(scene: &Scene, id: u32, settings: &BakeSettings) -> Density {
        let none = Density::default();
        let Some(mesh) = scene.world.mesh(id) else {
            return none;
        };
        if !Self::takes_mesh(scene, id) || mesh.is_skinned() {
            return none;
        }
        let (indices, runs) = drawn_runs(scene, id, &mesh, &no_maps);
        if indices.is_empty() {
            return none;
        }
        let bake = BakeMesh::placed(scene, id, &mesh, indices, runs);
        if !bake.receives_lightmap() {
            return none;
        }
        let texels = settings.texels_per_unit * bake.scale_in_lightmap;
        let max = max_map_edge(settings.page());
        let Some(edge) = lightmap_size(&bake, texels, max) else {
            return none;
        };
        let wanted = lightmap_size(&bake, texels, u32::MAX).unwrap_or(edge);
        Density {
            edge,
            clamped: wanted > max.max(MIN_RESOLUTION),
        }
    }
}

fn no_maps(_: &MapRef, _: MapEncoding) -> Option<Vec3> {
    None
}
