use super::wood::Wood;
use rusty_shadergen::recipe::{BlockSel, PassKind, ShaderRecipe};
use rusty_shadergen::{bake_recipe, engine_shader_dir, DEFAULT_OUT_DIR};

/// A shader of one block, its files gone with it.
pub(super) struct Look(String);

impl Look {
    pub(super) fn bake(block: &str) -> Self {
        let name = format!("test_kept_{block}_{}", std::process::id());
        let recipe = ShaderRecipe {
            pass: PassKind::Surface,
            name: name.clone(),
            blocks: vec![BlockSel {
                id: block.into(),
                params: Default::default(),
            }],
        };
        bake_recipe(&recipe, engine_shader_dir(), DEFAULT_OUT_DIR).expect("bakes");
        Self(name)
    }
}

impl Drop for Look {
    fn drop(&mut self) {
        for ext in ["wgsl", "params.json", "recipe.json"] {
            let _ = std::fs::remove_file(format!("{DEFAULT_OUT_DIR}/{}.{ext}", self.0));
        }
    }
}

impl Wood {
    pub(super) fn wear(&mut self, material: &str, look: &Look) {
        let asset = self.scene.materials.get_mut(material).unwrap();
        asset.shader = Some(look.0.clone());
    }
}
