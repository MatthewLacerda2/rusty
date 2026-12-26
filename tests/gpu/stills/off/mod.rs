//! A feature that is off costs nothing: a view with it configured and switched off, by its
//! own flag or by the player's option, counts what one that never had it counts.

mod features;
mod switches;

use glam::{Quat, Vec3};

use rusty::components::{CameraComponent, PostProcessingComponent};
use rusty::core::settings::graphics_options::GraphicsOption;
use rusty::core::settings::GraphicsSettings;
use rusty::render::{OpCounts, RenderView, Renderer};
use rusty::scene::create::{create_entity, create_live_light, Primitive};
use rusty::scene::{Camera, Scene};

use features::{neutral, Feature, FEATURES};

const W: u32 = 64;
const H: u32 = 48;

/// The scene's lights: a sun, and a point light with shadows or without.
#[derive(Clone, Copy)]
struct Lights {
    sun: bool,
    lamp: Option<bool>,
}

const LIT: Lights = Lights {
    sun: true,
    lamp: Some(true),
};

fn scene(volume: PostProcessingComponent, camera: CameraComponent, lights: Lights) -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let cam = scene.add_entity("Camera".into());
    scene.world.set_camera(cam, Some(camera));
    scene.world.set_post_processing(cam, Some(volume));
    if lights.sun {
        let sun = create_live_light(&mut scene, "Sun", Primitive::DirectionalLight);
        scene.world.transform_mut(sun).unwrap().rotation = Quat::from_rotation_x(-1.0);
    }
    if let Some(shadows) = lights.lamp {
        let lamp = create_live_light(&mut scene, "Lamp", Primitive::PointLight);
        scene.world.transform_mut(lamp).unwrap().position = Vec3::new(1.0, 2.0, 1.0);
        scene.world.light_mut(lamp).unwrap().cast_shadows = shadows;
    }
    let floor = create_entity(&mut scene, "Floor", Some(Primitive::Plane));
    scene.world.transform_mut(floor).unwrap().scale = Vec3::splat(4.0);
    let block = create_entity(&mut scene, "Block", Some(Primitive::Box));
    scene.world.transform_mut(block).unwrap().position = Vec3::new(0.0, 0.5, 0.0);
    scene
}

/// What the first frames of a new view count, the first draws included.
fn counted(r: &mut Renderer, scene: &Scene) -> [OpCounts; 4] {
    let mut view = RenderView::offscreen(&r.device, rusty::render::OFFSCREEN_FORMAT, W, H);
    let out = view.color_target_view().unwrap();
    let cam = Camera::new(Vec3::new(0.0, 3.0, 5.0), -90.0, -25.0);
    [(); 4].map(|()| {
        r.render(&mut view, scene, &cam, &out, false);
        let mut ops = r.frame_counters.ops;
        // A pipeline is built once a renderer, whichever view asks first.
        (ops.pipelines_built, ops.submits) = (0, 0);
        ops
    })
}

fn allow(r: &mut Renderer, refused: Option<GraphicsOption>) {
    let mut graphics = GraphicsSettings::default();
    if let Some(option) = refused {
        graphics.options.set(option, false);
    }
    r.apply_graphics(graphics, 1.0);
}

fn holds(r: &mut Renderer, feature: &Feature) {
    let name = feature.name;
    let with = |active: bool| {
        let (mut volume, mut camera) = neutral();
        (feature.needs)(&mut volume);
        (feature.set)(&mut volume, &mut camera, active);
        scene(volume, camera, LIT)
    };
    let (mut volume, camera) = neutral();
    (feature.needs)(&mut volume);
    allow(r, None);
    let on = counted(r, &with(true));
    // What the renderer lets go or makes over some frames after a feature stops is done
    // here, on neither side of the comparison.
    let settling = scene(volume.clone(), camera.clone(), LIT);
    for _ in 0..2 {
        counted(r, &settling);
    }
    let never = counted(r, &scene(volume, camera, LIT));
    let off = counted(r, &with(false));
    assert_eq!(
        off, never,
        "`{name}` switched off is not free: off, then never"
    );
    assert_eq!(
        on != never,
        feature.own_work,
        "`{name}` on, then never: `own_work` says whether its passes or targets show in the \
         counts, or the case above proves nothing.\n{on:?}\n{never:?}"
    );
    if let Some(option) = feature.option {
        allow(r, Some(option));
        let refused = counted(r, &with(true));
        assert_eq!(refused, never, "`{name}` refused by the player is not free");
    }
}

#[test]
fn gpu_an_effect_that_is_off_costs_what_one_that_was_never_there_does() {
    let Some(mut r) = rusty::render::test_gpu::headless_or_skip(W, H) else {
        return;
    };
    for feature in FEATURES {
        holds(&mut r, feature);
    }
}
