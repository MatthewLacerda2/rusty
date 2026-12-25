//! What a mesh's *Cast Shadows* hides from the light at a ray's hit.

use super::*;
use rusty_components::ShadowCasting;

const ROOM: Vec3 = Vec3::new(6.0, 3.0, 6.0);

fn settled(r: &mut Renderer, scene: &Scene) -> f32 {
    let cam = Camera::new(Vec3::new(2.5, 1.5, 2.5), -135.0, -10.0);
    let mut view = ssil::view(r);
    frames(r, &mut view, scene, &cam, 2 * SETTLED);
    everywhere(r, &view)
}

/// As `docs/api/Light.md` has it set up.
#[test]
fn gpu_a_lamp_in_its_bulb_lights_a_room_where_the_bulb_casts_none() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut lit = |bulb: Option<ShadowCasting>| {
        let mut scene = closed(0.0, ROOM, [0.5; 3]);
        let at = Vec3::new(0.0, 1.7, 0.0);
        let lamp = ssil::lamp(&mut scene, at, 6.0);
        scene.world.light_mut(lamp).unwrap().cast_shadows = true;
        if let Some(casts) = bulb {
            let id = ssil::block(&mut scene, "bulb", (at, Vec3::splat(0.2)), BLACK);
            scene.world.mesh_mut(id).unwrap().cast_shadows = casts;
        }
        settled(&mut r, &scene)
    };
    let [bare, off, on] = [None, Some(ShadowCasting::Off), Some(ShadowCasting::On)].map(&mut lit);
    eprintln!("[surface cache] a lamp bare {bare}, in a bulb casting none {off}, casting {on}");
    assert!(bare > 0.05);
    assert!((off / bare - 1.0).abs() < 0.05, "{off} of {bare}");
    assert!(on < 0.01 * bare, "{on} of {bare}");
}

#[test]
fn gpu_the_sun_lights_a_room_through_a_roof_that_casts_none() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut lit = |casts| {
        let mut scene = closed(0.0, ROOM, [0.5; 3]);
        sun(&mut scene, Vec3::NEG_Y);
        let roof = scene.find_entity_by_name("y hi").unwrap();
        scene.world.mesh_mut(roof).unwrap().cast_shadows = casts;
        settled(&mut r, &scene)
    };
    let [off, on] = [ShadowCasting::Off, ShadowCasting::On].map(&mut lit);
    eprintln!("[surface cache] the sun through a roof casting none {off}, casting {on}");
    assert!(off > 0.05 && on < 0.01 * off, "{off} and {on}");
}

/// A detailed roof casting none and the simple shape that casts for it: the sun and a lamp
/// above both.
#[test]
fn gpu_no_light_comes_through_a_roof_whose_stand_in_casts_for_it() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut lit = |sunny: bool, stand_in: bool| {
        let mut scene = closed(0.0, ROOM, [0.5; 3]);
        if sunny {
            sun(&mut scene, Vec3::NEG_Y);
        } else {
            let lamp = ssil::lamp(&mut scene, Vec3::new(0.0, 5.0, 0.0), 40.0);
            let mut lamp = scene.world.light_mut(lamp).unwrap();
            (lamp.range, lamp.cast_shadows) = (12.0, true);
        }
        let roof = scene.find_entity_by_name("y hi").unwrap();
        scene.world.mesh_mut(roof).unwrap().cast_shadows = ShadowCasting::Off;
        if stand_in {
            let over = (Vec3::new(0.0, 3.5, 0.0), Vec3::new(7.0, 0.2, 7.0));
            let id = ssil::block(&mut scene, "stand-in", over, BLACK);
            scene.world.mesh_mut(id).unwrap().cast_shadows = ShadowCasting::ShadowsOnly;
        }
        settled(&mut r, &scene)
    };
    for sunny in [true, false] {
        let [open, shut] = [false, true].map(|stand_in| lit(sunny, stand_in));
        eprintln!(
            "[surface cache] sun {sunny}: through the roof {open}, its stand-in over it {shut}"
        );
        assert!(open > 0.05 && shut < 0.01 * open, "{open} and {shut}");
    }
}
