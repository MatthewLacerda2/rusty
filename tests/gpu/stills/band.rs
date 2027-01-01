//! How a count is held to its line, on made-up frames: the rays within their band, every
//! other count exactly. No GPU.

use rusty::render::RenderCounters;

use super::budget::Budget;
use super::budgets;

/// The doorway's line of rays is 6,058, and 5% of it is 302.
const LINE: Budget = budgets::DOORWAY;

/// A frame that did what `LINE` says, but traced `rays` and remade `lists` lists.
fn held(rays: u64, lists: u32) -> Result<(), String> {
    let mut frame = RenderCounters::default();
    frame.ops.render_passes = LINE.render_passes;
    frame.ops.compute_passes = LINE.compute_passes;
    frame.ops.buffer_writes = LINE.buffer_writes;
    frame.ops.bind_groups_created = LINE.bind_groups_created;
    frame.ops.textures_created = LINE.textures_created;
    frame.ops.buffers_grown = LINE.buffers_grown;
    frame.ops.lists_remade = lists;
    frame.ops.texture_copies = LINE.texture_copies;
    frame.ops.texels_copied = LINE.texels_copied;
    frame.surface_cache_rays = rays;
    LINE.hold("made up", &frame, &[])
}

#[test]
fn rays_inside_the_band_pass() {
    for rays in [5_756, 6_050, 6_058, 6_200, 6_360] {
        assert_eq!(held(rays, LINE.lists_remade), Ok(()), "{rays}");
    }
}

#[test]
fn rays_just_past_either_side_of_the_band_fail() {
    for (rays, side) in [(5_755, "under its budget"), (6_361, "over its budget")] {
        let said = held(rays, LINE.lists_remade).expect_err("outside the band");
        assert!(said.contains(side), "{said}");
        assert!(said.contains("held within 5% of it, either way"), "{said}");
    }
    let said = held(5_755, LINE.lists_remade).expect_err("under");
    assert!(said.contains("Lower it to 5755"), "{said}");
}

#[test]
fn an_exact_count_one_off_still_fails() {
    for lists in [LINE.lists_remade - 1, LINE.lists_remade + 1] {
        let said = held(LINE.surface_cache_rays, lists).expect_err("one off");
        assert!(said.contains("lists_remade is"), "{said}");
        assert!(!said.contains("held within"), "{said}");
    }
}
