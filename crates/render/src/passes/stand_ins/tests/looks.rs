//! How a stand-in is lit: as a rough surface of its colour is, by the sun and the ambient.

use super::*;
use rusty_components::{LightMode, MaterialAsset, MaterialComponent};
use rusty_scene::create::{create_entity, create_live_light, Primitive};
use rusty_scene::{FogMode, FogSettings};

const GLOW: Vec3 = Vec3::new(0.0, 0.6, 0.0);

/// `sun` turns it to light the face the eye sees.
fn lit(sun: bool, ambient: f32) -> Scene {
    let mut scene = dark();
    scene.ambient_intensity = ambient;
    if sun {
        let id = create_live_light(&mut scene, "Sun", Primitive::DirectionalLight);
        let mut turned = scene.world.transform_mut(id).expect("placed");
        turned.rotation =
            glam::Quat::from_rotation_arc(Vec3::NEG_Y, Vec3::new(0.3, -0.5, -0.8).normalize());
    }
    scene
}

fn near(a: [i32; 3], b: [i32; 3], by: i32) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= by)
}

#[test]
fn gpu_a_stand_in_is_lit_as_the_piece_s_own_box_is() {
    let Some(mut r) = renderer() else { return };
    for (sun, ambient) in [(true, 0.0), (false, 1.0), (true, 1.0)] {
        let mut own = lit(sun, ambient);
        let id = create_entity(&mut own, "Box", Some(Primitive::Box));
        {
            let mut t = own.world.transform_mut(id).expect("placed");
            (t.position, t.scale) = (AHEAD, Vec3::splat(2.0));
        }
        let paint = MaterialAsset {
            base_color: RED.to_array(),
            metallic: 0.0,
            roughness: 1.0,
            ..Default::default()
        };
        own.materials.insert("red".into(), paint);
        own.world
            .set_material(id, Some(MaterialComponent::new("red".to_string())));
        let own = centre(&shot(&mut r, &own, &eye()).0);
        let town = Town::spoilt(lit(sun, ambient), &[block(AHEAD)], |_| {});
        let far = centre(&shot(&mut r, &town.scene, &eye()).0);
        eprintln!("[stand-in] sun {sun}, ambient {ambient}: own {own:?}, stand-in {far:?}");
        assert!(own[0] > 40, "the box is lit: {own:?}");
        // Lavapipe: equal. The box may also reflect a sky, a little.
        assert!(near(own, far, 3), "own {own:?}, stand-in {far:?}");
    }
}

/// The sun `lit` made, in this mode; `held` when a bake took it in.
fn turned(scene: &mut Scene, mode: LightMode, held: bool) {
    let id = scene.world.ids_with_light()[0];
    scene.world.light_mut(id).expect("the sun").mode = mode;
    if held {
        scene.lightmaps.took_in_baked(id);
    }
}

#[test]
fn gpu_a_sun_a_bake_holds_lights_a_stand_in_as_a_live_one_does() {
    let Some(mut r) = renderer() else { return };
    let mut far = |mode, held| {
        let mut scene = lit(true, 0.0);
        turned(&mut scene, mode, held);
        let town = Town::spoilt(scene, &[block(AHEAD)], |_| {});
        centre(&shot(&mut r, &town.scene, &eye()).0)
    };
    let live = far(LightMode::Realtime, false);
    assert!(live[0] > 40, "the sun lights it: {live:?}");
    assert_eq!(far(LightMode::Baked, true), live);
}

#[test]
fn gpu_emission_shows_with_no_light_and_nothing_else_does() {
    let Some(mut r) = renderer() else { return };
    let glowing = Block {
        glow: Some(GLOW),
        ..block(AHEAD)
    };
    let glow = centre(&shot(&mut r, &Town::new(&[glowing]).scene, &eye()).0);
    let plain = centre(&shot(&mut r, &Town::new(&[block(AHEAD)]).scene, &eye()).0);
    assert!(glow[1] > 100 && glow[0] < 10, "{glow:?}");
    assert!(plain.iter().all(|&c| c < 4), "{plain:?}");
}

#[test]
fn gpu_fog_hides_a_stand_in_as_it_hides_a_surface() {
    let Some(mut r) = renderer() else { return };
    let mut town = Town::spoilt(lit(true, 1.0), &[block(AHEAD)], |_| {});
    town.scene.fog = FogSettings {
        mode: FogMode::Linear,
        color: Vec3::new(0.0, 0.0, 1.0),
        start: 0.0,
        end: 4.0,
        ..Default::default()
    };
    let fogged = centre(&shot(&mut r, &town.scene, &eye()).0);
    assert!(fogged[2] > 200 && fogged[0] < 10, "{fogged:?}");
}

#[test]
fn gpu_a_stand_in_and_a_solid_hide_each_other_by_depth() {
    let Some(mut r) = renderer() else { return };
    for (z, hidden) in [(-3.0, true), (-12.0, false)] {
        for priming in [true, false] {
            r.depth_priming = priming;
            let mut scene = lit(true, 1.0);
            let id = create_entity(&mut scene, "Wall", Some(Primitive::Box));
            {
                let mut t = scene.world.transform_mut(id).expect("placed");
                (t.position, t.scale) = (Vec3::new(0.0, 0.0, z), Vec3::new(9.0, 9.0, 0.5));
            }
            let blue = MaterialAsset {
                base_color: [0.1, 0.1, 0.9],
                ..Default::default()
            };
            scene.materials.insert("blue".into(), blue);
            let blue = Some(MaterialComponent::new("blue".to_string()));
            scene.world.set_material(id, blue);
            let town = Town::spoilt(scene, &[block(AHEAD)], |_| {});
            let [red, _, blue] = centre(&shot(&mut r, &town.scene, &eye()).0);
            assert_eq!(blue > red, hidden, "wall at {z}, primed {priming}");
        }
    }
}
