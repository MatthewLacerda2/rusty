//! The cut city's stand-ins, written as a bake would.

use std::path::Path;

use glam::{Vec2, Vec3};
use rusty::asset::lightmap_page::bc6h_level;
use rusty::asset::texture_import::bc7_srgb_level;
use rusty::scene::streaming::stand_in::{stand_in_path, StandInVertex};
use rusty::scene::streaming::{Atlas, StandIn, WorldManifest};

/// Gives every piece of the cut city a stand-in that fills its box and glows green.
pub fn bake(dir: &Path) {
    let file = dir.join("city.world.json");
    let mut world: WorldManifest =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    for piece in &mut world.pieces {
        let size = piece.max - piece.min;
        let (vertices, indices) =
            rusty::components::mesh::primitives::generate_box(size.x, size.y, size.z);
        let centre = (piece.min + piece.max) / 2.0;
        let vertices = vertices.iter().map(|v| StandInVertex {
            position: centre + Vec3::from(v.position),
            normal: v.normal.into(),
            uv: Vec2::splat(0.5),
        });
        let atlas = Atlas {
            edge: 4,
            base: vec![bc7_srgb_level(4, &[Vec3::ZERO; 16], 1)],
            emission: Some(vec![bc6h_level(4, &[Vec3::Y; 16], 1)]),
        };
        let stand_in = StandIn::new(vertices.collect(), indices, atlas).unwrap();
        let name = stand_in_path(&piece.scene);
        stand_in.save(&dir.join(&name)).unwrap();
        piece.stand_in = Some(name);
    }
    std::fs::write(&file, world.to_json().unwrap()).unwrap();
}
