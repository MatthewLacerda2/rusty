use std::sync::Arc;

use glam::{Mat4, Vec3};

use super::{Poses, Seen};
use crate::motion::gpu_fixture::{cube, eye, project, render, renderer, scene, view};
use crate::motion::{HistoryKey, MotionHistory};
use rusty_scene::Scene;

#[test]
fn seen_rows_come_back_ascending() {
    let mut seen = Seen::none(200);
    let rows = [0, 63, 64, 130, 199];
    rows.iter().rev().for_each(|&row| seen.insert(row));
    assert_eq!(seen.rows().collect::<Vec<_>>(), rows);
    seen.remove(64);
    assert!(!seen.contains(64) && seen.contains(63) && !seen.contains(4000));
    assert_eq!(Seen::none(0).rows().count(), 0);
}

#[test]
fn a_history_gives_back_the_rows_it_drew_moved_with_the_origin() {
    let at = |x: f32| Mat4::from_translation(Vec3::X * x);
    let poses = Arc::new(Poses::of(&[(3, at(1.0)), (8, at(2.0))]));
    let mut key = HistoryKey::new(&Scene::new(), None);
    let mut history = MotionHistory::default();
    history.begin(key, &[]);
    let mut seen = Seen::none(2);
    seen.insert(1);
    history.record_statics(Arc::clone(&poses), seen);
    assert!(
        history.pose(8).is_none() && !history.drew(&poses),
        "last frame's"
    );
    history.end();
    history.begin(key, &[]);
    assert_eq!(history.pose(8).map(|p| p.model), Some(at(2.0)));
    assert!(history.pose(3).is_none(), "kept, and not drawn");
    assert!(history.drew(&poses) && !history.drew(&Arc::default()));
    key.origin = Vec3::X * 5.0;
    history.begin(key, &[]);
    assert_eq!(history.pose(8).map(|p| p.model), Some(at(-3.0)), "shifted");
    assert!(!history.drew(&poses));
}

/// Alone, its move rebuilds the rows; beside many, it leaves them.
#[test]
fn gpu_a_static_object_that_moves_writes_the_velocity_of_its_move() {
    let Some(mut r) = renderer() else { return };
    for others in [0, 20] {
        let mut view = view(&r);
        let (mut scene, _) = scene(true);
        let id = cube(&mut scene, Vec3::new(-0.5, 0.0, -5.0));
        scene.world.set_static(id, true);
        for n in 0..others {
            let behind = cube(&mut scene, Vec3::new(n as f32, 0.0, 50.0));
            scene.world.set_static(behind, true);
        }
        let cam = eye(0.0);
        for _ in 0..2 {
            let still = render(&mut r, &mut view, &scene, &cam).expect("motion blur on");
            assert!(still.centre().length() < 1e-4, "{others}: it stands still");
        }
        let to = Vec3::new(0.5, 0.0, -5.0);
        scene.world.transform_mut(id).unwrap().position = to;
        let moved = render(&mut r, &mut view, &scene, &cam).unwrap();
        let face = to + Vec3::Z * 0.5;
        let expected = project(&cam, face) - project(&cam, face - Vec3::X);
        let got = moved.at_ndc(project(&cam, face));
        assert!(
            (got - expected).length() < 0.01,
            "{others}: {got}, not {expected}"
        );
        let after = render(&mut r, &mut view, &scene, &cam).unwrap();
        assert!(after.centre().length() < 1e-4, "{others}: it stands again");
    }
}
