//! What of a piece counts, and what its budget is.

use rusty_components::{LodGroupComponent, LodLevel, ShadowCasting};
use rusty_scene::create::{create_entity, Primitive};

use super::*;

#[test]
fn a_piece_that_shows_no_static_mesh_has_none() {
    let mut scene = Scene::new();
    assert_eq!(made(&scene), None);
    create_entity(&mut scene, "Pivot", None);
    create_entity(&mut scene, "Mover", Some(Primitive::Box));
    let off = block(&mut scene, "Off", Vec3::ZERO, Vec3::ONE);
    scene.world.set_active(off, false);
    let shadow = block(&mut scene, "Shadow", Vec3::ZERO, Vec3::ONE);
    scene.world.mesh_mut(shadow).expect("made").cast_shadows = ShadowCasting::ShadowsOnly;
    let flat = block(&mut scene, "Point", Vec3::ZERO, Vec3::ONE);
    scene.world.transform_mut(flat).expect("made").scale = Vec3::ZERO;
    assert_eq!(made(&scene), None);
}

#[test]
fn an_lod_group_counts_its_finest_level_alone() {
    let mut scene = Scene::new();
    let near = block(&mut scene, "House_LOD0", Vec3::ZERO, Vec3::splat(4.0));
    let far = block(
        &mut scene,
        "House_LOD1",
        Vec3::splat(-1.0),
        Vec3::splat(5.0),
    );
    let group = create_entity(&mut scene, "House", None);
    let level = |id| LodLevel {
        renderers: vec![id],
        ..Default::default()
    };
    let levels = vec![level(near), level(far)];
    scene.world.set_lod_group(
        group,
        Some(LodGroupComponent {
            levels,
            size: 4.0,
            ..Default::default()
        }),
    );
    let g = made(&scene).expect("a stand-in");
    assert_eq!(bounds(&g), (Vec3::ZERO, Vec3::splat(4.0)));
}

#[test]
fn the_same_piece_gives_the_same_bytes_on_any_thread() {
    let bytes = || {
        let g = made(&street(40)).expect("a stand-in");
        let v = g.vertices.iter().flat_map(|v| {
            let (p, n, uv) = (v.position, v.normal, v.uv);
            [p.x, p.y, p.z, n.x, n.y, n.z, uv.x, uv.y].map(f32::to_bits)
        });
        v.chain(g.indices.iter().copied()).collect::<Vec<u32>>()
    };
    let first = bytes();
    std::thread::scope(|s| {
        let others: Vec<_> = (0..4).map(|_| s.spawn(bytes)).collect();
        for other in others {
            assert!(other.join().expect("made") == first);
        }
    });
}

#[test]
fn a_budget_is_a_share_and_never_under_a_box() {
    let of = |triangle_share| {
        StandInSettings {
            triangle_share,
            ..Default::default()
        }
        .budget(5000)
    };
    assert_eq!(of(0.02), 100);
    assert_eq!(of(0.0), 12);
    assert_eq!(of(-1.0), 12);
    assert_eq!(of(7.0), 5000);
    assert_eq!(of(f32::NAN), 100);
}

#[test]
fn a_mesh_with_a_broken_place_is_left_out() {
    let mut scene = street(2);
    let whole = made(&scene).map(|g| bounds(&g));
    let bad = block(&mut scene, "Bad", Vec3::ZERO, Vec3::ONE);
    scene.world.transform_mut(bad).expect("made").position.y = f32::NAN;
    assert_eq!(made(&scene).map(|g| bounds(&g)), whole);
}
