//! Each budgeted scene: its game built as `game` builds it, its saved scene rendered with no
//! sim tick, so nothing moves.

use std::path::Path;

use rusty::core::project::Access;
use rusty::dev::game::{self, Params};
use rusty::dev::harness::Harness;
use rusty::render::test_gpu::{sites_of, KeptList};

use super::budget::Budget;
use super::budgets;

/// Frames drawn before any is held: first draws, streaming and histories settle.
const SETTLE: u32 = 12;
/// Frames held, so work done every other frame or third is seen.
const HELD: u32 = 6;

/// The game's scene, settled and ready to draw, with the names of the lists made while it
/// settled; `None` with no adapter.
pub(super) fn still(name: &str, out: &Path) -> Option<(Harness, Vec<String>)> {
    still_after(name, out, |_| {})
}

pub(super) fn still_after(
    name: &str,
    out: &Path,
    ready: impl FnOnce(&Harness),
) -> Option<(Harness, Vec<String>)> {
    let found = game::find(&game::games_dir(), name).unwrap();
    game::generate(&found, out, &Params::default()).unwrap();
    let opened = rusty::core::project::open(out, Access::Run).unwrap();
    let scene = format!("assets/scenes/{name}.scene");
    let mut harness =
        Harness::on_project_scene(out.join("cache/still"), &scene, opened.settings).unwrap();
    harness.set_size(320, 180);
    ready(&harness);
    let renderer = harness.renderer()?;
    renderer.stream_textures(true);
    let (_, sites) = sites_of(|| assert!(harness.settle((320, 180), SETTLE), "{name} renders"));
    let mut lists: Vec<_> = (sites.iter().filter(|s| s.count == "lists_remade"))
        .filter_map(|s| s.what.clone())
        .collect();
    lists.sort();
    lists.dedup();
    Some((harness, lists))
}

pub(super) fn hold(name: &str, harness: &mut Harness, budget: &Budget) -> Result<(), String> {
    let frames: Vec<_> = (0..HELD)
        .map(|_| sites_of(|| harness.render_frame().expect("a frame")))
        .collect();
    // Rays differ frame to frame: hold the most.
    let rays = frames
        .iter()
        .map(|(f, _)| f.counters.surface_cache_rays)
        .max();
    for (mut frame, sites) in frames {
        frame.counters.surface_cache_rays = rays.unwrap_or(0);
        budget.hold(name, &frame.counters, &sites)?;
    }
    Ok(())
}

fn holds(name: &str, budget: &Budget) {
    let out = crate::temp::dir().join(format!("still_{name}"));
    let Some((mut harness, _)) = still(name, &out) else {
        return;
    };
    if let Err(wrong) = hold(name, &mut harness, budget) {
        panic!("{wrong}");
    }
}

#[test]
fn gpu_a_still_smoke_scene_keeps_to_its_budget() {
    rusty_test_support::alone!(|| holds("smoke", &budgets::SMOKE));
}

#[test]
fn gpu_a_still_showroom_scene_keeps_to_its_budget() {
    rusty_test_support::alone!(|| holds("showroom", &budgets::SHOWROOM));
}

#[test]
fn gpu_a_still_lab_scene_keeps_to_its_budget() {
    rusty_test_support::alone!(|| holds("lab", &budgets::LAB));
}

#[test]
fn gpu_a_still_grove_scene_keeps_to_its_budget() {
    rusty_test_support::alone!(|| {
        let out = crate::temp::dir().join("still_grove");
        let Some((mut harness, made)) = still("grove", &out) else {
            return;
        };
        says(
            &made,
            &[
                KeptList::LodGroups,
                KeptList::LodPick,
                KeptList::KeptCasters,
            ],
        );
        hold("grove", &mut harness, &budgets::GROVE).unwrap_or_else(|wrong| panic!("{wrong}"));
    });
}

fn says(made: &[String], lists: &[KeptList]) {
    for list in lists {
        let name = list.name().to_string();
        assert!(made.contains(&name), "`{name}` not said: {made:?}");
    }
}

/// A count of no list proves nothing unless the rows are wired: the scenes' first frames
/// make these.
#[test]
fn gpu_a_scene_s_first_frames_say_which_lists_they_make() {
    rusty_test_support::alone!(|| {
        let out = crate::temp::dir().join("still_lists");
        let Some((_, made)) = still("lab", &out) else {
            return;
        };
        says(
            &made,
            &[
                KeptList::UnstreamedMaps,
                KeptList::StreamedTextures,
                KeptList::TextureSights,
                KeptList::Occlusion,
                KeptList::CasterIndex,
                KeptList::StaticDraws,
                KeptList::RayTree,
                KeptList::RayMaps,
                KeptList::RayProbes,
            ],
        );
    });
}
