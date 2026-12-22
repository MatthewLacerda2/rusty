//! A scene loaded in Play is never handed to a frame as it was authored: its scripts' first
//! tick runs in the frame that loads it, and the sim's ticks stay the ones a headless run takes.

use super::frame_tests::playing_world;
use super::*;
use rusty_core::paths;
use rusty_edit::authoring::{create_entity, Primitive};
use rusty_scene::{Scene, ScriptComponent};

/// `<tag>/<name>.scene`: one entity, `name`, whose `Start` lifts it 1 m, then runs `also`, and
/// whose `Update` lifts it 1 cm a tick.
pub(super) fn write_scene(tag: &str, name: &str, also: &str) -> String {
    let dir = rusty_test_support::temp::dir().join(format!("rusty_2968_{tag}"));
    std::fs::create_dir_all(&dir).unwrap();
    let lua = paths::to_slash(&dir.join(format!("{name}.lua")));
    let code = format!(
        "local function lift(id, by) local x, y, z = Transform.GetPosition(id)\n\
         Transform.SetPosition(id, x, y + by, z) end\n\
         return {{ Start = function(id) lift(id, 1) {also} end,\n\
         Update = function(id) lift(id, 0.01) end }}"
    );
    std::fs::write(&lua, code).unwrap();
    let mut scene = Scene::new();
    let id = create_entity(&mut scene, name, Some(Primitive::Box));
    scene.world.transform_mut(id).unwrap().position = glam::Vec3::ZERO;
    *scene.world.scripts_mut(id).unwrap() = vec![ScriptComponent {
        path: lua,
        ..Default::default()
    }];
    let path = paths::to_slash(&dir.join(format!("{name}.scene")));
    rusty_edit::save_to_file(&scene, &path).unwrap();
    path
}

/// The windowed loop, `raw` seconds a frame.
pub(super) struct Window {
    pub(super) game: GameWorld,
    ticks: FixedTicks,
    poses: DrawPoses,
}

impl Window {
    fn over(game: GameWorld) -> Self {
        let (ticks, poses) = Default::default();
        Self { game, ticks, poses }
    }

    /// In Play, past the entry frame, with `code` run.
    pub(super) fn running(code: &str) -> Self {
        let mut window = Self::over(playing_world());
        window.frame(FIXED_DELTA_TIME);
        window.frame(FIXED_DELTA_TIME); // the entry's cost is not owed
        window.game.script_manager().eval(code).unwrap();
        window
    }

    pub(super) fn frame(&mut self, raw: f32) -> PlayTransition {
        let step = Step::of(&mut self.ticks, &mut self.poses);
        advance_sim(&mut self.game, step, raw)
    }

    /// Where the frame draws entity `name`, if it is loaded.
    pub(super) fn drawn(&self, name: &str) -> Option<f32> {
        let scene = self.game.scene().borrow();
        let id = scene.world.find_by_name(name)?;
        Some(self.poses.world(&scene, id).w_axis.y)
    }
}

fn live(game: &GameWorld, name: &str) -> Option<f32> {
    let world = &game.scene().borrow().world;
    Some(world.world_position(world.find_by_name(name)?).y)
}

#[test]
fn no_frame_draws_a_loaded_scene_before_its_start_and_the_ticks_match_a_headless_run() {
    let level = write_scene("calls", "Level", "");
    for call in ["Load", "LoadAsync"] {
        for mode in ["Single", "Additive"] {
            for raw in [0.007, FIXED_DELTA_TIME, 0.029, 0.05] {
                let case = format!("{call} {mode} at {raw} s a frame");
                let load = format!("Scene.{call}('{level}', '{mode}')");
                let mut window = Window::running(&load);
                let mut seen = 0;
                for _ in 0..24 {
                    window.frame(raw);
                    if let Some(y) = window.drawn("Level") {
                        assert!(y >= 1.0, "{case}: drawn at {y}, as authored");
                        seen += 1;
                    }
                }
                assert!(seen > 10, "{case}: loaded and drawn {seen} times");
                let mut headless = playing_world();
                headless.tick(FIXED_DELTA_TIME);
                headless.script_manager().eval(&load).unwrap();
                while headless.play_frame() < window.game.play_frame() {
                    headless.tick(FIXED_DELTA_TIME);
                }
                let heights = [&window.game, &headless].map(|game| live(game, "Level"));
                assert_eq!(heights[0], heights[1], "{case}");
            }
        }
    }
}

#[test]
fn a_scene_loaded_as_play_begins_is_first_drawn_started() {
    let level = write_scene("entry", "Level", "");
    let boot = write_scene("entry", "Boot", &format!("Scene.Load('{level}')"));
    let game = playing_world();
    rusty_edit::load_from_file(&mut game.scene().borrow_mut(), &boot).unwrap();
    let mut window = Window::over(game);
    assert!(window.frame(0.016) == PlayTransition::Entered);
    assert!(window.drawn("Level").unwrap() >= 1.0);
    assert_eq!(window.drawn("Boot"), None);
}

#[test]
fn a_start_that_loads_another_scene_draws_only_the_last() {
    let last = write_scene("chain", "Last", "");
    let first = write_scene("chain", "First", &format!("Scene.Load('{last}')"));
    let mut window = Window::running(&format!("Scene.Load('{first}')"));
    window.frame(FIXED_DELTA_TIME);
    assert_eq!(window.drawn("First"), None);
    assert!(window.drawn("Last").unwrap() >= 1.0);
}

#[test]
fn a_scene_that_reloads_itself_on_start_still_lets_the_frame_end() {
    let level = write_scene("loop", "Level", "Scene.Load(Scene.GetActivePath())");
    let mut window = Window::running(&format!("Scene.Load('{level}')"));
    let before = window.game.play_frame();
    window.frame(FIXED_DELTA_TIME);
    assert_eq!(window.game.play_frame(), before + 1 + u64::from(MOST_LENT));
}

#[test]
fn a_tick_that_loads_and_pauses_runs_no_tick_past_the_pause() {
    let level = write_scene("pause", "Level", "");
    let pauses = format!("Scene.Load('{level}') Time.Pause()");
    let pauser = write_scene("pause", "Pauser", &pauses);
    let mut window = Window::running(&format!("Scene.Load('{pauser}')"));
    let before = window.game.play_frame();
    window.frame(FIXED_DELTA_TIME);
    assert_eq!(window.game.play_frame(), before + 2, "Pauser's Start");
    assert_eq!(window.drawn("Level"), Some(0.0), "held where it paused");
}
