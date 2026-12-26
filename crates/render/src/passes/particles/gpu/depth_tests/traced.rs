//! The `Static` source: a particle traced against the ray tree, out of the camera's view, on
//! the walked tree and with hardware rays; what the tree leaves out; and the fallback.

use glam::{Quat, Vec3};

use super::{falling, rig, Rig};
use crate::rays::{limit_for_tests, Path};
use rusty_components::particle::{CollisionSource, ParticleEmitterComponent, SimulationSpace};
use rusty_components::CollisionResponse::{Bounce, None as Free};
use rusty_components::{MaterialAsset, MaterialComponent, PostProcessingComponent, RenderFace};
use rusty_scene::create::create_entity;
use rusty_scene::Camera;

const FROM: Vec3 = Vec3::new(0.0, 2.0, 0.0);

fn traced(bounciness: f32) -> ParticleEmitterComponent {
    ParticleEmitterComponent {
        collision_source: CollisionSource::Static,
        ..falling(Bounce, bounciness)
    }
}

fn floor(r: &Rig) -> u32 {
    r.scene.world.ids_with_mesh()[0]
}

/// The floor `Static`, the camera looking away from everything.
fn unseen(mut r: Rig) -> Rig {
    let id = floor(&r);
    r.scene.world.set_static(id, true);
    r.camera = Camera::new(Vec3::new(0.0, 4.0, 8.0), 90.0, 0.0);
    r
}

fn still(e: ParticleEmitterComponent, at: Vec3) -> Option<Rig> {
    Some(unseen(rig(e, at, Quat::IDENTITY)?))
}

#[test]
fn gpu_a_static_emitter_lands_out_of_view_on_both_paths() {
    let Some(mut r) = still(traced(0.3), FROM) else {
        return;
    };
    for path in [Path::Shader, Path::Hardware] {
        if !r.r.trace_through(path) {
            continue;
        }
        let (low, up) = r.run(120);
        let y = r.particle().1.y;
        assert!(low > -0.02 && y < 0.05, "{path:?}: low {low}, ends {y}");
        assert!(up > 0.5, "{path:?}: it bounced, {up}");
        assert!(
            r.view.particle_depth.is_none(),
            "{path:?}: no depth is kept"
        );
        assert!(r.r.ray_tree_bytes() > 0);
        r = unseen(r.again(traced(0.3), FROM));
    }
}

#[test]
fn gpu_a_static_particle_at_rest_for_ten_seconds_neither_sinks_nor_creeps() {
    let Some(mut r) = still(traced(0.0), FROM) else {
        return;
    };
    r.run(90);
    let settled = r.particle().1;
    let (low, _) = r.run(600);
    let at = r.particle().1;
    assert!(low > -0.001 && at.y < 0.01, "sinks: low {low}, at {at}");
    assert!((at - settled).length() < 1e-3, "creeps: {settled} to {at}");
}

#[test]
fn gpu_an_origin_shift_moves_the_tree_with_the_particle() {
    let Some(mut r) = still(traced(0.8), FROM) else {
        return;
    };
    r.run(5);
    let by = r.scene.shift_origin(glam::IVec3::new(1, 0, 0));
    assert!(by.x.abs() > 100.0, "the World moved: {by}");
    let (low, up) = r.run(60);
    assert!(low > -0.02 && up > 2.0, "low {low}, up {up}");
}

#[test]
fn gpu_a_turned_local_static_emitter_bounces_on_the_floor() {
    let mut e = traced(0.8);
    e.simulation_space = SimulationSpace::Local;
    let turned = Quat::from_rotation_z(0.6);
    let Some(mut r) = rig(e, FROM, turned).map(unseen) else {
        return;
    };
    r.run(1);
    let (low, up) = r.run(70);
    assert!(low > -0.02 && low < 0.3 && up > 2.0, "low {low}, up {up}");
}

#[test]
fn gpu_a_particle_leaving_a_two_sided_floor_is_not_sent_back() {
    let mut e = traced(0.8);
    (e.direction, e.gravity) = (Vec3::Y, Vec3::ZERO);
    let Some(mut r) = still(e, Vec3::new(0.0, 0.01, 0.0)) else {
        return;
    };
    let both = MaterialAsset {
        render_face: RenderFace::Both,
        ..Default::default()
    };
    r.scene.materials.insert("both".into(), both);
    let id = floor(&r);
    let worn = MaterialComponent::new("both".to_string());
    r.scene.world.set_material(id, Some(worn));
    r.run(30);
    let at = r.particle().1.y;
    assert!(at > 1.0, "it rises: {at}");
}

#[test]
fn gpu_a_mover_is_passed_through_even_when_the_frame_traces_movers() {
    let Some(mut r) = rig(traced(0.8), FROM, Quat::IDENTITY) else {
        return;
    };
    assert!(r.run(60).0 < -1.0, "a floor not Static is not in the tree");
    let mut r = r.again(traced(0.8), FROM);
    let camera = create_entity(&mut r.scene, "Camera", None);
    r.scene.world.set_camera(camera, Some(Default::default()));
    let mut volume = PostProcessingComponent::default();
    volume.surface_cache.active = true;
    r.scene.world.set_post_processing(camera, Some(volume));
    let low = r.run(60).0;
    assert!(r.r.holds_ray_shade(), "the surface cache shades rays");
    assert!(
        r.r.ray_tree_bytes() > 0 && low < -1.0,
        "through the mover: {low}"
    );
}

#[test]
fn gpu_no_live_static_emitter_builds_no_tree() {
    let Some(mut r) = rig(falling(Bounce, 0.8), FROM, Quat::IDENTITY) else {
        return;
    };
    let id = floor(&r);
    r.scene.world.set_static(id, true);
    r.run(2);
    assert_eq!(r.r.ray_tree_bytes(), 0, "a Depth emitter");
    let mut quiet = traced(0.8);
    quiet.collision = Free;
    let mut r = r.again(quiet, FROM);
    r.scene.world.set_static(floor(&r), true);
    r.run(2);
    assert_eq!(r.r.ray_tree_bytes(), 0, "Static with no response");
}

#[test]
fn gpu_a_refused_tree_falls_back_to_depth_with_one_warning() {
    rusty_test_support::logs::init();
    let Some(mut r) = rig(traced(0.8), FROM, Quat::IDENTITY) else {
        return;
    };
    let id = floor(&r);
    r.scene.world.set_static(id, true);
    limit_for_tests(Some(64));
    rusty_test_support::logs::take();
    let (low, up) = r.run(60);
    limit_for_tests(None);
    assert!(
        low > -0.02 && up > 3.0,
        "the seen floor: low {low}, up {up}"
    );
    assert!(r.view.particle_depth.is_some());
    let said = rusty_test_support::logs::take();
    let warned = said
        .iter()
        .filter(|l| format!("{l:?}").contains("falls back to Depth"));
    assert_eq!(warned.count(), 1, "{said:?}");
}
