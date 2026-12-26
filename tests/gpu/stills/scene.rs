//! Each budgeted scene: its game built as `game` builds it, its saved scene rendered with no
//! sim tick, so nothing moves.

use std::path::Path;

use rusty::core::project::Access;
use rusty::dev::game::{self, Params};
use rusty::dev::harness::Harness;
use rusty::render::test_gpu::{plant, sites_of, KeptList, Planted};

use super::budget::Budget;
use super::budgets;

/// Frames drawn before any is held: first draws, streaming and histories settle.
const SETTLE: u32 = 12;
/// Frames held, so work done every other frame or third is seen.
const HELD: u32 = 6;

/// The game's scene, settled and ready to draw, with the names of the lists made while it
/// settled; `None` with no adapter.
fn still(name: &str, out: &Path) -> Option<(Harness, Vec<String>)> {
    let found = game::find(&game::games_dir(), name).unwrap();
    game::generate(&found, out, &Params::default()).unwrap();
    let opened = rusty::core::project::open(out, Access::Run).unwrap();
    let scene = format!("assets/scenes/{name}.scene");
    let mut harness =
        Harness::on_project_scene(out.join("cache/still"), &scene, opened.settings).unwrap();
    harness.set_size(320, 180);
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

fn hold(name: &str, harness: &mut Harness, budget: &Budget) -> Result<(), String> {
    for _ in 0..HELD {
        let (frame, sites) = sites_of(|| harness.render_frame().expect("a frame"));
        budget.hold(name, &frame.counters.ops, &sites)?;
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

#[test]
fn gpu_a_list_or_a_write_planted_in_every_frame_fails_the_budget() {
    rusty_test_support::alone!(|| {
        let out = crate::temp::dir().join("still_planted");
        let Some((mut harness, _)) = still("smoke", &out) else {
            return;
        };
        for (work, count, at) in [
            (Planted::List(KeptList::MipPlan), "lists_remade", "mip plan"),
            (Planted::Write, "buffer_writes", "gpu/ops/sites.rs"),
        ] {
            plant(Some(work));
            let failed = hold("smoke", &mut harness, &budgets::SMOKE);
            plant(None);
            let said = failed.expect_err("planted work passes the budget");
            assert!(said.contains(&format!("`smoke`: {count} is")), "{said}");
            assert!(
                said.contains("over its budget") && said.contains(at),
                "{said}"
            );
        }
        hold("smoke", &mut harness, &budgets::SMOKE).unwrap();
    });
}
