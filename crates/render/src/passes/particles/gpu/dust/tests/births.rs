use glam::Vec3;

use super::{dust, rig, RES};
use rusty_scene::create::{create_entity, Primitive};

/// What the camera sees of the ball's front, in pixels: its outline's area.
fn ball_pixels() -> f32 {
    let fov = rusty_scene::Camera::new(Vec3::ZERO, 0.0, 0.0)
        .fov
        .to_radians();
    let radius = (1.0f32 / 4.0).asin().tan() / (fov * 0.5).tan() * RES as f32 * 0.5;
    std::f32::consts::PI * radius * radius
}

#[test]
fn gpu_a_dissolving_ball_turns_to_particles_on_its_surface_in_its_colours() {
    let Some(mut r) = rig("births", dust(1.0)) else {
        return;
    };
    r.frame(0.0);
    assert_eq!(r.count(), 0, "a whole ball sheds nothing");
    for i in 1..=8 {
        r.frame(i as f32 / 8.0);
    }
    let flakes = r.living();
    let share = flakes.len() as f32 / ball_pixels();
    assert!((share - 1.0).abs() < 0.05, "every pixel once: {share}");
    let (mut up, mut down) = (Vec::new(), Vec::new());
    for p in &flakes {
        let at = Vec3::from(p.position);
        assert!(
            (at.length() - 1.0).abs() < 0.03 && at.z > 0.0,
            "on it: {at}"
        );
        let [red, _, blue, _] = p.color;
        // At the poles a triangle spans both colours.
        match at.x * f32::from(at.y.abs() < 0.8) {
            x if x < -0.3 => assert!(red > 3.0 * blue, "{at}: {:?}", p.color),
            x if x > 0.3 => assert!(blue > 3.0 * red, "{at}: {:?}", p.color),
            _ => {}
        }
        match at.y {
            y if y > 0.6 => up.push(red + blue),
            y if y < -0.6 => down.push(red + blue),
            _ => {}
        }
        // The camera is 3 to 4 m away.
        assert!(p.size > 0.01 && p.size < 0.08, "a pixel wide: {}", p.size);
    }
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
    let (up, down) = (mean(&up), mean(&down));
    assert!(up > 2.0 * down, "lit from above: {up} over {down}");
}

#[test]
fn gpu_only_what_is_cut_while_it_is_seen_sheds() {
    let Some(mut r) = rig("still", dust(1.0)) else {
        return;
    };
    r.frame(0.3);
    assert_eq!(r.count(), 0, "first seen at 0.3: no last amount");
    r.frame(0.6);
    let some = r.count();
    assert!(some > 100, "{some}");
    r.frame(0.6);
    r.frame(0.6);
    assert_eq!(r.count(), some, "none while the amount stands still");
    r.frame(0.2);
    assert_eq!(r.count(), some, "a fall sheds nothing");
    let ahead = r.camera.clone();
    r.camera.yaw += 180.0;
    r.frame(0.9);
    r.camera = ahead;
    r.frame(0.9);
    assert_eq!(r.count(), some, "what went unseen sheds nothing later");
}

#[test]
fn gpu_a_wall_hides_the_births_behind_it() {
    let Some(mut r) = rig("wall", dust(1.0)) else {
        return;
    };
    {
        let scene = &mut *r.scene.borrow_mut();
        let wall = create_entity(scene, "Wall", Some(Primitive::Box));
        let mut t = scene.world.transform_mut(wall).expect("a wall");
        (t.position, t.scale) = (Vec3::new(-2.0, 0.0, 2.0), Vec3::new(4.0, 8.0, 0.1));
    }
    r.frame(0.0);
    r.frame(1.0);
    let flakes = r.living();
    assert!(flakes.len() > 500, "{}", flakes.len());
    let left = flakes.iter().filter(|p| p.position[0] < -0.02).count();
    assert_eq!(left, 0, "the wall covers the left half");
}

#[test]
fn gpu_a_dissolve_sheds_as_much_at_any_frame_rate() {
    let shed = |tag: &str, frames: u32| {
        let mut r = rig(tag, dust(0.5))?;
        for i in 0..=frames {
            r.frame(i as f32 / frames as f32);
        }
        Some(r.count() as f32)
    };
    let (Some(slow), Some(fast)) = (shed("slow", 15), shed("fast", 60)) else {
        return;
    };
    let half = ball_pixels() * 0.5;
    // Each pixel is kept by chance: three standard deviations of half of them.
    let chance = 3.0 * (half * 0.5).sqrt() / half;
    for count in [slow, fast] {
        assert!(
            (count / half - 1.0).abs() < chance + 0.05,
            "{count} of {half}"
        );
    }
}
