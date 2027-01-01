//! Under a turning sun a static's caster is read once, and each frame's shadows are those of a
//! renderer that reads every object again.

use glam::{Mat4, Quat, Vec3};

use super::events_gpu_tests::EVENTS;
use super::look::Look;
use super::wood::{eye, wood, Pair, Wood};
use crate::scene::gpu_tests::skinned;
use rusty_components::{LodFadeMode, MaterialAsset, MaterialComponent};
use rusty_scene::create::{create_entity, Primitive};

const STEP: f32 = 0.004;

fn turn(wood: &mut Wood) {
    let mut t = wood.scene.world.transform_mut(wood.sun).unwrap();
    t.rotation = Quat::from_rotation_y(STEP) * t.rotation;
}

/// A crate of a material of its own, static.
fn worn(wood: &mut Wood, material: &str, x: f32) {
    let id = create_entity(&mut wood.scene, material, Some(Primitive::Box));
    let asset = MaterialAsset::default();
    wood.scene.materials.insert(material.into(), asset);
    let world = &mut wood.scene.world;
    world.transform_mut(id).unwrap().position = Vec3::new(x, 0.6, 0.0);
    world.set_material(id, Some(MaterialComponent::new(material)));
    world.set_static(id, true);
}

#[test]
fn gpu_a_turning_sun_reads_each_static_once_and_its_shadows_do_not_lag() {
    let Some(pair) = Pair::new() else {
        return;
    };
    let mut pair = pair.beside_a_walk();
    let mut wood = wood(6, LodFadeMode::None);
    pair.frame("the first frame", &wood.scene, &eye(2.0));
    let still = pair.sun();
    for step in 0..6 {
        turn(&mut wood);
        let [kept, walk] = pair.frame(&format!("turn {step}"), &wood.scene, &eye(2.0));
        assert_eq!(kept.ops.lists_remade, 0, "turn {step}: {kept:?}");
        assert!(kept.shadow_draws > 0 && walk.shadow_draws > 0);
    }
    let turned = pair.sun();
    let moved = still.iter().zip(&turned).all(|(a, b)| a != b);
    assert!(moved, "control: the sun's turn moves every cascade");
}

/// The far level's box is drawn until it is too small.
#[test]
fn gpu_a_kept_static_is_left_out_while_the_camera_finds_it_small() {
    let Some(pair) = Pair::new() else {
        return;
    };
    let mut pair = pair.beside_a_walk();
    let mut wood = wood(4, LodFadeMode::None);
    for (z, small) in [(30.0, false), (75.0, true), (30.0, false)] {
        turn(&mut wood);
        let [kept, _] = pair.frame(&format!("from {z}"), &wood.scene, &eye(z));
        assert_eq!(kept.shadow_size_culled > 0, small, "from {z}: {kept:?}");
    }
}

#[test]
fn gpu_every_event_under_a_turning_sun_shows_on_its_frame() {
    let Some(pair) = Pair::new() else {
        return;
    };
    let mut pair = pair.beside_a_walk();
    for fade in [LodFadeMode::None, LodFadeMode::CrossFade] {
        let mut wood = wood(4, fade);
        pair.frame("the first frame", &wood.scene, &eye(2.0));
        for (i, (name, event)) in EVENTS.iter().enumerate() {
            event(&mut wood);
            for z in [2.0, 2.0 + (i % 4) as f32 * 4.0] {
                turn(&mut wood);
                pair.frame(name, &wood.scene, &eye(z));
            }
        }
    }
}

/// A palette is set with no change stamped, so it is read by each sweep.
#[test]
fn gpu_a_static_with_a_palette_casts_todays_pose_as_the_sun_turns() {
    let Some(pair) = Pair::new() else {
        return;
    };
    let mut pair = pair.beside_a_walk();
    let mut wood = wood(2, LodFadeMode::None);
    let id = skinned(&mut wood.scene, Vec3::new(1.5, 0.6, 0.0));
    wood.scene.world.set_static(id, true);
    let pose = |wood: &mut Wood, x: f32| {
        let pose = Mat4::from_translation(Vec3::X * x);
        wood.scene.world.set_pose_palette(id, &[pose]);
    };
    pose(&mut wood, 0.0);
    pair.frame("the first frame", &wood.scene, &eye(3.0));
    for x in [0.5, 1.0] {
        pose(&mut wood, x);
        turn(&mut wood);
        pair.frame(&format!("posed at {x}"), &wood.scene, &eye(3.0));
    }
}

/// Alike, the two share the lesser slot's record; the other must not keep reading it.
#[test]
fn gpu_a_clip_whose_record_is_no_longer_shared_is_drawn_by_its_own() {
    let Some(mut pair) = Pair::new() else {
        return;
    };
    let look = Look::bake("impostor");
    let mut wood = wood(1, LodFadeMode::None);
    for (name, x) in [("one", 1.5), ("two", -1.5)] {
        worn(&mut wood, name, x);
        wood.wear(name, &look);
    }
    let mut draws = |wood: &mut Wood, at: &str| {
        turn(wood);
        let [kept, _] = pair.frame(at, &wood.scene, &eye(3.0));
        kept.shadow_draws
    };
    draws(&mut wood, "the first frame");
    let alike = draws(&mut wood, "alike");
    let tint = |wood: &mut Wood, rgb| {
        wood.scene.materials.get_mut("one").unwrap().base_color = rgb;
    };
    tint(&mut wood, [0.2, 0.9, 0.2]);
    assert!(draws(&mut wood, "apart") > alike, "two records, two draws");
    tint(&mut wood, MaterialAsset::default().base_color);
    assert_eq!(draws(&mut wood, "alike again"), alike);
}
