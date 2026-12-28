use glam::Vec3;
use rusty::app::GameWorld;
use rusty::scene::Scene;

use super::{eval, loose, vase};
use crate::damage::{play, static_box};
use crate::play::run;

fn ground(scene: &mut Scene) {
    static_box(scene, Vec3::Y * -0.5, Vec3::new(40.0, 1.0, 40.0), None);
}

const BLAST: &str = "local hit = Damage.ApplyRadial(0, 0.2, 0, 50, { outer = 3, impulse = 0.5 }) \
    return #hit";

#[test]
fn a_blast_breaks_what_it_reaches_and_throws_the_pieces_outward() {
    let mut scene = Scene::new();
    ground(&mut scene);
    let near = vase(&mut scene, Vec3::new(1.5, 0.3, 0.0));
    let hidden = vase(&mut scene, Vec3::new(-1.5, 0.3, 0.0));
    static_box(
        &mut scene,
        Vec3::new(-0.8, 1.0, 0.0),
        Vec3::new(0.1, 3.0, 4.0),
        None,
    );
    let far = vase(&mut scene, Vec3::new(5.0, 0.3, 0.0));
    for id in [near, hidden, far] {
        scene.world.breakable_mut(id).unwrap().impulse = 0.0;
    }
    let game = play(scene);
    assert_eq!(eval(&game, BLAST), "0", "no script receives it");
    let scene = game.world.scene.borrow();
    let broken = |id: u32| scene.world.breakable(id).unwrap().broken;
    assert_eq!([near, hidden, far].map(broken), [true, false, false]);
    for id in loose(&scene) {
        let rb = scene.world.rigidbody(id).unwrap();
        // 0.5 N·s on each, halved or so by the distance.
        let push = rb.velocity.x * rb.mass;
        assert!((0.1..0.5).contains(&push), "{push}");
    }
}

/// Every loose piece's pose, to the bit.
fn poses(game: &GameWorld) -> Vec<[u32; 16]> {
    let scene = game.world.scene.borrow();
    let pose = |id: u32| scene.world.local_to_world(id).to_cols_array();
    let ids = loose(&scene).into_iter();
    ids.map(|id| pose(id).map(f32::to_bits)).collect()
}

#[test]
fn the_pieces_land_settle_and_go_the_same_way_twice() {
    let runs = [0, 1].map(|_| {
        let mut scene = Scene::new();
        ground(&mut scene);
        let id = vase(&mut scene, Vec3::new(0.5, 1.0, 0.0));
        scene.world.breakable_mut(id).unwrap().lifetime = 6.0;
        let mut game = play(scene);
        eval(&game, BLAST);
        run(&mut game, 340);
        {
            let scene = game.world.scene.borrow();
            for id in loose(&scene) {
                let y = scene.world.world_position(id).y;
                assert!((0.0..0.4).contains(&y), "on the ground: {y}");
                let rb = scene.world.rigidbody(id).unwrap();
                assert_eq!(rb.velocity, Vec3::ZERO, "asleep");
            }
        }
        let seen = poses(&game);
        assert_eq!(seen.len(), 10);
        run(&mut game, 21);
        assert!(poses(&game).is_empty(), "gone after 6 s");
        assert!(game.world.scene.borrow().world.contains(id));
        seen
    });
    assert_eq!(runs[0], runs[1]);
}
