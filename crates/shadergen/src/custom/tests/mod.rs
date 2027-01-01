mod bakes;
mod limits;
mod refusals;
mod scopes;
mod signature;

use crate::assemble::assemble_with_params;
use crate::bake::base_source;
use crate::engine_shader_dir;
use crate::params::ParamLayout;
use crate::recipe::{BlockSel, ParamValue, PassKind, ShaderRecipe};
use crate::validate::validate_recipe;

const PLAIN: &str = "fn custom(c: vec4<f32>, in: VertexOutput) -> vec4<f32> { return c; }";

/// A catalogued block as a recipe may name it: `custom` with a function to run.
pub(crate) fn runnable(id: &str) -> BlockSel {
    let params = Default::default();
    let block = BlockSel {
        id: id.into(),
        params,
    };
    match id {
        super::ID => block.with_code(PLAIN),
        _ => block,
    }
}

pub(super) fn custom(code: &str, params: &[(&str, ParamValue)]) -> BlockSel {
    let params = params.iter().map(|(k, v)| (k.to_string(), v.clone()));
    let block = BlockSel {
        id: super::ID.into(),
        params: params.collect(),
    };
    block.with_code(code)
}

pub(super) fn recipe(blocks: Vec<BlockSel>) -> ShaderRecipe {
    ShaderRecipe {
        pass: PassKind::Surface,
        name: "own".into(),
        blocks,
    }
}

pub(super) fn module(recipe: &ShaderRecipe) -> Result<(String, ParamLayout), String> {
    let base = base_source(PassKind::Surface, engine_shader_dir()).unwrap();
    let (module, layout) = assemble_with_params(recipe, &base)?;
    validate_recipe(engine_shader_dir(), recipe, &module)?;
    Ok((module, layout))
}
