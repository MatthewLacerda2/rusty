//! `Breakable` end to end on a committed model: a shot, a drop and a blast break it on the tick
//! they land, its scripts are asked and told in order (`told`), the pieces are pushed, land and
//! go (`blast`), a whole its own script breaks or destroys is no exception (`own`), time, an
//! unload and the navmesh treat them as they should (`around`), and Play/Stop, saves, additive
//! scenes and origin shifts keep it (`lifecycle`).

mod around;
mod blast;
#[cfg(feature = "dev")]
mod lifecycle;
mod own;
mod told;

use glam::Vec3;
use rusty::app::GameWorld;
use rusty::edit::asset_instance::instantiate_asset;
use rusty::scene::Scene;

/// A copy of a committed breakable model, so its sidecar lands in a scratch folder.
pub fn model(name: &str) -> String {
    let from = rusty::core::project::checkout().join("games/topple/assets/models");
    let to = crate::temp::dir().join(name);
    std::fs::copy(from.join(name), &to).unwrap();
    to.to_string_lossy().into_owned()
}

/// The vase's whole, standing at `at`.
pub fn vase(scene: &mut Scene, at: Vec3) -> u32 {
    let reference = format!("{}::Vase", model("vase.glb"));
    instantiate_asset(scene, &reference, None, at).unwrap()
}

/// Every loose piece, ascending.
pub fn loose(scene: &Scene) -> Vec<u32> {
    let ids = scene.world.ids_with_breakable().into_iter();
    ids.filter(|&id| scene.world.breakable(id).unwrap().loose.is_some())
        .collect()
}

pub fn eval(game: &GameWorld, line: &str) -> String {
    game.script_manager().eval(line).expect("evaluates")
}
