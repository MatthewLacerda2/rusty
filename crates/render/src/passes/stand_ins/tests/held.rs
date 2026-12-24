//! What a fading ghost draws with stays on the GPU for the fade, and goes once it is over.

use super::fade::{arrive, face, leave, town};
use super::*;
use rusty_asset::MapRef;
use rusty_shadergen::recipe::{BlockSel, ParamValue, PassKind, ShaderRecipe};
use rusty_shadergen::{bake_recipe, engine_shader_dir, DEFAULT_OUT_DIR};

/// A baked surface shader with a parameter, at rest: only such a material gives an entity
/// that overrides it a group of its own. Its files go with it.
struct Still(String);

impl Still {
    fn bake() -> Self {
        let name = format!("test_stand_in_still_{}", std::process::id());
        let amplitude = [("amplitude".to_string(), ParamValue::Scalar(0.0))];
        let recipe = ShaderRecipe {
            pass: PassKind::Surface,
            name: name.clone(),
            blocks: vec![BlockSel {
                id: "vertex_waves".into(),
                params: amplitude.into_iter().collect(),
            }],
        };
        bake_recipe(&recipe, engine_shader_dir(), DEFAULT_OUT_DIR).expect("bakes");
        Self(name)
    }
}

impl Drop for Still {
    fn drop(&mut self) {
        for ext in ["wgsl", "params.json", "recipe.json"] {
            let _ = std::fs::remove_file(format!("{DEFAULT_OUT_DIR}/{}.{ext}", self.0));
        }
    }
}

fn painted(name: &str) -> String {
    let dir = rusty_test_support::temp::dir().join("rusty_3070");
    std::fs::create_dir_all(&dir).expect("a folder");
    let path = dir.join(name);
    let white = image::RgbaImage::from_pixel(4, 4, image::Rgba([255; 4]));
    white.save(&path).expect("saved");
    path.to_string_lossy().into_owned()
}

/// A map only the piece uses, and a parameter block of the box's own.
fn leaving_box(r: &mut Renderer, map: &str, shader: Option<&Still>) -> (Town, u32) {
    let mut town = town();
    let blue = town.scene.materials.get_mut("blue").expect("made");
    blue.base_color_map = Some(MapRef::from(map));
    blue.shader = shader.map(|s| s.0.clone());
    face(r, &mut town, 1.0);
    let handle = arrive(&mut town);
    let id = town.scene.world.ids_with_mesh()[0];
    let overrides = &mut town.scene.shader_overrides;
    overrides.set(id, "amplitude".into(), vec![0.0]);
    face(r, &mut town, 1.25);
    face(r, &mut town, 1.8);
    (town, handle)
}

#[test]
fn gpu_a_ghost_keeps_its_own_maps_and_parameters() {
    let Some(mut r) = renderer() else { return };
    let map = painted("only.png");
    let shader = Still::bake();
    let (mut town, handle) = leaving_box(&mut r, &map, Some(&shader));
    leave(&mut town, handle);
    face(&mut r, &mut town, 1.9);
    let (half, _) = face(&mut r, &mut town, 2.15);
    assert!((25..=75).contains(&half), "still fading: {half}");
    assert!(r.gpu_textures.contains_key(map.as_str()), "kept");
    face(&mut r, &mut town, 2.5);
    face(&mut r, &mut town, 2.55);
    assert!(!r.gpu_textures.contains_key(map.as_str()), "and let go");
}

#[test]
fn gpu_a_texture_rewritten_mid_fade_ends_it() {
    let Some(mut r) = renderer() else { return };
    let map = painted("rewritten.png");
    let (mut town, handle) = leaving_box(&mut r, &map, None);
    let empty = r.retained.objects.live() - 1;
    leave(&mut town, handle);
    face(&mut r, &mut town, 1.9);
    r.invalidate_textures(std::slice::from_ref(&map));
    assert_eq!(face(&mut r, &mut town, 2.0), (0, 1), "popped");
    assert_eq!(r.retained.objects.live(), empty);
}

#[test]
fn gpu_a_faded_piece_leaves_no_mesh_behind() {
    let Some(mut r) = renderer() else { return };
    let mut town = town();
    face(&mut r, &mut town, 1.0);
    let before = r.gpu_meshes.len();
    let handle = arrive(&mut town);
    face(&mut r, &mut town, 1.25);
    face(&mut r, &mut town, 1.8);
    assert_eq!(r.gpu_meshes.len(), before + 1);
    leave(&mut town, handle);
    face(&mut r, &mut town, 1.9);
    assert_eq!(r.gpu_meshes.len(), before + 1, "the ghost's");
    face(&mut r, &mut town, 2.5);
    assert_eq!(r.gpu_meshes.len(), before, "gone with its fade");
}
