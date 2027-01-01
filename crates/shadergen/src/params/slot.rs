use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParamSlot {
    pub block: String,
    pub index: usize,
    pub param: String,
    pub slot: usize,
    pub arity: usize,
    pub default: Vec<f32>,
}

/// The block and param of [`super::ParamLayout::behind`]'s slot.
pub(super) const BEHIND: (&str, &str) = ("engine", "scene_behind");

impl ParamSlot {
    pub(super) fn new(block: &str, index: usize, param: &str, default: Vec<f32>) -> Self {
        Self {
            block: block.to_owned(),
            index,
            param: param.to_owned(),
            slot: 0,
            arity: default.len(),
            default,
        }
    }

    pub(super) fn is_engines(&self) -> bool {
        BEHIND == (&self.block, &self.param)
    }
}

/// How a module reads `slot`.
pub(crate) fn field(slot: &ParamSlot) -> String {
    let swizzle = ["", ".x", ".xy", ".xyz", ""][slot.arity];
    format!("shader_params.v[{}]{swizzle}", slot.slot)
}
