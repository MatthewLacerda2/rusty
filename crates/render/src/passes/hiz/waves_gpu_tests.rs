use glam::Vec3;
use rusty_core::settings::quality::GpuOcclusionCulling;

use super::gpu_tests::{drawn, offscreen, shot, H, W};
use crate::RenderCounters;
use rusty_lighting::occlusion::test_level::block;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::rules::mesh::set_subdivisions;
use rusty_scene::{Camera, Scene};
use rusty_shadergen::recipe::{BlockSel, ParamValue, PassKind, ShaderRecipe};
use rusty_shadergen::{bake_recipe, engine_shader_dir, DEFAULT_OUT_DIR};

pub(super) struct Baked(pub(super) String);

pub(super) fn waves(tag: &str) -> Baked {
    let name = format!("test_hiz_{tag}_{}", std::process::id());
    let params = [("amplitude".to_string(), ParamValue::Scalar(6.0))];
    let recipe = ShaderRecipe {
        pass: PassKind::Surface,
        name: name.clone(),
        blocks: vec![BlockSel {
            id: "vertex_waves".into(),
            params: params.into_iter().collect(),
        }],
    };
    bake_recipe(&recipe, engine_shader_dir(), DEFAULT_OUT_DIR).expect("bakes");
    Baked(name)
}

impl Drop for Baked {
    fn drop(&mut self) {
        for ext in ["wgsl", "params.json", "recipe.json"] {
            let _ = std::fs::remove_file(format!("{DEFAULT_OUT_DIR}/{}.{ext}", self.0));
        }
    }
}

fn pool(water: Option<&str>) -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let rim = (Vec3::new(-8.0, -2.0, -0.2), Vec3::new(8.0, 2.0, 0.2));
    block(&mut scene, "Rim", rim.0, rim.1);
    if let Some(shader) = water {
        let id = create_entity(&mut scene, "Water", Some(Primitive::Plane));
        set_subdivisions(&mut scene.world.mesh_mut(id).unwrap(), 32).unwrap();
        let mut t = scene.world.transform_mut(id).unwrap();
        (t.position, t.scale) = (Vec3::new(0.0, 0.0, -4.0), Vec3::new(0.2, 1.0, 0.2));
        drop(t);
        let key = scene.ensure_material_key(id).unwrap();
        scene.materials.get_mut(&key).unwrap().shader =
            (!shader.is_empty()).then(|| shader.to_string());
    }
    scene
}

#[test]
fn gpu_a_waved_plane_behind_a_rim_still_draws_its_crests() {
    let baked = waves("waves");
    let name = baked.0.clone();
    let Some(mut r) = crate::test_gpu::culling::culling_or_skip(W, H) else {
        return;
    };
    let cam = Camera::new(Vec3::new(0.0, 0.5, 6.0), -90.0, 0.0);
    let (water, dry) = (pool(Some(&name)), pool(None));
    let mut view = offscreen(&r);
    let (empty, _) = shot(&mut r, &mut view, &dry, &cam);
    let (mut on, mut on_counts) = (Vec::new(), RenderCounters::default());
    for _ in 0..3 {
        (on, on_counts) = shot(&mut r, &mut view, &water, &cam);
    }
    let on_drawn = drawn(&r, &view);
    assert!(on != empty, "the crests show over the rim");
    let flat = pool(Some(""));
    for _ in 0..2 {
        shot(&mut r, &mut view, &flat, &cam);
    }
    assert_eq!(drawn(&r, &view).iter().sum::<u32>(), 1, "the rim alone");
    r.quality.gpu_occlusion_culling = GpuOcclusionCulling::Off;
    let mut fresh = offscreen(&r);
    let (off, off_counts) = shot(&mut r, &mut fresh, &water, &cam);
    let state = || mismatch(&[&empty, &on, &off], &on_drawn, [&on_counts, &off_counts]);
    assert!(
        on == off,
        "Hi-Z hid the waved surface's crests: {}",
        state()
    );
}

fn mismatch(px: &[&Vec<u8>; 3], drawn: &[u32], counts: [&RenderCounters; 2]) -> String {
    let [empty, on, off] = px;
    fn pixel(v: &[u8], i: usize) -> &[u8] {
        &v[i * 4..i * 4 + 4]
    }
    let (mut hidden, mut extra, mut other) = (0, 0, 0);
    let (mut lo, mut hi) = ((W, H), (0, 0));
    for i in (0..(W * H) as usize).filter(|&i| pixel(on, i) != pixel(off, i)) {
        let (x, y) = (i as u32 % W, i as u32 / W);
        (lo, hi) = ((lo.0.min(x), lo.1.min(y)), (hi.0.max(x), hi.1.max(y)));
        match (
            pixel(on, i) == pixel(empty, i),
            pixel(off, i) == pixel(empty, i),
        ) {
            (true, false) => hidden += 1,
            (false, true) => extra += 1,
            _ => other += 1,
        }
    }
    let row = |c: &RenderCounters| {
        let (t, h, ct, cc) = (
            c.hiz_tested,
            c.hiz_culled,
            c.cluster_tested,
            c.cluster_culled,
        );
        format!(
            "hiz {h}/{t} culled, clusters {cc}/{ct} culled, {} draw calls",
            c.draw_calls
        )
    };
    format!(
        "{} px differ in {lo:?}..={hi:?}: {hidden} the plane's in `off` only (hidden by the \
         cull), {extra} the plane's in `on` only, {other} neither (not the cull); `on` drew \
         {drawn:?} per batch, {}; `off` {}",
        hidden + extra + other,
        row(counts[0]),
        row(counts[1]),
    )
}
