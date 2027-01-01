use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

mod slot;

use super::blocks::{find, Block};
use super::custom;
use super::recipe::{BlockSel, ParamValue, PassKind};
use super::{engine_shader_dir, DEFAULT_OUT_DIR};
pub(crate) use slot::field;
pub use slot::ParamSlot;
use slot::BEHIND;

/// One `vec4` per slot. The three WGSL declarations below spell 16 literally: change
/// them together.
pub const PARAM_SLOTS: usize = 16;

/// The material group's binding of the param uniform, after the main maps and albedo's
/// sampler; the detail map sits at 15, below the samplers.
pub const PARAM_BINDING: u32 = 6;

/// The block that leans a plant, and the param saying how far.
const LEANS: (&str, &str) = ("plant_sway", "strength");

pub(crate) const DISSOLVES: (&str, &str) = ("dissolve", "amount");

pub type PackedParams = [[f32; 4]; PARAM_SLOTS];

pub fn uniform_decl() -> String {
    format!(
        "struct ShaderParams {{\n    v: array<vec4<f32>, 16>,\n}};\n\
         @group({}) @binding({PARAM_BINDING}) var<uniform> shader_params: ShaderParams;\n",
        super::groups::MATERIAL
    )
}

/// Mirrors render's `UiShadeUniform`, one per graphic at a dynamic offset.
pub const UI_UNIFORM_DECL: &str = "struct UiShade {\n    origin_x: vec4<f32>,\n    axis_y_size: vec4<f32>,\n    time: vec4<f32>,\n    v: array<vec4<f32>, 16>,\n};\n@group(3) @binding(0) var<uniform> shader_params: UiShade;\n";

pub const POSTFX_UNIFORM_DECL: &str = "struct ShaderParams {\n    v: array<vec4<f32>, 16>,\n};\n@group(1) @binding(0) var<uniform> shader_params: ShaderParams;\n";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParamLayout {
    pub params: Vec<ParamSlot>,
}

