//! A still scene stepped: a paused animator on a skinned mesh and a canvas, nothing moving,
//! held on what each tick makes, as `Debug.Stats` reports it. No GPU is needed.

use std::cell::RefCell;
use std::rc::Rc;

use rusty::app::GameWorld;
use rusty::core::frame_stats::FrameStats;
use rusty::core::input::InputState;
use rusty::navigation::NavigationGraph;
use rusty::scene::{Scene, ScriptComponent};
use rusty::script::scripting::ConsoleLogs;
use rusty::ui::{UiLayout, UiView};

use super::tick_scene::{paused_character, still_scene};

/// What a tick of the scene makes today, held both ways. **These only fall.**
const BUDGET: [(&str, f64); 3] = [
    ("poses_sampled", 1.0),
    ("skin_palettes_built", 1.0),
    ("ui_layouts_computed", 1.0),
];

/// `scene` playing and past its first ticks, with its stats.
fn settled(scene: Scene) -> (GameWorld, Rc<RefCell<FrameStats>>) {
    let nav = NavigationGraph::new(-1.0, 1.0, -1.0, 1.0, 1.0);
    let mut game = GameWorld::new(
        Rc::new(RefCell::new(scene)),
        Rc::new(RefCell::new(InputState::new())),
        Rc::new(RefCell::new(nav)),
        Rc::new(RefCell::new(ConsoleLogs::new())),
    );
    let stats = rusty::dev::stats::install(&mut game);
    game.set_playing(true);
    for _ in 0..3 {
        game.tick(1.0 / 60.0);
    }
    (game, stats)
}

/// `Err`: every count of the next ticks that is over or under its budget.
fn hold(game: &mut GameWorld, stats: &RefCell<FrameStats>) -> Result<(), String> {
    for _ in 0..6 {
        game.tick(1.0 / 60.0);
        let mut wrong = String::new();
        for (count, budget) in BUDGET {
            let got = stats.borrow().get(count).map_or(0.0, |s| s.last);
            if got != budget {
                let side = if got > budget { "over" } else { "under" };
                wrong += &format!(
                    "still scene `tick`: {count} is {got} a tick, {side} its budget of \
                     {budget}. Do the work only when what it reads changes; a budget a change \
                     lowers is lowered in tests/gpu/stills/tick.rs.\n"
                );
            }
        }
        if !wrong.is_empty() {
            return Err(wrong);
        }
    }
    Ok(())
}

#[test]
fn a_still_scene_stepped_keeps_to_its_budget() {
    let (mut game, stats) = settled(still_scene());
    hold(&mut game, &stats).unwrap_or_else(|wrong| panic!("{wrong}"));
}

#[test]
fn a_pose_sampled_or_a_layout_computed_each_tick_fails_the_budget() {
    let mut scene = still_scene();
    paused_character(&mut scene, "Planted");
    let (mut game, stats) = settled(scene);
    let said = hold(&mut game, &stats).expect_err("a second animator passes the budget");
    for count in ["poses_sampled", "skin_palettes_built"] {
        let over = format!("still scene `tick`: {count} is 2 a tick, over");
        assert!(said.contains(&over), "{said}");
    }

    // A layout a script asks for is work of the tick too.
    let script = crate::temp::dir().join("rusty_3363_list.lua");
    std::fs::write(&script, "return { Update = function() UI.List() end }").expect("write");
    let mut scene = still_scene();
    let asker = scene.add_entity("Asker".to_string());
    *scene.world.scripts_mut(asker).expect("scripts") = vec![ScriptComponent {
        path: rusty::core::paths::to_slash(&script),
        ..Default::default()
    }];
    let (mut game, stats) = settled(scene);
    let said = hold(&mut game, &stats).expect_err("a script's layout passes the budget");
    let over = "still scene `tick`: ui_layouts_computed is 2 a tick, over";
    assert!(said.contains(over), "{said}");
}

#[test]
fn what_is_built_between_two_ticks_is_on_neither() {
    let (mut game, stats) = settled(still_scene());
    {
        let mut scene = game.scene().borrow_mut();
        scene.build_skin_palettes();
        let view = UiView::screen(glam::Vec2::new(320.0, 180.0), Default::default());
        UiLayout::compute_in(&scene.world, &view);
    }
    hold(&mut game, &stats).unwrap_or_else(|wrong| panic!("{wrong}"));
}
