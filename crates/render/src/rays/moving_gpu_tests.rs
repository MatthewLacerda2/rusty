use glam::Vec3;

use super::grow_gpu_tests::step;
use super::probe::{trace, trace_tops};
use super::trace_gpu_tests::level_with;
use crate::Renderer;
use rusty_scene::create::{create_entity, Primitive};

#[test]
fn gpu_the_moving_top_follows_each_edit_and_never_rebuilds_the_static_one() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let mut scene = level_with(true);
    let ids = scene.world.ids_with_mesh();
    let cubes = &ids[7..];
    assert_eq!(step(&mut r, &scene), (1, 1, 9), "a first build");
    assert_eq!(step(&mut r, &scene), (0, 0, 9), "nothing moved");
    for _ in 0..3 {
        scene.world.transform_mut(cubes[0]).unwrap().position += Vec3::Y;
        assert_eq!(
            step(&mut r, &scene),
            (0, 1, 9),
            "a move: the moving top only"
        );
    }
    scene.world.set_active(cubes[1], false);
    assert_eq!(step(&mut r, &scene), (0, 1, 8), "hidden");
    scene.world.despawn(cubes[2]);
    assert_eq!(step(&mut r, &scene), (0, 1, 7), "destroyed");
    let spawned = create_entity(&mut scene, "Spawned", Some(Primitive::Sphere));
    assert_eq!(step(&mut r, &scene), (0, 1, 8), "spawned, its mesh joining");
    scene.world.set_static(spawned, true);
    assert_eq!(step(&mut r, &scene), (1, 1, 7), "made static");
    let many: Vec<u32> = (0..40)
        .map(|_| create_entity(&mut scene, "Crate", Some(Primitive::Box)))
        .collect();
    assert_eq!(
        step(&mut r, &scene),
        (0, 1, 47),
        "past the room the buffers had"
    );
    assert_eq!(r.frame_counters.ray_tree_growths, 1, "which grew once");
    scene.world.despawn_all(&many.into_iter().collect());
    assert_eq!(step(&mut r, &scene), (0, 1, 7));
    r.take_rays(&scene, None).expect("fits");
    r.release_rays();
    let tree = r.ray_tree(&scene).expect("extracted");
    assert_eq!(tree.moving_count(), 0, "off empties the moving top");
}

#[test]
fn gpu_only_the_moving_group_hits_a_moving_object_and_never_one_gone() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let mut scene = level_with(true);
    let cube = scene.world.ids_with_mesh()[7];
    let at = scene.world.transform(cube).unwrap().position;
    let ray = [(at + Vec3::new(0.0, 5.0, 0.0), Vec3::NEG_Y, 4.9)];
    r.extract_scene(&scene);
    let slot = |r: &Renderer| {
        let rs = r.retained.scene(scene.id()).unwrap();
        rs.objects()
            .find(|&(id, _)| id == cube)
            .map(|(_, o)| o.slot)
    };
    let hit = trace_tops(&mut r, &scene, &ray, true)[0].0;
    assert_eq!(hit.map(|h| h.slot), slot(&r), "both tops hit the cube");
    assert_eq!(
        trace(&mut r, &scene, &ray)[0],
        (None, false),
        "the statics' miss it"
    );
    scene.world.set_active(cube, false);
    r.extract_scene(&scene);
    assert_eq!(
        trace_tops(&mut r, &scene, &ray, true)[0],
        (None, false),
        "hidden"
    );
    scene.world.set_active(cube, true);
    r.extract_scene(&scene);
    assert!(trace_tops(&mut r, &scene, &ray, true)[0].1, "shown again");
    scene.world.despawn(cube);
    r.extract_scene(&scene);
    assert_eq!(
        trace_tops(&mut r, &scene, &ray, true)[0],
        (None, false),
        "destroyed"
    );
}

#[test]
fn gpu_a_skinned_a_vertex_moving_or_a_static_object_is_no_moving_candidate() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let scene = level_with(true);
    r.extract_scene(&scene);
    let rs = r.retained.scene(scene.id()).unwrap();
    let (_, cube) = rs.dynamic_objects().next().expect("a moving cube");
    let traced = |o: &_, layers| super::moving::moving_traced(o, layers, &rs.ray_meshes);
    assert!(traced(cube, u32::MAX));
    let flips: [fn(&mut crate::scene::RenderObject); 5] = [
        |o| o.palette = true,
        |o| o.moving = true,
        |o| o.is_static = true,
        |o| o.shown = false,
        |o| o.resident = false,
    ];
    for flip in flips {
        let mut o = cube.clone();
        flip(&mut o);
        assert!(!traced(&o, u32::MAX));
    }
    assert!(!traced(cube, 0), "on no drawn layer");
    let mut glass = level_with(true);
    let both = glass.materials.get_mut("both").unwrap();
    both.render_mode = rusty_components::RenderMode::Transparent;
    assert_eq!(
        step(&mut r, &glass).2,
        0,
        "a transparent mover is not traced"
    );
}
