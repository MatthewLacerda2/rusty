//! A realtime cube follows its probe when the array is rebuilt.

use glam::Vec3;

use super::mode_tests::{draw, frame, realtime, shown, uncompressed};
use super::room_tests::RES;
use crate::ibl::fixture::cube_file;
use crate::Renderer;
use rusty_scene::{RefreshMode, Scene};

/// Baked probes to add, and their cubes' size: more slots, then a larger face.
const REBUILDS: [(usize, u32); 2] = [(6, RES), (1, RES * 2)];

fn add_baked(scene: &mut Scene, (count, size): (usize, u32)) {
    let set = &mut scene.reflection_probes;
    for n in 0..count {
        let i = set.add(Vec3::X * n as f32, Vec3::ONE);
        let name = format!("carry_{count}_{size}_{n}.ktx2");
        set.set_cubemap(i, cube_file(&name, size, 1));
    }
}

fn array(r: &Renderer) -> (u32, u32) {
    let probes = &r.reflection_probes;
    (probes.face(), probes.texture().depth_or_array_layers())
}

#[test]
fn gpu_a_rebuilt_array_keeps_the_realtime_cubes() {
    for added in REBUILDS {
        let Some(mut r) = uncompressed() else {
            return;
        };
        let mut scene = realtime(RefreshMode::OnAwake);
        frame(&mut r, &scene);
        let (before, was) = (shown(&r, 0).expect("rendered"), array(&r));
        r.quality.realtime_reflection_probes.active = false;
        add_baked(&mut scene, added);
        draw(&mut r, &scene);
        assert_ne!(array(&r), was, "the array was rebuilt");
        let after = shown(&r, 0).expect("still shown");
        assert!((after - before).abs() < 0.01, "{before} then {after}");
    }
}
