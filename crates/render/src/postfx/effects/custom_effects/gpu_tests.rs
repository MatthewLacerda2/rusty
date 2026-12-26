use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_scene::create::{create_entity, default_post_processing};
use rusty_scene::{Camera, Scene};
use rusty_shadergen::recipe::{BlockSel, ParamValue, PassKind, ShaderRecipe};
use rusty_shadergen::{bake_recipe, engine_shader_dir, DEFAULT_OUT_DIR};

const RES: u32 = 16;

struct Baked(&'static str);

impl Drop for Baked {
    fn drop(&mut self) {
        for ext in ["wgsl", "params.json", "recipe.json"] {
            let _ = std::fs::remove_file(format!("{DEFAULT_OUT_DIR}/{}.{ext}", self.0));
        }
    }
}

fn bake_green(name: &'static str) -> Baked {
    let green = ParamValue::Vector(vec![0.0, 1.0, 0.0]);
    let recipe = ShaderRecipe {
        pass: PassKind::Postfx,
        name: name.into(),
        blocks: vec![BlockSel {
            id: "tint".into(),
            params: [("color".to_owned(), green)].into(),
        }],
    };
    bake_recipe(&recipe, engine_shader_dir(), DEFAULT_OUT_DIR).expect("bakes");
    Baked(name)
}

/// A grey sky, its volume running `effects`.
fn sky(effects: &[&str]) -> (Scene, u32) {
    let mut scene = Scene::new();
    let volume = create_entity(&mut scene, "Volume", None);
    let post = Some(default_post_processing());
    scene.world.set_post_processing(volume, post);
    let camera = Some(rusty_components::CameraComponent::default());
    scene.world.set_camera(volume, camera);
    list(&mut scene, volume, effects);
    (scene, volume)
}

fn list(scene: &mut Scene, volume: u32, effects: &[&str]) {
    let mut post = scene.world.post_processing_mut(volume).unwrap();
    post.custom_effects.names = effects.iter().map(|&s| s.to_owned()).collect();
}

fn pixel(r: &mut Renderer, view: &mut RenderView, scene: &Scene) -> [u8; 3] {
    let out = view.color_target_view().unwrap();
    let camera = Camera::new(glam::Vec3::ZERO, -90.0, 20.0);
    r.render(view, scene, &camera, &out, false);
    let target = view.color_target().unwrap();
    let px = crate::readback::read_texture_rgba8(&r.device, &r.queue, target, RES, RES);
    [px[0], px[1], px[2]]
}

#[test]
fn gpu_the_chains_targets_are_made_by_a_scenes_first_effect_and_leave_with_the_scene() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let _green = bake_green("t3109_green");
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let made = |view: &RenderView| {
        let targets = view.post_fx.custom.targets.as_ref();
        targets.map(|t| t.history.view.clone())
    };
    let (mut scene, volume) = sky(&["t3109_missing"]);
    let plain = pixel(&mut r, &mut view, &scene);
    assert!(plain[0] > 20 && plain[2] > 20, "a sky to tint: {plain:?}");
    assert!(made(&view).is_none(), "a missing effect runs nothing");

    list(&mut scene, volume, &["t3109_green"]);
    let first = pixel(&mut r, &mut view, &scene);
    assert!(first[0] < 4 && first[1] > 20 && first[2] < 4, "{first:?}");
    let targets = made(&view);
    assert!(targets.is_some());

    list(&mut scene, volume, &[]);
    assert_eq!(pixel(&mut r, &mut view, &scene), plain);
    assert!(
        made(&view) == targets,
        "a hurt flash never makes them twice"
    );

    let (next, _) = sky(&[]);
    assert_eq!(pixel(&mut r, &mut view, &next), plain);
    assert!(made(&view).is_none(), "the next scene has no effect");
}
