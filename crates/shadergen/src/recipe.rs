use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

rusty_core::named_enum! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum PassKind {
        Surface = "surface",
        Postfx = "postfx",
        Ui = "ui",
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ParamValue {
    Scalar(f32),
    Vector(Vec<f32>),
    Name(String),
}

/// Where a block's `code` is kept among its `params`: no param can be named so.
const CODE: &str = "<code>";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "StoredBlock", into = "StoredBlock")]
pub struct BlockSel {
    pub id: String,
    /// Holds a `custom` block's code too: read it with [`Self::code`].
    pub params: BTreeMap<String, ParamValue>,
}

impl BlockSel {
    pub fn with_code(mut self, code: &str) -> Self {
        (self.params).insert(CODE.to_owned(), ParamValue::Name(code.to_owned()));
        self
    }

    /// The WGSL a `custom` block runs.
    pub fn code(&self) -> Option<&str> {
        match self.params.get(CODE)? {
            ParamValue::Name(code) => Some(code),
            _ => None,
        }
    }

    /// Its params, without its code.
    pub fn block_params(&self) -> impl Iterator<Item = (&String, &ParamValue)> {
        self.params.iter().filter(|(name, _)| *name != CODE)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename = "BlockSel")]
struct StoredBlock {
    id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    code: Option<String>,
    #[serde(default)]
    params: BTreeMap<String, ParamValue>,
}

impl From<StoredBlock> for BlockSel {
    fn from(StoredBlock { id, code, params }: StoredBlock) -> Self {
        let block = Self { id, params };
        match code {
            Some(code) => block.with_code(&code),
            None => block,
        }
    }
}

impl From<BlockSel> for StoredBlock {
    fn from(block: BlockSel) -> Self {
        let code = block.code().map(str::to_owned);
        let BlockSel { id, mut params } = block;
        params.remove(CODE);
        Self { id, code, params }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShaderRecipe {
    pub pass: PassKind,
    pub name: String,
    #[serde(default)]
    pub blocks: Vec<BlockSel>,
}

impl ShaderRecipe {
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pass_tag_is_snake_case() {
        let json = serde_json::to_string(&PassKind::Postfx).unwrap();
        assert_eq!(json, "\"postfx\"");
    }

    #[test]
    fn untagged_param_parses_scalar_or_array() {
        let s: ParamValue = serde_json::from_str("0.5").unwrap();
        assert_eq!(s, ParamValue::Scalar(0.5));
        let v: ParamValue = serde_json::from_str("[1.0, 0.0, 0.0]").unwrap();
        assert_eq!(v, ParamValue::Vector(vec![1.0, 0.0, 0.0]));
    }
}