impl ParamLayout {
    pub fn from_instances(
        pass: PassKind,
        instances: &[(&'static Block, &BlockSel)],
    ) -> Result<Self, String> {
        let mut params: Vec<ParamSlot> = Vec::new();
        let mut push = |slot: ParamSlot| {
            if params.len() == PARAM_SLOTS {
                let pass = pass.name();
                return Err(format!(
                    "more than {PARAM_SLOTS} runtime params in one {pass} shader \
                     (one that reads `scene_behind` keeps a slot for it)"
                ));
            }
            let slot = ParamSlot {
                slot: params.len(),
                ..slot
            };
            params.push(slot);
            Ok(())
        };
        for (index, (block, sel)) in instances.iter().enumerate() {
            if block.id == custom::ID {
                for (param, value) in sel.block_params() {
                    let default = match value {
                        ParamValue::Vector(v) => v.clone(),
                        ParamValue::Scalar(s) => vec![*s],
                        ParamValue::Name(_) => continue,
                    };
                    push(ParamSlot::new(block.id, index, param, default))?;
                }
            }
            for p in block.params.iter().filter(|p| p.runtime) {
                let default = match sel.params.get(p.name) {
                    Some(ParamValue::Vector(v)) => v.clone(),
                    Some(ParamValue::Scalar(s)) => vec![*s; p.arity],
                    Some(ParamValue::Name(_)) | None => p.defaults(),
                };
                push(ParamSlot::new(block.id, index, p.name, default))?;
            }
        }
        if custom::shows_behind(instances) {
            push(ParamSlot::new(BEHIND.0, 0, BEHIND.1, vec![0.0]))?;
        }
        Ok(Self { params })
    }

    /// Set on what reads the opaque copy.
    pub fn behind(&self) -> Option<&ParamSlot> {
        self.params.iter().find(|s| s.is_engines())
    }

    fn settable(&self) -> impl Iterator<Item = &ParamSlot> {
        self.params.iter().filter(|s| !s.is_engines())
    }

    pub fn slot_of(&self, index: usize, param: &str) -> Option<&ParamSlot> {
        self.params
            .iter()
            .find(|s| s.index == index && s.param == param)
    }

    pub fn name(&self, s: &ParamSlot) -> String {
        if self.instances_of(&s.block).len() == 1 {
            format!("{}.{}", s.block, s.param)
        } else {
            format!("{}.{}.{}", s.block, s.index, s.param)
        }
    }

    pub fn names(&self) -> Vec<String> {
        self.settable().map(|s| self.name(s)).collect()
    }

    fn instances_of(&self, block: &str) -> Vec<usize> {
        let mut ix: Vec<usize> = self
            .params
            .iter()
            .filter(|s| s.block == block)
            .map(|s| s.index)
            .collect();
        ix.dedup();
        ix
    }

    pub fn resolve(&self, name: &str) -> Result<&ParamSlot, String> {
        let parts: Vec<&str> = name.split('.').collect();
        let (block, index, param) = match parts[..] {
            [b, p] => (b, None, p),
            [b, i, p] => (
                b,
                Some(i.parse::<usize>().map_err(|_| self.unknown(name))?),
                p,
            ),
            _ => return Err(self.unknown(name)),
        };
        if index.is_none() && self.instances_of(block).len() > 1 {
            return Err(format!(
                "shader param {name:?} is ambiguous: {block} appears more than once; use one of {}",
                self.names().join(", ")
            ));
        }
        self.settable()
            .find(|s| s.block == block && s.param == param && index.is_none_or(|i| s.index == i))
            .ok_or_else(|| self.unknown(name))
    }

    fn unknown(&self, name: &str) -> String {
        unknown_param(name, &self.names())
    }

    pub fn coerce(&self, s: &ParamSlot, value: Vec<f32>) -> Result<Vec<f32>, String> {
        match value.len() {
            1 => Ok(vec![value[0]; s.arity]),
            n if n == s.arity => Ok(value),
            n => Err(format!(
                "shader param {:?} takes {} number(s) (or one to broadcast), got {n}",
                self.name(s),
                s.arity
            )),
        }
    }

    pub fn pack(&self, values: &BTreeMap<String, Vec<f32>>) -> PackedParams {
        let mut out = [[0.0; 4]; PARAM_SLOTS];
        for s in &self.params {
            out[s.slot][..s.arity].copy_from_slice(&s.default[..s.arity]);
        }
        for (name, v) in values {
            if let Some(s) = self.resolve(name).ok().filter(|s| v.len() == s.arity) {
                out[s.slot][..s.arity].copy_from_slice(v);
            }
        }
        out
    }

    pub fn pack_drawn(
        &self,
        values: &BTreeMap<String, Vec<f32>>,
        transparent: bool,
    ) -> PackedParams {
        let mut out = self.pack(values);
        if let Some(flag) = self.behind() {
            out[flag.slot][0] = f32::from(u8::from(transparent));
        }
        out
    }

    /// How far to the side a vertex may lean per metre it stands above its object's origin;
    /// `None` when no block leans it.
    pub fn lean(&self, values: &BTreeMap<String, Vec<f32>>) -> Option<f32> {
        let strengths = self.params.iter().filter(|s| LEANS == (&s.block, &s.param));
        let mut strengths = strengths.peekable();
        strengths.peek()?;
        let packed = self.pack(values);
        Some(strengths.map(|s| packed[s.slot][0].abs()).sum())
    }

    pub fn dissolved(&self, packed: &PackedParams) -> Option<f32> {
        let mut amounts = self.params.iter();
        let amount = amounts.find(|s| DISSOLVES == (&s.block, &s.param))?;
        Some(packed[amount.slot][0])
    }

    pub fn read_beside(wgsl: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(sidecar_path(wgsl)) {
            Ok(json) => serde_json::from_str(&json)
                .map_err(|e| format!("{}: {e}", sidecar_path(wgsl).display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.to_string()),
        }
    }
}

pub(crate) fn unknown_param(name: &str, names: &[String]) -> String {
    let block = name.split('.').next().unwrap_or_default();
    let baked = PassKind::ALL
        .into_iter()
        .filter_map(|pass| find(pass, block))
        .flat_map(|b| b.params)
        .any(|p| !p.runtime && name.ends_with(&format!(".{}", p.name)));
    let what = if baked {
        "is baked, not a runtime param"
    } else {
        "is not a runtime param of this shader"
    };
    let list = if names.is_empty() {
        "(none)".to_owned()
    } else {
        names.join(", ")
    };
    format!("shader param {name:?} {what}; runtime params: {list}")
}

pub fn is_shader_file(path: &str) -> bool {
    path.ends_with(".wgsl") || path.ends_with(".params.json")
}

pub fn sidecar_path(wgsl: &Path) -> PathBuf {
    wgsl.with_extension("params.json")
}

pub fn resolve_module(dirs: &[&str], name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.contains(['/', '\\']) || name.contains("..") {
        return None;
    }
    dirs.iter()
        .map(|dir| PathBuf::from(dir).join(format!("{name}.wgsl")))
        .find(|p| p.is_file())
}

pub fn load(name: &str) -> Result<ParamLayout, String> {
    // The list, in order, render's `SurfaceShaders::new` and `uidraw::custom::source` search.
    let dirs = [DEFAULT_OUT_DIR, engine_shader_dir()];
    let path = resolve_module(&dirs, name)
        .ok_or_else(|| format!("no shader named {name:?} (bake it with Shader.Bake)"))?;
    ParamLayout::read_beside(&path)
}
