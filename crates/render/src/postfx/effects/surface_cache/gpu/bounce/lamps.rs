//! Lamps at a ray's hit.

use super::*;
use rusty_components::LightType;

const ROOM: Vec3 = Vec3::new(6.0, 3.0, 6.0);

/// `count` of them sharing one lamp's light, `apart` metres from the next.
fn lit_by(count: usize, apart: f32) -> (Scene, Vec<u32>) {
    let mut scene = closed(0.0, ROOM, [0.5; 3]);
    let lamps = (0..count).map(|i| {
        let (x, z) = ((i % 10) as f32 - 4.5, (i / 10) as f32 - 1.5);
        let at = Vec3::new(x * apart, 1.7, z * apart);
        ssil::lamp(&mut scene, at, 6.0 / count as f32)
    });
    let lamps = lamps.collect();
    (scene, lamps)
}

fn inside() -> Camera {
    Camera::new(Vec3::new(2.5, 1.5, 2.5), -135.0, -10.0)
}

fn settled(r: &mut Renderer, scene: &Scene) -> f32 {
    let mut view = ssil::view(r);
    frames(r, &mut view, scene, &inside(), 2 * SETTLED);
    everywhere(r, &view)
}

/// The frames each patch's light and its bounces stand for.
fn stood(r: &Renderer, view: &RenderView) -> Vec<[f32; 2]> {
    let all = slots(r, view);
    let held = all.iter().filter(|p| p.blended > 0);
    held.map(|p| [p.variance[3], p.bounce_frames]).collect()
}

#[test]
fn gpu_a_still_room_of_many_lamps_settles_and_starts_no_patch_over() {
    let Some(mut r) = renderer() else {
        return;
    };
    let (mut scene, lamps) = lit_by(40, 0.5);
    for id in lamps {
        scene.world.light_mut(id).unwrap().cast_shadows = true;
    }
    // Hides some of them from where a ray lands: which it picks tells.
    for x in [-1.5, 0.0, 1.5] {
        let shelf = (Vec3::new(x, 1.0, 0.0), Vec3::new(0.8, 0.8, 3.0));
        ssil::block(&mut scene, &format!("shelf {x}"), shelf, [0.5; 3]);
    }
    let mut view = ssil::view(&r);
    frames(&mut r, &mut view, &scene, &inside(), 3 * SETTLED);
    let light = everywhere(&r, &view);
    let mut was = stood(&r, &view);
    let mut over = [0; 2];
    for _ in 0..SETTLED {
        frames(&mut r, &mut view, &scene, &inside(), 1);
        let now = stood(&r, &view);
        assert_eq!(now.len(), was.len());
        for (a, b) in was.iter().zip(&now) {
            for i in 0..2 {
                over[i] += u32::from(b[i] < a[i]);
            }
        }
        was = now;
    }
    let after = everywhere(&r, &view);
    let count = was.len();
    eprintln!("[surface cache] 40 lamps, {count} patches: {light} to {after}, {over:?} over");
    assert!(count > 500, "{count}");
    assert_eq!(over, [0; 2], "patches that started over");
    assert!((after / light - 1.0).abs() < 0.01, "{light} to {after}");
}

#[test]
fn gpu_a_lamp_switched_off_is_gone_in_half_a_second() {
    let Some(mut r) = renderer() else {
        return;
    };
    let (mut scene, lamps) = lit_by(1, 0.0);
    let mut view = ssil::view(&r);
    frames(&mut r, &mut view, &scene, &inside(), 2 * SETTLED);
    let before = everywhere(&r, &view);
    scene.world.set_light(lamps[0], None);
    let left = [10, 20, 30].map(|n| {
        frames(&mut r, &mut view, &scene, &inside(), n);
        everywhere(&r, &view) / before
    });
    eprintln!("[surface cache] a lamp off, {before}: {left:?} left at 10, 30 and 60 frames");
    assert!(before > 0.05);
    assert!(left[1] < 0.08 && left[2] < 0.04, "{left:?}");
}

/// Two are picked a hit, whatever their number.
#[test]
fn gpu_many_lamps_light_a_room_as_the_one_they_add_up_to() {
    let Some(mut r) = renderer() else {
        return;
    };
    let [one, many] = [1, 30].map(|n| settled(&mut r, &lit_by(n, 0.01).0));
    eprintln!("[surface cache] one lamp {one}, thirty of a thirtieth {many}");
    assert!((many / one - 1.0).abs() < 0.03, "{one} and {many}");
}

#[test]
fn gpu_each_kind_of_lamp_lights_where_it_points_and_a_wall_stops_one_that_casts() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut lit = |kind, down: bool, out: f32, casts| {
        let (mut scene, lamps) = lit_by(1, 0.0);
        let mut light = scene.world.light_mut(lamps[0]).unwrap();
        (light.light_type, light.cast_shadows, light.range) = (kind, casts, 8.0);
        drop(light);
        let mut at = scene.world.transform_mut(lamps[0]).unwrap();
        let way = if down { Vec3::NEG_Y } else { Vec3::Y };
        at.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, way);
        at.position = Vec3::new(0.0, 1.5 + out, 0.0);
        drop(at);
        settled(&mut r, &scene)
    };
    for kind in [LightType::Point, LightType::Spotlight] {
        let inside = lit(kind, true, 0.0, true);
        let [cast, through] = [true, false].map(|casts| lit(kind, true, 2.5, casts));
        eprintln!("[surface cache] {kind:?}: {inside}, above {cast}, casting none {through}");
        assert!(
            inside > 0.01 && through > 0.0,
            "{kind:?}: {inside} {through}"
        );
        // A hit in the very seam of wall and roof is past the roof.
        assert!(cast < 0.002 * inside, "{kind:?} through a roof: {cast}");
        if kind != LightType::Point {
            assert_eq!(lit(kind, false, 2.5, false), 0.0, "{kind:?} up");
        }
    }
}
