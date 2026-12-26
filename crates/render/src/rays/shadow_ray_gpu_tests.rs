//! A shadow ray passes what casts none, which a ray that looks for a surface still meets; a shadow
//! stand-in is the other way round.

use glam::{Mat4, Vec3};

use super::build::Leaf;
use super::fixtures::{rays, Fixture};
use super::probe::{trace, trace_tops};
use super::top::TOP_LEAF;
use super::trace_gpu_tests::level_with;
use super::{walk, Path};
use rusty_components::ShadowCasting;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

/// Every other mesh cast as `mode`.
fn agrees(path: Path, moving: bool, mode: ShadowCasting) {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    if !r.trace_through(path) {
        return;
    }
    let mut eyes = Fixture::one(0, Mat4::IDENTITY);
    eyes.eyes = (Vec3::new(-4.0, 0.2, -1.0), Vec3::new(5.0, 3.0, 4.0));
    let rays = rays(&eyes, 2000);
    let mut scene = level_with(moving);
    r.extract_scene(&scene);
    let all = trace_tops(&mut r, &scene, &rays, moving);
    let odd: Vec<u32> = scene.world.ids_with_mesh().into_iter().step_by(2).collect();
    for &id in &odd {
        scene.world.mesh_mut(id).unwrap().cast_shadows = mode;
    }
    r.extract_scene(&scene);
    let some = trace_tops(&mut r, &scene, &rays, moving);
    let packed = r.ray_tree(&scene).expect("extracted").packed();
    for id in odd {
        scene.world.set_mesh(id, None);
    }
    r.extract_scene(&scene);
    let without = trace_tops(&mut r, &scene, &rays, moving);
    let (looks, shadows) = match mode {
        ShadowCasting::ShadowsOnly => (&without, &all),
        _ => (&all, &without),
    };
    let mut passed = 0;
    for (i, &(o, d, reach)) in rays.iter().enumerate() {
        let what = format!("{path:?}, {mode:?}: ray {i}");
        let met = some[i].0.map(|h| h.t);
        assert_eq!(met, looks[i].0.map(|h| h.t), "{what}");
        assert_eq!(some[i].1, shadows[i].1, "{what}'s shadow");
        let walked = walk::trace_closest(&packed, o, d, reach);
        assert_eq!(walked.is_some(), met.is_some(), "{what}, walked");
        let walked = walk::trace_any(&packed, o, d, reach);
        assert_eq!(walked, some[i].1, "{what}'s shadow, walked");
        passed += u32::from(some[i].1 != met.is_some());
    }
    assert!(passed > 100, "{passed} pass one");
}

#[test]
fn gpu_a_shadow_ray_passes_what_casts_none_and_alone_stops_at_a_stand_in() {
    for path in [Path::Shader, Path::Hardware] {
        for (leaf, moving) in [(None, false), (Some(Leaf { max: 8, cost: 1.0 }), true)] {
            TOP_LEAF.set(leaf);
            agrees(path, moving, ShadowCasting::Off);
            agrees(path, moving, ShadowCasting::ShadowsOnly);
            TOP_LEAF.set(None);
        }
    }
}

/// As in the shadow maps, which read no camera's mask.
#[test]
fn gpu_a_stand_in_shadows_from_a_layer_no_camera_draws_while_it_is_active() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let id = create_entity(&mut scene, "Hull", Some(Primitive::Box));
    scene.world.set_static(id, true);
    scene.world.set_layer(id, 5);
    let eye = create_entity(&mut scene, "Eye", None);
    let camera = rusty_components::CameraComponent {
        active: true,
        culling_mask: !(1 << 5),
        ..Default::default()
    };
    scene.world.set_camera(eye, Some(camera));
    let ray = [(Vec3::Y * 5.0, Vec3::NEG_Y, 50.0)];
    let mut down = |scene: &Scene| {
        r.extract_scene(scene);
        let (met, shadowed) = trace(&mut r, scene, &ray)[0];
        (met.is_some(), shadowed)
    };
    assert_eq!(down(&scene), (false, false), "a mesh no camera draws");
    scene.world.mesh_mut(id).unwrap().cast_shadows = ShadowCasting::ShadowsOnly;
    assert_eq!(down(&scene), (false, true), "a stand-in");
    scene.world.set_active(id, false);
    assert_eq!(down(&scene), (false, false), "a hidden one");
}
