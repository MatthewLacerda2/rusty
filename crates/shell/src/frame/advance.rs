use rusty_app::{GameWorld, PlayTransition};
use rusty_render::interpolate::DrawPoses;
use rusty_scene::runtime::loads::LoadMode;
use rusty_scene::SceneId;
use rusty_time::FIXED_DELTA_TIME;

use super::FixedTicks;

pub struct Step<'a> {
    pub ticks: &'a mut FixedTicks,
    pub poses: &'a mut DrawPoses,
}

impl<'a> Step<'a> {
    pub fn of(ticks: &'a mut FixedTicks, poses: &'a mut DrawPoses) -> Self {
        Self { ticks, poses }
    }

    pub fn clear(&mut self) {
        self.ticks.clear();
        self.poses.clear();
    }
}

/// An edit-mode follower goes in `GameWorld::edit_frame`, which
/// runs every frame outside Play, stepped or frozen, not here.
pub fn advance_sim(game: &mut GameWorld, mut step: Step<'_>, raw: f32) -> PlayTransition {
    if game.time().borrow().paused {
        step.clear();
        return game.paused_frame();
    }
    let playing = game.scene().borrow().is_playing();
    let heading = game.resources.application.borrow().play_heading();
    if !playing && !heading {
        step.clear();
        return game.tick(raw);
    }
    if playing != heading {
        step.clear();
        let loaded = Loaded::of(game);
        let transition = game.tick(FIXED_DELTA_TIME);
        if transition != PlayTransition::Entered || loaded.landed(game).is_none() {
            return transition;
        }
        return match run_ticks(game, step, 0, true) {
            PlayTransition::None => transition,
            left => left,
        };
    }
    step.poses.settle(&game.scene().borrow());
    let owed = step.ticks.owe(raw);
    run_ticks(game, step, owed, false)
}

/// Per frame: a scene whose `Start` reloads itself would never end.
pub(super) const MOST_LENT: u32 = 8;

/// The `owed` ticks, and one lent to a scene that landed on the last (`fresh`: before the
/// first): its `Awake` and `Start` run in it, so no frame draws the scene as authored.
fn run_ticks(
    game: &mut GameWorld,
    mut step: Step<'_>,
    mut owed: u32,
    mut fresh: bool,
) -> PlayTransition {
    let (mut lent, mut span) = (0, 0);
    loop {
        if owed > 0 {
            owed -= 1;
        } else if fresh && lent < MOST_LENT && !game.time().borrow().paused {
            lent += 1;
        } else {
            break;
        }
        let loaded = Loaded::of(game);
        let transition = game.tick(FIXED_DELTA_TIME);
        if transition != PlayTransition::None {
            // A tick left Play: the rest is edit mode.
            step.clear();
            return transition;
        }
        span += 1;
        let landed = loaded.landed(game);
        if landed == Some(LoadMode::Single) {
            // Nor is the load's own time owed.
            step.clear();
            owed = 0;
        }
        fresh = landed.is_some();
        if !fresh {
            // A scene must not blend from where it landed.
            step.poses.record(&game.scene().borrow());
            step.ticks.blend_over(span);
            span = 0;
        }
    }
    // Still fresh (the cap, a pause): do not delay it.
    if !fresh {
        step.ticks.lend(lent);
    }
    step.poses.set_alpha(step.ticks.alpha());
    PlayTransition::None
}

struct Loaded {
    scene: SceneId,
    newest: Option<u32>,
}

impl Loaded {
    fn of(game: &GameWorld) -> Self {
        let scene = game.scene().borrow();
        let newest = scene.loaded.handles().last().copied();
        let scene = scene.id();
        Self { scene, newest }
    }

    fn landed(&self, game: &GameWorld) -> Option<LoadMode> {
        let now = Self::of(game);
        if now.scene != self.scene {
            return Some(LoadMode::Single);
        }
        (now.newest > self.newest).then_some(LoadMode::Additive)
    }
}
