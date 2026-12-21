//! A mode is a file and a row: one added on this thread alone is drawn
//! (`crates/render/src/CLAUDE.md`, *Adding a debug view mode*).

use super::gpu_fixture::{near, shot, wall, RES};
use rusty_core::view_mode::{add, Row};

const THROWAWAY: &str = "#define_import_path forward::view_modes::throwaway
#import forward::view_inputs::{ViewInputs, data}

fn color(v: ViewInputs) -> vec3<f32> {
    return data(vec3<f32>(0.25, 0.5, 0.75));
}
";

#[test]
fn gpu_a_mode_added_from_a_file_and_a_row_alone_is_drawn() {
    let row = Row {
        name: "Throwaway",
        id: 900,
        white: false,
    };
    // Before the renderer composes its shaders, on the thread that builds it.
    add(row, THROWAWAY);
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = wall();
    let cam = Some(cam);
    let shaded = shot(&mut r, &mut scene, cam, "Shaded");
    near(
        shot(&mut r, &mut scene, cam, "Throwaway"),
        [64, 128, 191],
        "the added mode's colour",
    );
    assert_eq!(shot(&mut r, &mut scene, cam, "Shaded"), shaded, "Shaded");
}
