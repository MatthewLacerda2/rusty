//! What is compared with the threshold, and what the whole's scripts hear.

use glam::Vec3;
use rusty::scene::Scene;

use super::{eval, loose, vase};
use crate::damage::play;
use crate::play::{attach_script, run};

/// Takes `TAKE` of the damage (all of it when `nil`) and logs both callbacks in `LOG`.
const LOGGER: &str = r#"
LOG = ''
local M = {}
function M.OnTakeDamage(id, amount) LOG = LOG .. 'hit ' return TAKE and amount * TAKE end
function M.OnBreak(id, point)
  LOG = LOG .. string.format('break %.1f %s ', point.y, Breakable.IsBroken(id))
end
return M
"#;

#[test]
fn a_real_hit_breaks_once_and_the_script_answers_first() {
    let mut scene = Scene::new();
    let id = vase(&mut scene, Vec3::Y);
    attach_script(&mut scene, id, "vase_told.lua", LOGGER);
    let mut game = play(scene);
    let held = format!("TAKE = 0.05 return Damage.Apply({id}, 10), Breakable.IsBroken({id})");
    assert_eq!(eval(&game, &held), "0.5, false", "0.5 is under 1");
    let shot = format!(
        "TAKE = nil LOG = '' \
         local taken = Damage.ApplyPoint({{ id = {id}, point = {{ x = 0, y = 1.2, z = 0 }} }}, \
           25, 0, 0, 1) \
         return taken, LOG, Breakable.Break({id}), Damage.Apply({id}, 25), LOG"
    );
    assert_eq!(
        eval(&game, &shot),
        "25, hit break 1.2 true , false, 25, hit break 1.2 true hit ",
        "a broken one is hit, never broken again"
    );
    let count = |game: &rusty::app::GameWorld| loose(&game.world.scene.borrow()).len();
    assert_eq!(count(&game), 10);
    run(&mut game, 1);
    let scene = game.world.scene.borrow();
    let moving = |&id: &u32| scene.world.rigidbody(id).unwrap().velocity != Vec3::ZERO;
    assert!(
        loose(&scene).iter().all(moving),
        "stepped on the tick they left"
    );
}

#[test]
fn with_no_script_the_hits_damage_is_compared_from_a_piece_too() {
    let mut scene = Scene::new();
    let id = vase(&mut scene, Vec3::Y);
    let piece = scene.world.children(id)[3];
    scene.world.set_static(id, true);
    let game = play(scene);
    let line = format!(
        "Breakable.SetDamageThreshold({id}, 5) \
         local none = Damage.Apply({piece}, 4.9) \
         local held = Breakable.IsBroken({id}) \
         Damage.Apply({piece}, 5) \
         return none, held, Breakable.IsBroken({id}), Scene.IsStatic({id})"
    );
    assert_eq!(eval(&game, &line), "0, false, true, true");
    let healed =
        format!("Breakable.SetDamageThreshold({piece}, 0) return Damage.Apply({piece}, 0)");
    assert_eq!(eval(&game, &healed), "0");
}

#[test]
fn a_drop_breaks_on_the_tick_it_lands_and_tells_the_script_after_the_collision() {
    let mut scene = Scene::new();
    crate::damage::static_box(&mut scene, Vec3::Y * -0.5, Vec3::new(20.0, 1.0, 20.0), None);
    let id = vase(&mut scene, Vec3::Y * 2.0);
    let body = rusty::edit::authoring::default_rigidbody();
    scene.world.set_rigidbody(id, Some(body));
    scene.world.breakable_mut(id).unwrap().impact_threshold = 2.0;
    let log = "LOG = '' return { \
        OnCollisionEnter = function(id) LOG = LOG .. 'hit' .. Time.frameCount() .. ' ' end, \
        OnBreak = function(id, p) LOG = LOG .. 'break' .. Time.frameCount() end }";
    attach_script(&mut scene, id, "vase_drop.lua", log);
    let mut game = play(scene);
    for _ in 0..90 {
        run(&mut game, 1);
        if !eval(&game, "return LOG").is_empty() {
            break;
        }
    }
    let same = "local a, b = LOG:match('^hit(%d+) break(%d+)$') return a ~= nil and a == b";
    assert_eq!(eval(&game, same), "true", "{}", eval(&game, "return LOG"));
}
