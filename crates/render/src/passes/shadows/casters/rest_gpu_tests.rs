//! Objects resting on a floor, held to each of their levels in turn: no light between one and its
//! shadow, and no shadow of its own on its lit side.

use glam::{Quat, Vec3};

use super::super::contact_tests::{brightness, looking, yard, RES};
use crate::lod::mesh_levels::fixture::{ball, sphere};
use crate::test_gpu::headless_or_skip;
use crate::Renderer;
use rusty_asset::{SubMesh, Vertex};
use rusty_components::ShadowCasting;
use rusty_scene::create::Primitive;
use rusty_scene::Scene;

/// Two metres across, each face cut 16 by 16.
fn cut_box() -> SubMesh {
    const N: u32 = 16;
    let (mut vertices, mut indices) = (Vec::<Vertex>::new(), Vec::new());
    let turns = [
        Quat::IDENTITY,
        Quat::from_rotation_x(std::f32::consts::PI),
        Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
    ];
    let like = sphere().vertices[0];
    for turn in turns {
        let first = vertices.len() as u32;
        for (x, y) in (0..=N).flat_map(|y| (0..=N).map(move |x| (x, y))) {
            let uv = [x, y].map(|at| at as f32 / N as f32);
            let at = Vec3::new(uv[0] * 2.0 - 1.0, uv[1] * 2.0 - 1.0, 1.0);
            vertices.push(Vertex {
                position: (turn * at).to_array(),
                normal: (turn * Vec3::Z).to_array(),
                ..like
            });
        }
        for (x, y) in (0..N).flat_map(|y| (0..N).map(move |x| (x, y))) {
            let [a, b] = [0, N + 1].map(|row| first + y * (N + 1) + x + row);
            indices.extend([a, a + 1, b + 1, a, b + 1, b]);
        }
    }
    let mut sub = sphere();
    (sub.vertices, sub.indices) = (vertices.into(), indices.into());
    rusty_asset::mesh_lods::apply(&mut sub, true);
    sub
}

struct Rest {
    scene: Scene,
    id: u32,
    levels: i32,
}

impl Rest {
    /// Under a sun at 45 degrees, which shades towards +X.
    fn of(sub: &SubMesh, fixed: bool) -> Self {
        let mut scene = yard(45.0, Primitive::Box, false);
        let id = ball(&mut scene, sub, Vec3::Y);
        scene.world.set_static(id, fixed);
        let levels = sub.lods.as_ref().map_or(0, |lods| lods.levels.len()) as i32;
        Self { scene, id, levels }
    }

    fn seen(&mut self, r: &mut Renderer, level: i32, from: Vec3, points: &[Vec3]) -> Vec<u32> {
        self.scene.world.mesh_mut(self.id).unwrap().force_mesh_lod = level;
        let cam = looking(from, points[0]);
        brightness(r, &self.scene, &cam, points)
    }
}

fn holds(r: &mut Renderer, rest: &mut Rest, shaded: &[Vec3], lit: &[Vec3]) {
    assert!(rest.levels > 1, "it has levels");
    for level in 0..=rest.levels {
        let mut points = shaded.to_vec();
        points.push(Vec3::new(0.8, 0.0, 2.6));
        let mut floor = rest.seen(r, level, Vec3::new(5.0, 1.6, 0.0), &points);
        let open = floor.pop().unwrap();
        assert!(open > 150, "control: the floor beside it is lit");
        let dark = floor.iter().all(|b| b * 5 < open);
        assert!(
            dark,
            "level {level}: light in its shadow: {floor:?} of {open}"
        );

        let from = Vec3::new(-4.0, 4.0, 0.5);
        let with = rest.seen(r, level, from, lit);
        let cast = |rest: &mut Rest, mode| {
            rest.scene.world.mesh_mut(rest.id).unwrap().cast_shadows = mode;
        };
        cast(rest, ShadowCasting::Off);
        let without = rest.seen(r, level, from, lit);
        cast(rest, ShadowCasting::On);
        let clean = with.iter().zip(&without).all(|(a, b)| a * 10 >= b * 9);
        assert!(
            clean,
            "level {level}: it shades itself: {with:?} of {without:?}"
        );
        assert!(without.iter().all(|&b| b > 150), "control: {without:?}");
    }
}

#[test]
fn gpu_a_resting_sphere_and_its_shadow_touch_at_every_level() {
    let Some(mut r) = headless_or_skip(RES, RES) else {
        return;
    };
    let shaded = [0.6, 0.8, 1.0, 1.5, 2.0].map(|x| Vec3::X * x);
    // Within 50 degrees of facing the sun.
    let lit: Vec<Vec3> = [-50.0f32, -25.0, 0.0, 25.0, 40.0]
        .map(|turn| Vec3::Y + Quat::from_rotation_z((45.0 + turn).to_radians()) * Vec3::Y)
        .to_vec();
    for fixed in [false, true] {
        holds(&mut r, &mut Rest::of(&sphere(), fixed), &shaded, &lit);
    }
}

#[test]
fn gpu_a_resting_box_and_its_shadow_touch_at_every_level() {
    let Some(mut r) = headless_or_skip(RES, RES) else {
        return;
    };
    let shaded = [0.02, 0.03, 0.05, 0.1, 0.5, 1.5].map(|d| Vec3::X * (1.0 + d));
    let lit = [
        Vec3::new(-0.9, 2.0, 0.0),
        Vec3::new(0.0, 2.0, 0.3),
        Vec3::new(0.9, 2.0, -0.4),
        Vec3::new(-1.0, 1.8, 0.2),
        Vec3::new(-1.0, 0.3, -0.3),
    ];
    for fixed in [false, true] {
        holds(&mut r, &mut Rest::of(&cut_box(), fixed), &shaded, &lit);
    }
}
