//! The camera on the move: a surface that changes ring goes on from the light it had.

use super::*;

const STEP: f32 = 0.1;

/// The light at `p` along a walk, by the first's, and the least share.
fn walked(
    r: &mut Renderer,
    (view, scene): (&mut RenderView, &Scene),
    along: impl Iterator<Item = Camera>,
    p: Vec3,
) -> (Vec<f32>, f32) {
    let mut light = Vec::new();
    let mut least = 1.0f32;
    for (i, cam) in along.enumerate() {
        frames(r, view, scene, &cam, 1);
        if i % 5 == 0 {
            let (now, share) = taken(r, view, &cam, p);
            light.push(now.x);
            least = least.min(share);
        }
    }
    let first = light[0];
    (light.iter().map(|l| l / first).collect(), least)
}

#[test]
fn gpu_walking_up_to_a_wall_and_back_off_it_never_drops_or_flickers_its_light() {
    let Some(mut r) = renderer() else {
        return;
    };
    let scene = street();
    let mut view = wide(&r);
    let p = on_wall(-20.0);
    let steps = 420;
    frames(&mut r, &mut view, &scene, &down(32.0), LONG);
    // From 52 m to 10 m: out of the third ring, through the second, into the first.
    for back in [false, true] {
        let at = |i: u32| if back { steps - i } else { i };
        let along = (0..=steps).map(|i| down(32.0 - at(i) as f32 * STEP));
        let (light, least) = walked(&mut r, (&mut view, &scene), along, p);
        let most = light.windows(2).map(|w| (w[1] / w[0] - 1.0).abs());
        let most = most.fold(0.0, f32::max);
        let span = light
            .iter()
            .fold([1.0f32; 2], |[lo, hi], l| [lo.min(*l), hi.max(*l)]);
        eprintln!("[surface cache] back {back}: {span:?}, by {most} at once, share {least}");
        assert!(least > 0.95, "{least}");
        assert!(most < 0.05, "{most} between two looks 5 frames apart");
        assert!(span[0] > 0.85 && span[1] < 1.15, "{span:?}");
    }
}

/// On the very frame a cut brings it near, or a step back takes it into the next ring's reach.
#[test]
fn gpu_a_surface_that_changes_ring_at_once_starts_from_the_light_it_had() {
    let Some(mut r) = renderer() else {
        return;
    };
    let scene = street();
    let p = on_wall(-20.0);
    for (from, to) in [(60.0, -10.0), (-10.0, -7.0)] {
        let mut view = wide(&r);
        frames(&mut r, &mut view, &scene, &down(from), LONG);
        let was = taken(&r, &view, &down(from), p).0.x;
        for n in [1, 3, 12, 48, 64] {
            frames(&mut r, &mut view, &scene, &down(to), n);
            let (now, share) = taken(&r, &view, &down(to), p);
            eprintln!(
                "[surface cache] {from} to {to}, {n} on: {was} to {}, {share}",
                now.x
            );
            assert!(share > 0.9, "{share}");
            assert!((now.x / was - 1.0).abs() < 0.15, "{} of {was}", now.x);
        }
        let new = if to > from { 1 } else { 0 };
        let here = |q: &&Patch| q.side / 6 == new && q.at().distance(p) < 2.0;
        let held = slots(&r, &view);
        let counts: Vec<u32> = held.iter().filter(here).map(|q| q.blended).collect();
        assert!(!counts.is_empty(), "the new ring's are made");
        // What they took over, not the 128 frames since.
        assert!(counts.iter().all(|&n| n > 150), "{counts:?}");
    }
}

/// Out facing the way it walks, turned, and back.
#[test]
fn gpu_a_hundred_metres_out_and_back_finds_the_light_it_left() {
    let Some(mut r) = renderer() else {
        return;
    };
    let scene = street();
    let mut view = wide(&r);
    let p = on_wall(-30.0);
    frames(&mut r, &mut view, &scene, &down(0.0), LONG);
    let was = taken(&r, &view, &down(0.0), p).0.x;
    // Its keep runs out on the way.
    let steps = 300;
    let step = 100.0 / steps as f32;
    for i in 0..steps {
        frames(&mut r, &mut view, &scene, &up(i as f32 * step), 1);
    }
    let along = (0..=steps).map(|i| down(100.0 - i as f32 * step));
    let mut late = Vec::new();
    for (i, cam) in along.enumerate() {
        frames(&mut r, &mut view, &scene, &cam, 1);
        // Past the last ring's band.
        if i >= 150 && i % 10 == 0 {
            late.push(taken(&r, &view, &cam, p));
        }
    }
    let least = late.iter().map(|l| l.1).fold(1.0, f32::min);
    let off = late.iter().map(|l| (l.0.x / was - 1.0).abs());
    let off = off.fold(0.0, f32::max);
    eprintln!("[surface cache] out and back: {off} off {was} at most, share {least}");
    assert!(least > 0.95 && off < 0.15, "{least} and {off}");
}
