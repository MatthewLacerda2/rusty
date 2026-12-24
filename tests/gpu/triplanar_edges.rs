//! Past the plain case: a `Triplanar` image under `Clamp` and `Mirror`, and a surface block's
//! lookup on a face seen from behind. Skips without an adapter.

use crate::gpu::height_map::Boost;
use crate::gpu::triplanar_faces::{look, name, quarters, scene, FACES};
use glam::Vec3;
use rusty::asset::sidecar::{self, ImportSettings, TextureSettings, WrapMode};
use rusty::components::RenderFace;
use rusty::scene::Scene;

/// The names of a face's four quarters, or `None` without an adapter.
fn seen(scene: &Scene, eye: Vec3, yaw: f32, pitch: f32, file: &str) -> Option<[char; 4]> {
    let img = look(scene, eye, yaw, pitch, file)?;
    Some([(40, 40), (56, 40), (40, 56), (56, 56)].map(|(x, y)| name(img.get_pixel(x, y))))
}

/// A box from the origin to 2 m under the default offset: each face covers one repeat.
#[test]
fn a_clamped_or_mirrored_image_fills_the_same_repeat_on_every_face() {
    for wrap_mode in [WrapMode::Clamp, WrapMode::Mirror] {
        let map = quarters(&format!("rusty_3076_{wrap_mode:?}.png"));
        let settings = ImportSettings {
            texture: TextureSettings {
                wrap_mode,
                ..Default::default()
            },
            ..Default::default()
        };
        sidecar::save(map.as_ref(), &settings).expect("write the sidecar");
        let mut scene = scene();
        let material = scene.materials.get_mut("m").expect("material");
        material.emissive_map = Some(map.into());
        material.offset = [0.0; 2];
        let id = scene.entity_ids()[0];
        scene.world.transform_mut(id).unwrap().position = Vec3::ONE;
        for (face, out, _, yaw, pitch) in FACES {
            let file = format!("{wrap_mode:?}_{face}");
            let Some(quarters) = seen(&scene, Vec3::ONE + out * 4.0, yaw, pitch, &file) else {
                return;
            };
            assert_eq!(quarters, ['R', 'G', 'B', 'Y'], "{wrap_mode:?} {face}");
        }
    }
}

/// `Back` faces draw the far wall's inside: the boost's glow lands on the map it boosts.
#[test]
fn a_boost_seen_from_behind_lies_on_its_own_map() {
    let boost = Boost::bake("test_3076_boost");
    let mut plain = scene();
    plain.materials.get_mut("m").expect("material").render_face = RenderFace::Back;
    let mut boosted = scene();
    let material = boosted.materials.get_mut("m").expect("material");
    material.render_face = RenderFace::Back;
    material.shader = Some(boost.0.clone());
    for (face, out, _, yaw, pitch) in FACES {
        let eye = out * 4.0;
        let Some(want) = seen(&plain, eye, yaw, pitch, &format!("behind_{face}")) else {
            return;
        };
        assert!(!want.contains(&'?'), "{face}: {want:?}");
        let got = seen(&boosted, eye, yaw, pitch, &format!("boosted_{face}"));
        assert_eq!(got, Some(want), "{face}");
    }
}
