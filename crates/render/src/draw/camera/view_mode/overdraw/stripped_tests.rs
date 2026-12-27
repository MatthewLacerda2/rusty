//! A surface module baked without `fs_overdraw` still draws, and is counted as the standard.

use super::super::gpu_fixture::{near, shot, RES};
use super::fixture::{empty, layers, read, slab};
use crate::gpu::pipelines::surface::STANDARD;
use rusty_shadergen::recipe::{BlockSel, PassKind, ShaderRecipe};
use rusty_shadergen::{bake_recipe, engine_shader_dir, DEFAULT_OUT_DIR};

struct Baked(String);

impl Drop for Baked {
    fn drop(&mut self) {
        for ext in ["wgsl", "params.json", "recipe.json"] {
            let _ = std::fs::remove_file(format!("{DEFAULT_OUT_DIR}/{}.{ext}", self.0));
        }
    }
}

/// A baked module with its `fs_overdraw` entry cut out, as one made before the mode is.
fn stripped() -> Baked {
    let name = format!("test_overdraw_stripped_{}", std::process::id());
    let recipe = ShaderRecipe {
        pass: PassKind::Surface,
        name: name.clone(),
        blocks: vec![BlockSel {
            id: "vertex_waves".into(),
            params: Default::default(),
        }],
    };
    bake_recipe(&recipe, engine_shader_dir(), DEFAULT_OUT_DIR).expect("bakes");
    let path = format!("{DEFAULT_OUT_DIR}/{name}.wgsl");
    let text = std::fs::read_to_string(&path).unwrap();
    let at = text.find("fn fs_overdraw").expect("the entry is baked");
    let start = text[..at].rfind("@fragment").expect("its attribute");
    // `fs_overdraw` is one line: cut to the end of that line, never past it.
    let end = at + text[at..].find('\n').expect("its line ends") + 1;
    let cut = format!("{}{}", &text[..start], &text[end..]);
    assert!(
        cut.contains("fn vs_shadow") && !cut.contains("fs_overdraw"),
        "the cut takes only fs_overdraw"
    );
    std::fs::write(&path, cut).unwrap();
    Baked(name)
}

#[test]
fn gpu_a_module_without_the_count_entry_is_counted_as_the_standard() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    // The standard's vertices do not wave, so they miss a depth the module's own prepass laid.
    r.depth_priming = false;
    let old = stripped();
    let (mut scene, cam) = empty();
    let wall = slab(&mut scene, "Wall", -3.0, None);
    let key = scene.ensure_material_key(wall).unwrap();
    scene.materials.get_mut(&key).unwrap().shader = Some(old.0.clone());
    shot(&mut r, &mut scene, Some(cam), "Shaded");
    let id = r.surface_shaders.pipeline_id(&r.device, Some(&old.0));
    assert_ne!(id, STANDARD, "the module without the entry is accepted");
    assert_eq!(
        r.surface_shaders.overdraw_counted(id),
        Some(false),
        "its count is None: the standard counting set"
    );
    r.warm_pipelines(true);
    near(
        read(&mut r, &mut scene, cam),
        layers(1),
        "one layer, no panic",
    );
}
