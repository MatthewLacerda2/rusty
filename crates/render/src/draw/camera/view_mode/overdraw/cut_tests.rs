//! `"Overdraw"` through a block's cuts and moved UVs: it counts what the forward pass shades.

use super::super::gpu_fixture::{near, RES};
use super::fixture::{empty, layers, read, slab, with_prepass};
use crate::{readback, RenderView, OFFSCREEN_FORMAT};
use glam::Vec3;
use rusty_scene::view_mode::ViewMode;
use rusty_scene::{Camera, Scene};
use rusty_shadergen::recipe::{BlockSel, ParamValue, PassKind, ShaderRecipe};
use rusty_shadergen::{bake_recipe, engine_shader_dir, DEFAULT_OUT_DIR};

/// A baked surface shader and the image it samples, both removed on drop.
struct Baked {
    name: String,
    image: String,
}

impl Baked {
    fn new(tag: &str, block: &str, param: (&str, ParamValue), image: image::RgbaImage) -> Self {
        let name = format!("test_overdraw_{tag}_{}", std::process::id());
        let recipe = ShaderRecipe {
            pass: PassKind::Surface,
            name: name.clone(),
            blocks: vec![BlockSel {
                id: block.into(),
                params: [(param.0.to_string(), param.1)].into_iter().collect(),
            }],
        };
        bake_recipe(&recipe, engine_shader_dir(), DEFAULT_OUT_DIR).expect("bakes");
        let path = rusty_test_support::temp::dir().join(format!("{name}.png"));
        image.save(&path).expect("image written");
        Self {
            name,
            image: path.to_string_lossy().into_owned(),
        }
    }

    fn apply(&self, scene: &mut Scene, id: u32, slot: &str) {
        let key = scene.ensure_material_key(id).unwrap();
        let m = scene.materials.get_mut(&key).unwrap();
        m.shader = Some(self.name.clone());
        m.shader_textures
            .insert(slot.into(), self.image.as_str().into());
    }
}

impl Drop for Baked {
    fn drop(&mut self) {
        for ext in ["wgsl", "params.json", "recipe.json"] {
            let _ = std::fs::remove_file(format!("{DEFAULT_OUT_DIR}/{}.{ext}", self.name));
        }
        let _ = std::fs::remove_file(&self.image);
    }
}

fn frame(r: &mut crate::Renderer, scene: &mut Scene, cam: u32, mode: &str) -> Vec<[u8; 3]> {
    scene
        .cameras
        .view_modes
        .set(Some(cam), ViewMode::parse(mode).unwrap());
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let out = view.color_target_view().unwrap();
    r.render(
        &mut view,
        scene,
        &Camera::new(Vec3::ZERO, -90.0, 0.0),
        &out,
        false,
    );
    let target = view.color_target().unwrap();
    let px = readback::read_texture_rgba8(&r.device, &r.queue, target, RES, RES);
    px.chunks(4).map(|p| [p[0], p[1], p[2]]).collect()
}

fn burnt_hole(primed: bool) {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mask = image::RgbaImage::from_pixel(4, 4, image::Rgba([0, 0, 0, 255]));
    let dissolve = Baked::new(
        "dissolve",
        "dissolve",
        ("amount", ParamValue::Scalar(0.5)),
        mask,
    );
    let (mut scene, cam) = empty();
    slab(&mut scene, "Wall", -4.0, None);
    let front = slab(&mut scene, "Front", -2.0, None);
    dissolve.apply(&mut scene, front, "mask");
    if primed {
        with_prepass(&mut scene, cam);
    }
    r.depth_priming = primed;
    near(
        read(&mut r, &mut scene, cam),
        layers(1),
        "a dissolved hole adds no layer",
    );
    assert_eq!(r.frame_counters.primed_passes, u32::from(primed));
}

#[test]
fn gpu_a_dissolved_hole_adds_no_layer_unprimed() {
    burnt_hole(false);
}

#[test]
fn gpu_a_dissolved_hole_adds_no_layer_primed() {
    burnt_hole(true);
}

#[test]
fn gpu_a_scrolled_cutout_counts_where_it_is_shaded_on_a_primed_camera() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let albedo = image::RgbaImage::from_fn(4, 1, |x, _| {
        image::Rgba([255, 255, 255, if x < 2 { 0 } else { 255 }])
    });
    let speed = ("speed", ParamValue::Vector(vec![-0.5, 0.0]));
    let scroll = Baked::new("scroll", "uv_scroll", speed, albedo);
    let (mut scene, cam) = empty();
    scene.shader_time = 1.0;
    let front = slab(&mut scene, "Front", -8.0, None);
    {
        let key = scene.ensure_material_key(front).unwrap();
        let m = scene.materials.get_mut(&key).unwrap();
        m.base_color_map = Some(scroll.image.as_str().into());
        m.render_mode = rusty_components::RenderMode::Cutout;
        m.alpha_cutoff = 0.5;
        m.shader = Some(scroll.name.clone());
    }
    with_prepass(&mut scene, cam);
    r.depth_priming = true;
    let shaded = frame(&mut r, &mut scene, cam, "Shaded");
    scene.world.transform_mut(front).unwrap().position.z = 100.0;
    let background = frame(&mut r, &mut scene, cam, "Shaded");
    scene.world.transform_mut(front).unwrap().position.z = -8.0;
    let counted = frame(&mut r, &mut scene, cam, "Overdraw");
    assert_eq!(r.frame_counters.primed_passes, 1, "the forward pass primed");
    let drawn: Vec<usize> = (0..shaded.len())
        .filter(|&i| (0..3).any(|k| shaded[i][k].abs_diff(background[i][k]) > 24))
        .collect();
    assert!(drawn.len() > 20, "the cutout shades some pixels");
    for i in drawn {
        near(counted[i], layers(1), &format!("shaded pixel {i}"));
    }
}
