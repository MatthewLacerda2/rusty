use rusty_asset::lightmap_page::{Page, PageFormat};
use rusty_scene::streaming::StandIn;

use super::*;

/// Two charts closer than a texel would bleed into each other.
#[test]
fn faces_are_apart_in_the_atlas_whatever_the_size() {
    for size in [0.5, 1000.0] {
        let mut scene = Scene::new();
        block(&mut scene, "Box", Vec3::ZERO, Vec3::splat(size));
        let settings = StandInSettings::default();
        let g = geometry(&read(&scene), &settings).expect("a stand-in");
        assert_eq!(g.vertices.len(), 24);
        let faces: Vec<(Vec2, Vec2)> = (g.indices.chunks_exact(6))
            .map(|f| {
                let uv = f.iter().map(|&i| g.vertices[i as usize].uv);
                uv.fold((Vec2::MAX, Vec2::MIN), |(a, b), c| (a.min(c), b.max(c)))
            })
            .collect();
        for (i, a) in faces.iter().enumerate() {
            assert!((a.1 - a.0).min_element() > 0.2, "{size}: {a:?}");
            for b in &faces[i + 1..] {
                let gap = (a.0 - b.1).max(b.0 - a.1).max_element();
                assert!(gap * settings.atlas_edge as f32 > 2.0, "{size}: {gap}");
            }
        }
    }
}

#[test]
fn a_street_s_geometry_is_one_the_stored_format_takes() {
    let g = made(&street(40)).expect("a stand-in");
    let atlas = Page {
        format: PageFormat::Bc6h,
        edge: 4,
        levels: vec![vec![0; PageFormat::Bc6h.level_len(4)]],
    };
    let stored = StandIn::new(g.vertices.clone(), g.indices, atlas).expect("whole");
    assert_eq!(stored.vertices(), g.vertices);
}
