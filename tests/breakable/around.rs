use glam::Vec3;
use rusty::scene::Scene;

use super::{eval, loose, vase};
use crate::damage::{play, static_box};
use crate::play::run;

fn ages(scene: &Scene) -> Vec<Option<u32>> {
    let ids = loose(scene).into_iter();
    ids.map(|id| scene.world.breakable(id).unwrap().loose)
        .collect()
}

#[test]
fn age_counts_ticks_whatever_the_time_scale_and_stops_at_zero() {
    let mut scene = Scene::new();
    let id = vase(&mut scene, Vec3::Y * 9.0);
    let mut game = play(scene);
    eval(&game, &format!("return Breakable.Break({id})"));
    for (scale, age) in [(0.25, 3), (0.0, 3), (1.0, 6)] {
        eval(&game, &format!("Time.SetTimeScale({scale})"));
        run(&mut game, 3);
        let ages = ages(&game.world.scene.borrow());
        assert_eq!(ages, [Some(age); 10], "after a scale of {scale}");
    }
}

#[test]
fn an_additive_scenes_pieces_leave_with_it() {
    let mut other = Scene::new();
    vase(&mut other, Vec3::Y * 2.0);
    let path = crate::temp::dir().join("breakable_additive.scene");
    let path = path.to_string_lossy().into_owned();
    rusty::edit::save_to_file(&other, &path).unwrap();
    let mut scene = Scene::new();
    let own = vase(&mut scene, Vec3::new(4.0, 2.0, 0.0));
    scene.world.set_name(own, "Own".into());
    let mut game = play(scene);
    eval(&game, &format!("Scene.Load({path:?}, 'Additive')"));
    run(&mut game, 2);
    let line =
        format!("return Breakable.Break({own}), Breakable.Break(Scene.FindEntityByName('Vase'))");
    assert_eq!(eval(&game, &line), "true, true");
    let count = |game: &rusty::app::GameWorld| loose(&game.world.scene.borrow()).len();
    assert_eq!(count(&game), 20);
    eval(&game, &format!("Scene.Unload({path:?})"));
    run(&mut game, 2);
    assert_eq!(count(&game), 10, "the active scene's stay");
}

#[test]
fn a_static_whole_leaves_the_navmesh_as_any_static_collider_does() {
    let mut scene = Scene::new();
    static_box(&mut scene, Vec3::Y * -0.5, Vec3::new(16.0, 1.0, 16.0), None);
    let id = vase(&mut scene, Vec3::Y * 1.0);
    scene.world.transform_mut(id).unwrap().scale = Vec3::new(12.0, 5.0, 12.0);
    scene.world.set_static(id, true);
    scene.update_all_colliders();
    let mut game = play(scene);
    let free = "local ok = Navigation.SamplePosition(0, 0, 0, 0.3) return ok";
    assert_eq!(eval(&game, free), "false", "the vase stands there");
    eval(&game, &format!("return Breakable.Break({id})"));
    run(&mut game, 2);
    assert_eq!(eval(&game, free), "true");
}
