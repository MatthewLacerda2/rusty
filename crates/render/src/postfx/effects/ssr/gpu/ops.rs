use super::fixture::{eye, renderer, scene, H, MIRROR, RED, W};
use crate::gpu::ops::OpCounts;
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};

/// The trace's blocks and their gather (`Medium` marches at half), the resolve and the hit
/// pyramids' four levels below the first; no submit, since it records into the camera's encoder.
const SSR: OpCounts = OpCounts {
    render_passes: 7,
    compute_passes: 0,
    submits: 0,
    bind_groups_created: 0,
    buffer_writes: 1,
    textures_created: 0,
    buffers_grown: 0,
    pipelines_built: 0,
    lists_remade: 0,
    // The frame the rays read, copied whole.
    texture_copies: 1,
    texels_copied: W as u64 * H as u64,
};

fn still(r: &mut Renderer, on: bool) -> OpCounts {
    let (s, _) = scene(on, MIRROR, RED);
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, W, H);
    let out = view.color_target_view().unwrap();
    for _ in 0..4 {
        r.render(&mut view, &s, &eye(), &out, false);
    }
    r.frame_counters.ops
}

fn minus(a: OpCounts, b: OpCounts) -> OpCounts {
    OpCounts {
        render_passes: a.render_passes - b.render_passes,
        compute_passes: a.compute_passes - b.compute_passes,
        submits: a.submits - b.submits,
        bind_groups_created: a.bind_groups_created - b.bind_groups_created,
        buffer_writes: a.buffer_writes - b.buffer_writes,
        textures_created: a.textures_created - b.textures_created,
        buffers_grown: a.buffers_grown - b.buffers_grown,
        pipelines_built: a.pipelines_built - b.pipelines_built,
        lists_remade: a.lists_remade - b.lists_remade,
        texture_copies: a.texture_copies - b.texture_copies,
        texels_copied: a.texels_copied - b.texels_copied,
    }
}

#[test]
fn gpu_a_still_ssr_frame_adds_a_render_pass_per_pyramid_level_and_no_compute_pass() {
    let Some(mut r) = renderer() else { return };
    let (on, off) = (still(&mut r, true), still(&mut r, false));
    eprintln!("[ssr] still frame: on {on:?}, off {off:?}");
    assert_eq!(minus(on, off), SSR, "on {on:#?}, off {off:#?}");
}
