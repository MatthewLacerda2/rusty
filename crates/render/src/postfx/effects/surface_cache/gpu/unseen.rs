//! A patch the camera looks away from: kept for its keep, given up past it.

use super::light::LIT;
use super::*;
use crate::postfx::effects::surface_cache::KEEP;

/// The floor's patches seen after `frame`: not the wall's top.
fn floor_since(mut patches: Vec<Patch>, frame: u32) -> Vec<Patch> {
    patches.retain(|p| p.seen > frame && p.faces(Vec3::Y) && p.at().y < 1.0);
    patches
}

#[test]
fn gpu_a_patch_seen_again_within_its_keep_goes_on_and_past_it_starts_over() {
    let Some(mut r) = renderer() else {
        return;
    };
    // The wall's rays would keep the floor's.
    BOUNCES.set(1.0);
    for (gone, kept) in [(KEEP / 2, true), (KEEP + 1, false)] {
        let (mut scene, sun) = walled();
        let mut view = ssil::view(&r);
        frames(&mut r, &mut view, &scene, &above(), SETTLED);
        let before = mean(&patches(&r, &view), LIT).0;
        assert!(before.x > 0.05, "lit by the wall: {before}");
        // Out of sight the sun goes out and the floor rises, within the same cells.
        frames(&mut r, &mut view, &scene, &away(), gone);
        scene.world.set_light(sun, None);
        let floor = scene.find_entity_by_name("floor").unwrap();
        scene.world.transform_mut(floor).unwrap().position.y += RISE;
        frames(&mut r, &mut view, &scene, &above(), 1);

        let floor = floor_since(patches(&r, &view), SETTLED + gone);
        assert!(floor.len() > 20, "{} patches asked for", floor.len());
        let red = |p: &Patch| p.irradiance().x;
        let most = floor.iter().map(red).fold(0.0, f32::max);
        eprintln!("[surface cache] {gone} frames gone: {before}, back at most {most}");
        if kept {
            assert!(most > 0.5 * before.x, "its light goes on: {most}");
            assert!(floor.iter().any(|p| p.blended > 1), "and its count");
        } else {
            assert!(most == 0.0, "light put out while it was gone");
            assert!(floor.iter().all(|p| p.blended == 1), "a frame of rays");
            let up = |p: &Patch| (p.position[1] - RISE).abs() < 0.01;
            assert!(floor.iter().all(up), "on the floor as it stands");
        }
    }
    BOUNCES.set(3.0);
}

/// Metres, the floor's top staying in the cell it was in.
pub(super) const RISE: f32 = 0.2;
