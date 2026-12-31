//! A window's fade: the old sky while the new one is read, then no load in its first frame.

use std::cell::RefCell;
use std::rc::Rc;

use super::sky::load_sky;
use rusty_app::GameWorld;
use rusty_core::input::InputState;
use rusty_navigation::NavigationGraph;
use rusty_render::Renderer;
use rusty_scene::Scene;
use rusty_script::scripting::ConsoleLogs;
use rusty_test_support::panorama::fixture;

const DT: f32 = 0.25;

fn playing(sky: &str) -> GameWorld {
    let mut scene = Scene::new();
    scene.skybox_path = sky.to_string();
    let nav = NavigationGraph::from_scene(&scene);
    let mut game = GameWorld::new(
        Rc::new(RefCell::new(scene)),
        Rc::new(RefCell::new(InputState::new())),
        Rc::new(RefCell::new(nav)),
        Rc::new(RefCell::new(ConsoleLogs::new())),
    );
    game.read_skies_ahead();
    game.set_playing(true);
    game.tick(DT);
    game
}

fn weights(game: &GameWorld) -> Vec<f32> {
    let skies = game.scene().borrow().drawn_skies();
    skies.into_iter().map(|(_, w)| w).collect()
}

/// Frames until the read is answered.
fn read(r: &mut Renderer, game: &mut GameWorld) {
    for _ in 0..2000 {
        load_sky(r, game);
        if game.scene().borrow().coming_sky().is_none() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("the sky was never read");
}

#[test]
fn gpu_the_fade_waits_for_the_read_and_a_broken_file_keeps_the_old_sky() {
    let Some(mut r) = rusty_render::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let old = fixture("window_old.png", [200, 40, 40], [90, 20, 20], 0);
    let new = fixture("window_new.png", [40, 40, 200], [20, 20, 90], 0);
    let mut game = playing(&old);
    game.scene().borrow_mut().begin_sky_fade(&new, 1.0);
    for _ in 0..8 {
        game.tick(DT);
    }
    assert_eq!(weights(&game), [1.0], "not read: the old sky, whole");
    read(&mut r, &mut game);
    assert!(r.gpu_textures.contains_key(new.as_str()), "resident ahead");
    assert_eq!(weights(&game), [1.0, 0.0]);
    game.tick(DT);
    assert_eq!(weights(&game), [0.75, 0.25]);

    let broken = rusty_test_support::temp::dir().join("window_broken.png");
    std::fs::write(&broken, b"\x89PNG\r\n\x1a\ncut").unwrap();
    let broken = broken.to_string_lossy().into_owned();
    game.scene().borrow_mut().begin_sky_fade(&broken, 1.0);
    read(&mut r, &mut game);
    for _ in 0..4 {
        game.tick(DT);
    }
    let skies = game.scene().borrow().drawn_skies();
    assert_eq!((skies.len(), skies[0].0.path.as_str()), (1, new.as_str()));
}
