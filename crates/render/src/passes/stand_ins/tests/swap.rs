//! The frame a piece replaces its stand-in, lit by the surface cache.

use super::*;
use rusty_components::{MaterialAsset, ShadowCasting};
use rusty_scene::create::{create_live_light, Primitive};

/// Every pixel's tile has asked, and its patches have settled.
const SETTLED: u32 = 128;

/// A floor and a red wall behind the eye, sunlit; the face the eye sees is lit by them alone.
fn yard(ssao: bool, bounced: bool) -> Scene {
    let mut scene = ssil::floor(Ssil {
        active: bounced,
        ..Default::default()
    });
    volume(&mut scene, |v| {
        (v.surface_cache.active, v.ssao.active) = (true, ssao);
        v.ssao.radius = 1.0;
    });
    lower(&mut scene);
    let wall = (Vec3::new(0.0, 2.0, 3.0), Vec3::new(12.0, 6.0, 0.2));
    ssil::block(&mut scene, "wall", wall, [0.9, 0.2, 0.2]);
    let sun = create_live_light(&mut scene, "Sun", Primitive::DirectionalLight);
    let toward = Vec3::new(0.0, -0.4, 1.0).normalize();
    scene.world.transform_mut(sun).expect("placed").rotation =
        glam::Quat::from_rotation_arc(Vec3::NEG_Z, toward);
    let grey = MaterialAsset {
        base_color: [0.8; 3],
        metallic: 0.0,
        roughness: 1.0,
        ..Default::default()
    };
    scene.materials.insert("blue".into(), grey);
    scene
}

#[test]
fn gpu_a_piece_that_replaces_its_stand_in_keeps_its_indirect_light() {
    let Some(mut r) = renderer() else { return };
    let grey = Block {
        base: Vec3::splat(0.8),
        ..block(AHEAD)
    };
    for (ssao, bounced) in [(false, false), (true, false), (false, true)] {
        let mut town = Town::spoilt(yard(ssao, bounced), &[grey], |_| {});
        let mut view = view(&r);
        town.scene.shader_time = 1.0;
        frames(&mut r, &mut view, &town.scene, SETTLED);
        assert_eq!(r.frame_counters.stand_ins, 1);
        let before = seen(&r, &view);
        let handle = arrive(&mut town);
        // Its shadow, which its stand-in had none of, would be a change of light.
        for id in town.scene.members(Some(handle)) {
            town.scene.world.mesh_mut(id).expect("the box").cast_shadows = ShadowCasting::Off;
        }
        // The switch, halfway through the fade, and the piece alone.
        for (time, stand_ins) in [(1.25, 1), (1.5, 1), (1.8, 0)] {
            town.scene.shader_time = time;
            frames(&mut r, &mut view, &town.scene, 1);
            assert_eq!(r.frame_counters.stand_ins, stand_ins);
            let after = seen(&r, &view);
            for (b, a) in before.into_iter().zip(after) {
                assert!(b.x > 1.5 * b.y, "the red wall lights it: {b}");
                // Lavapipe: 0.03, the ambient the box reflects and a stand-in does not.
                let off = (b - a).abs().max_element() / a.x;
                eprintln!("[stand-in] SSAO {ssao}, SSIL {bounced}, {time}: {off}");
                assert!(off < 0.05, "{b} to {a}, {time}");
            }
        }
    }
}
