use super::gpu_fixture::{near, shot, srgb, wall, RES};

/// The ramp `heat` draws, in linear colour: dark grey, then blue, green, yellow, red.
fn heat(t: f32) -> [f32; 3] {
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
    std::array::from_fn(|k| stops[i][k] + (stops[i + 1][k] - stops[i][k]) * f)
}

fn lamp_at(scene: &mut rusty_scene::Scene, x: f32) {
    let lamp = scene.add_entity("Lamp".into());
    scene.world.transform_mut(lamp).unwrap().position = glam::Vec3::new(x, 0.0, -1.5);
    let light = rusty_components::LightComponent {
        intensity: 5.0,
        cast_shadows: false,
        ..rusty_scene::create::default_light()
    };
    scene.world.set_light(lamp, Some(light));
}

#[test]
fn gpu_light_count_reads_the_lights_its_cluster_lists() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = wall();
    let cam = Some(cam);
    near(
        shot(&mut r, &mut scene, cam, "LightCount"),
        srgb(heat(1.0 / 32.0)),
        "one lamp",
    );
    for i in 1..8 {
        lamp_at(&mut scene, 0.02 * i as f32);
    }
    near(
        shot(&mut r, &mut scene, cam, "LightCount"),
        srgb(heat(8.0 / 32.0)),
        "eight lamps",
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
        srgb(heat(0.0)),
        "unlit",
    );
}
