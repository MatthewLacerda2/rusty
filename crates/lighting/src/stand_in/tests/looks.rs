//! Reads a baked atlas back where the stand-in would show it.

use rusty_asset::lightmap_page::bc6h_texels;
use rusty_asset::texture_import::bc7_srgb_texels;
use rusty_components::{MaterialAsset, MaterialComponent};
use rusty_scene::streaming::{Atlas, StandIn};

use super::*;
use crate::lightmap::Drawn;

pub(super) struct Looks {
    pub geometry: Geometry,
    pub atlas: Atlas,
}

pub(super) fn share(triangle_share: f32) -> StandInSettings {
    StandInSettings {
        triangle_share,
        // Quicker than the default.
        atlas_edge: 128,
    }
}

pub(super) fn bake(piece: &BakeScene, triangle_share: f32) -> Looks {
    shown(
        piece,
        geometry(piece, &share(triangle_share)).expect("a stand-in"),
    )
}

/// What `geometry`, which may be another piece's, shows of `piece`.
pub(super) fn shown(piece: &BakeScene, geometry: Geometry) -> Looks {
    let settings = share(0.0);
    let atlas = atlas(piece, &geometry, &settings, 4, &BakeProgress::default());
    let atlas = atlas.expect("never cancelled");
    let (vertices, indices) = (geometry.vertices.clone(), geometry.indices.clone());
    StandIn::new(vertices, indices, atlas.clone()).expect("one the stored format takes");
    Looks { geometry, atlas }
}

/// Its mesh's colours shown.
pub(super) fn paint(scene: &mut Scene, id: u32, mut material: MaterialAsset) {
    material.vertex_colors = true;
    let name = format!("m{id}");
    scene.materials.insert(name.clone(), material);
    let material = MaterialComponent::new(&name);
    scene.world.set_material(id, Some(material));
}

pub(super) fn coloured(scene: &mut Scene, min: Vec3, max: Vec3, base_color: [f32; 3]) -> u32 {
    let id = block(scene, "Block", min, max);
    let material = MaterialAsset {
        base_color,
        ..Default::default()
    };
    paint(scene, id, material);
    id
}

impl Looks {
    /// Base colour and emission at `point`, on the face that looks along `normal`.
    pub fn at(&self, point: Vec3, normal: Vec3) -> Drawn {
        let edge = self.atlas.edge;
        let uv = self.uv(point, normal) * edge as f32;
        let texel = (uv.y as u32 * edge + uv.x as u32) as usize;
        let emission = self.atlas.emission.as_ref();
        [
            bc7_srgb_texels(edge, &self.atlas.base[0])[texel],
            emission.map_or(Vec3::ZERO, |e| bc6h_texels(edge, &e[0])[texel]),
        ]
    }

    fn uv(&self, point: Vec3, normal: Vec3) -> Vec2 {
        let on = |t: &[u32]| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| self.geometry.vertices[i as usize]);
            let (e1, e2) = (b.position - a.position, c.position - a.position);
            let n = e1.cross(e2);
            let (to, area) = (point - a.position, n.length_squared());
            let v = e1.cross(to).dot(n) / area;
            let u = to.cross(e2).dot(n) / area;
            let inside = u >= -1e-4 && v >= -1e-4 && u + v <= 1.0001;
            let near = to.dot(n.normalize()).abs() < 1e-2;
            let faces = n.normalize().dot(normal) > 0.99;
            (inside && near && faces).then(|| a.uv * (1.0 - u - v) + b.uv * u + c.uv * v)
        };
        let mut found = self.geometry.indices.chunks_exact(3).filter_map(on);
        found.next().expect("the point is on the stand-in")
    }
}

pub(super) fn near(got: Vec3, want: impl Into<Vec3>) {
    let want = want.into();
    let off = (got - want).abs().max_element();
    assert!(
        off <= 0.03 * want.max_element().max(1.0),
        "{got} for {want}"
    );
}
