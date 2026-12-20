use super::gpu_fixture::{near, shot, wall, RES};

/// The ramp `heat` draws, in the bytes the target writes: dark grey, then blue, green, yellow,
/// red, each channel the ramp's value times 255 (`docs/api/Camera.md`'s `"LightCount"` row).
fn heat(t: f32) -> [u8; 3] {
    let x = t.clamp(0.0, 1.0) * 4.0;
    let stops = [
        [0.1, 0.1, 0.1],
        [0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
        [1.0, 0.0, 0.0],
    ];
    let i = (x.floor() as usize).min(3);
    let f = x - i as f32;
    std::array::from_fn(|k| {
        let c = stops[i][k] + (stops[i + 1][k] - stops[i][k]) * f;
        (c * 255.0).round() as u8
    })
}

/// A lamp at `x` in front of the wall, as `wall()`'s own lamp sits.
fn lamp_at(scene: &mut rusty_scene::Scene, x: f32) -> u32 {
    let lamp = scene.add_entity("Lamp".into());
    scene.world.transform_mut(lamp).unwrap().position = glam::Vec3::new(x, 0.0, -1.5);
    let light = rusty_components::LightComponent {
        intensity: 5.0,
        cast_shadows: false,
        ..rusty_scene::create::default_light()
    };
    scene.world.set_light(lamp, Some(light));
    lamp
}

#[test]
fn gpu_light_count_reads_the_lamps_its_cluster_lists() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = wall();
    let cam = Some(cam);
    let mut lit = 1;
    near(
        shot(&mut r, &mut scene, cam, "LightCount"),
        heat(1.0 / 32.0),
        "one lamp",
    );
    for want in [8, 16, 24, 32, 33] {
        while lit < want {
            lamp_at(&mut scene, 0.02 * lit as f32);
            lit += 1;
        }
        // The cluster lists 32 at most: 33 lamps read the cap, the same as 32.
        let counted = want.min(32);
        near(
            shot(&mut r, &mut scene, cam, "LightCount"),
            heat(counted as f32 / 32.0),
            &format!("{want} lamps"),
        );
    }
}

#[test]
fn gpu_light_count_reads_zero_with_no_lamp_and_after_the_last_goes() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = wall();
    let cam = Some(cam);
    let lamp = scene.find_entity_by_name("Lamp").unwrap();
    scene.world.set_light(lamp, None);
    near(
        shot(&mut r, &mut scene, cam, "LightCount"),
        heat(0.0),
        "no lamp in the scene",
    );
    let lamps: Vec<u32> = (0..8)
        .map(|i| lamp_at(&mut scene, 0.02 * i as f32))
        .collect();
    near(
        shot(&mut r, &mut scene, cam, "LightCount"),
        heat(8.0 / 32.0),
        "eight lamps",
    );
    for id in lamps {
        scene.world.set_light(id, None);
    }
    near(
        shot(&mut r, &mut scene, cam, "LightCount"),
        heat(0.0),
        "the last lamp removed",
    );
}

#[test]
fn gpu_an_unlit_surface_reads_the_zero_colour() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = wall();
    // A light's own mesh runs no light loop (`Variant::Unlit`): the wall carries a light too.
    let wall_id = scene.find_entity_by_name("Wall").unwrap();
    let light = rusty_components::LightComponent {
        cast_shadows: false,
        ..rusty_scene::create::default_light()
    };
    scene.world.set_light(wall_id, Some(light));
    near(
        shot(&mut r, &mut scene, Some(cam), "LightCount"),
        heat(0.0),
        "unlit",
    );
}
