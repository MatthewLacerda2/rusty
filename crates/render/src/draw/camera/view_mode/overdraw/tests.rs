use super::super::gpu_fixture::{near, RES};
use super::fixture::{empty, glass, holey, layers, read, red, slab, with_prepass};

fn renderer() -> Option<crate::Renderer> {
    crate::test_gpu::headless_or_skip(RES, RES)
}

#[test]
fn gpu_one_opaque_quad_reads_one_layer_and_an_empty_pixel_black() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, cam) = empty();
    near(read(&mut r, &mut scene, cam), [0; 3], "nothing drawn");
    slab(&mut scene, "Wall", -3.0, None);
    near(read(&mut r, &mut scene, cam), layers(1), "one quad");
}

/// Two slabs 1 cm apart share a depth bucket, so the plain one draws first: back to front.
#[test]
fn gpu_overlapping_opaque_quads_read_two_without_a_prepass_and_one_with() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, cam) = empty();
    slab(&mut scene, "Far", -3.0, None);
    slab(&mut scene, "Near", -2.99, Some(red()));
    r.depth_priming = false;
    near(read(&mut r, &mut scene, cam), layers(2), "drawn in order");
    assert_eq!(r.frame_counters.primed_passes, 0);
    with_prepass(&mut scene, cam);
    r.depth_priming = true;
    near(
        read(&mut r, &mut scene, cam),
        layers(1),
        "after the prepass",
    );
    assert_eq!(r.frame_counters.primed_passes, 1, "the forward pass primed");
}

#[test]
fn gpu_three_glass_panes_over_a_wall_read_four_and_one_behind_it_adds_nothing() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, cam) = empty();
    slab(&mut scene, "Wall", -3.0, None);
    for (i, z) in [-2.0, -2.2, -2.4].into_iter().enumerate() {
        slab(&mut scene, &format!("Pane{i}"), z, Some(glass()));
    }
    near(read(&mut r, &mut scene, cam), layers(4), "three panes");
    slab(&mut scene, "Hidden", -4.0, Some(glass()));
    near(read(&mut r, &mut scene, cam), layers(4), "a pane behind");
}

#[test]
fn gpu_a_cutouts_hole_adds_nothing() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, cam) = empty();
    slab(&mut scene, "Wall", -3.0, None);
    slab(&mut scene, "Grate", -2.0, Some(holey()));
    near(read(&mut r, &mut scene, cam), layers(1), "the hole");
}
