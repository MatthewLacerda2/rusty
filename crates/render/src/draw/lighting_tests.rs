use super::{apply_capture, apply_scene_lights, default_lighting_uniform};
use crate::clusters::local_lights;
use crate::ibl::cubemap_capture::CaptureMode;
use rusty_components::{LightComponent, LightMode, LightType};
use rusty_scene::Scene;

fn one_per_mode(light_type: LightType) -> Scene {
    let mut scene = unbaked_per_mode(light_type);
    let baked = (scene.world.ids_with_light().into_iter())
        .filter(|&id| scene.world.light(id).unwrap().mode == LightMode::Baked);
    let baked: Vec<u32> = baked.collect();
    baked
        .into_iter()
        .for_each(|id| scene.lightmaps.took_in_baked(id));
    scene
}

fn unbaked_per_mode(light_type: LightType) -> Scene {
    let mut scene = Scene::new();
    for (k, mode) in LightMode::ALL.into_iter().enumerate() {
        let id = scene.add_entity(mode.name().to_string());
        let light = LightComponent {
            light_type,
            intensity: (k + 1) as f32,
            inner_cone: 20.0,
            outer_cone: 30.0,
            mode,
            ..rusty_scene::create::default_light()
        };
        scene.world.set_light(id, Some(light));
    }
    scene
}

fn directional_intensities(scene: &Scene, capture: bool) -> Vec<f32> {
    let mut uniform = default_lighting_uniform(scene);
    apply_scene_lights(&mut uniform, scene, capture);
    let n = uniform.num_dir_lights as usize;
    let mut out: Vec<f32> = uniform.dir_lights[..n]
        .iter()
        .map(|l| l.intensity)
        .collect();
    out.sort_by(f32::total_cmp);
    out
}

fn local_intensities(scene: &Scene, capture: bool) -> Vec<f32> {
    local_lights(scene, capture)
        .iter()
        .map(|(l, _)| l.intensity)
        .collect()
}

#[test]
fn a_frame_draws_realtime_and_mixed_lights_only() {
    let suns = one_per_mode(LightType::Directional);
    assert_eq!(directional_intensities(&suns, false), vec![1.0, 2.0]);
    for local in [LightType::Point, LightType::Spotlight] {
        assert_eq!(
            local_intensities(&one_per_mode(local), false),
            vec![1.0, 2.0]
        );
    }
}

#[test]
fn a_frame_previews_a_baked_light_no_bake_took_in() {
    let suns = unbaked_per_mode(LightType::Directional);
    assert_eq!(directional_intensities(&suns, false), vec![1.0, 2.0, 3.0]);
    let points = unbaked_per_mode(LightType::Point);
    let drawn: Vec<(f32, f32)> = (local_lights(&points, false).iter())
        .map(|(l, _)| (l.intensity, l.baked))
        .collect();
    assert_eq!(
        drawn,
        vec![(1.0, 0.0), (2.0, 0.0), (3.0, 0.0)],
        "previewed as Mixed: no lightmap holds it yet"
    );
    let area = unbaked_per_mode(LightType::Area);
    assert_eq!(
        local_intensities(&area, false),
        Vec::<f32>::new(),
        "no live panel"
    );
}

#[test]
fn a_bake_capture_draws_mixed_and_baked_lights_only() {
    let suns = one_per_mode(LightType::Directional);
    assert_eq!(directional_intensities(&suns, true), vec![2.0, 3.0]);
    let points = one_per_mode(LightType::Point);
    let baked: Vec<f32> = local_lights(&points, true)
        .iter()
        .map(|(l, _)| l.baked)
        .collect();
    assert_eq!(
        baked,
        vec![0.0, 1.0],
        "a lightmapped surface still skips Baked"
    );
}

#[test]
fn a_sun_a_bake_holds_takes_a_slot_after_the_live_ones() {
    let slots = |scene: &Scene, capture| {
        let mut uniform = default_lighting_uniform(scene);
        apply_scene_lights(&mut uniform, scene, capture);
        let counts = (uniform.num_dir_lights, uniform.num_baked_dir_lights);
        (counts, uniform.dir_lights.map(|l| l.intensity))
    };
    let mut suns = one_per_mode(LightType::Directional);
    assert_eq!(slots(&suns, false), ((2, 1), [2.0, 1.0, 3.0, 0.0]));
    assert_eq!(slots(&suns, true).0, (2, 0), "live in a bake capture");
    let unbaked = unbaked_per_mode(LightType::Directional);
    assert_eq!(slots(&unbaked, false).0, (3, 0), "previewed live");
    // Two more live ones: five suns for four slots.
    for _ in 0..2 {
        let id = suns.add_entity("More".to_string());
        let light = LightComponent {
            light_type: LightType::Directional,
            mode: LightMode::Realtime,
            ..rusty_scene::create::default_light()
        };
        suns.world.set_light(id, Some(light));
    }
    assert_eq!(slots(&suns, false).0, (4, 0), "the live ones come first");
}

#[test]
fn an_ambient_light_ignores_its_mode() {
    let scene = one_per_mode(LightType::Ambient);
    let mut uniform = default_lighting_uniform(&scene);
    apply_scene_lights(&mut uniform, &scene, false);
    assert_eq!(
        uniform.ambient.intensity, 3.0,
        "the last ambient, though Baked"
    );
}

#[test]
fn only_a_frame_draws_the_directional_lightmaps_specular() {
    let scene = Scene::new();
    let lobe = |capture| {
        let mut uniform = default_lighting_uniform(&scene);
        apply_capture(&mut uniform, capture);
        uniform.baked_specular
    };
    assert_eq!(lobe(CaptureMode::default()), 1.0, "a frame (#1695)");
    let bake = CaptureMode {
        static_only: true,
        ..CaptureMode::default()
    };
    assert_eq!(lobe(bake), 0.0, "every bake capture");
}
