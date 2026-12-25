//! Light shut in.

use super::*;

/// A white that sends back all it gets: held under that, it ends at a value, and soon.
#[test]
fn gpu_a_white_closed_room_settles_and_stays_put() {
    let Some(mut r) = renderer() else {
        return;
    };
    let cam = Camera::new(Vec3::new(1.5, 1.5, 1.5), -135.0, -10.0);
    let mut lit = |laps| {
        let mut scene = closed(0.0, Vec3::new(4.0, 3.0, 4.0), [1.0; 3]);
        let lamp = ssil::lamp(&mut scene, Vec3::new(0.0, 1.5, 0.0), 1.0);
        scene.world.light_mut(lamp).unwrap().range = 20.0;
        let mut view = ssil::view(&r);
        let lap = |_| {
            frames(&mut r, &mut view, &scene, &cam, SETTLED);
            everywhere(&r, &view)
        };
        (0..laps).map(lap).collect::<Vec<_>>()
    };
    let path = lit(6);
    let mut once = 0.0;
    one_bounce(|| once = lit(1)[0]);
    eprintln!("[surface cache] a white room: {once} of one bounce, then {path:?}");
    let last = path[5];
    assert!(
        path.iter().all(|l| (l / last - 1.0).abs() < 0.02),
        "{path:?}"
    );
    assert!(last > 4.0 * once && last < 10.0 * once, "{once} to {last}");
}
