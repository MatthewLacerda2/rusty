//! A game's own WGSL function in the surface chain, trusted no more than its Lua: whatever it holds
//! ends in a refusal or a drawn frame.

mod check;
mod limits;
mod scan;
mod scope;
mod source;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::assemble::Instance;
use crate::params::{field, ParamLayout};
use crate::recipe::{BlockSel, ParamValue};
use crate::textures::Slot;
pub use check::check;
use source::{Source, ENTRY};

pub const ID: &str = "custom";
const SCENE_BEHIND: &str = "scene_behind";
const LIVE: &str = "srf_custom_";
const BAKED: &str = "baked_custom_";

pub const IMPORT: &str = "#import forward::bindings::{s_opaque, t_opaque}\n";

/// The blocks hold a colour as its blend state takes it; an author, as straight colour and opacity.
const STATE: &str = "var<private> custom_alpha: f32;
var<private> custom_brdf: vec3<f32>;
var<private> custom_pixel: vec2<f32>;
fn custom_start(alpha: f32, env_brdf: vec3<f32>) {
    custom_alpha = alpha;
    custom_brdf = env_brdf;
}
fn custom_in(lit: vec3<f32>) -> vec4<f32> {
    let shown = transparent::straight(lit, custom_alpha, custom_brdf);
    return vec4<f32>(shown.rgb, transparent::opacity_of(custom_alpha, custom_brdf));
}
fn custom_out(color: vec4<f32>) -> vec3<f32> {
    let c = transparent::finite_hdr(color);
    custom_start(saturate(c.a), vec3<f32>(0.0));
    let m = material();
    let premultiplied = m.premultiply_diffuse == 1u || m.blend_mode == 1u;
    return select(c.rgb, c.rgb * custom_alpha, premultiplied);
}
";

/// `shader.wgsl`'s unlit return, character for character: only a `custom` runs there.
const UNLIT_RETURN: &str =
    "return vec4<f32>(transparent::fogged(base_color.rgb, in.world_position), base_color.a);";

fn is(instance: &Instance) -> bool {
    instance.0.id == ID
}

pub fn any(instances: &[Instance]) -> bool {
    instances.iter().any(is)
}

fn lanes(sel: &BlockSel) -> Result<BTreeMap<&str, usize>, String> {
    let lanes = sel.block_params().map(|(name, value)| {
        let (lanes, finite) = match value {
            ParamValue::Scalar(v) => (1, v.is_finite()),
            ParamValue::Vector(v) if (2..=4).contains(&v.len()) => {
                (v.len(), v.iter().all(|v| v.is_finite()))
            }
            _ => return Err(format!("param {name:?} is a number or an array of 2 to 4")),
        };
        match finite {
            true => Ok((name.as_str(), lanes)),
            false => Err(format!("param {name:?} is not a finite number")),
        }
    });
    lanes.collect()
}

fn parse(sel: &BlockSel, index: usize) -> Result<Source, String> {
    let named = |why: String| format!("block {ID:?} (blocks[{index}]): {why}");
    let code = sel
        .code()
        .ok_or_else(|| named("it needs `code`, the WGSL it runs".to_owned()))?;
    let lanes = lanes(sel).map_err(named)?;
    Source::parse(code, &lanes).map_err(|f| check::refusal(index, &f))
}

pub fn check_block(sel: &BlockSel, index: usize) -> Result<(), String> {
    parse(sel, index).map(|_| ())
}

fn sources(instances: &[Instance]) -> Vec<(usize, Source)> {
    let customs = instances.iter().enumerate().filter(|(_, i)| is(i));
    customs
        .filter_map(|(at, (_, sel))| Some((at, parse(sel, at).ok()?)))
        .collect()
}

pub fn samples(instances: &[Instance], slot: &Slot) -> bool {
    let names = [format!("t_{}", slot.name), format!("s_{}", slot.name)];
    let sources = sources(instances);
    sources
        .iter()
        .any(|(_, s)| names.iter().any(|n| s.names(n)))
}

pub fn shows_behind(instances: &[Instance]) -> bool {
    sources(instances)
        .iter()
        .any(|(_, s)| s.names(SCENE_BEHIND))
}

fn prefix(index: usize, baked: bool) -> String {
    let look = if baked { BAKED } else { "custom_" };
    format!("{look}{index}_")
}

/// The author's code follows on the [`WRAPPER`]th line after it.
fn opening(index: usize, baked: bool) -> String {
    let look = if baked { BAKED } else { LIVE };
    format!("fn {look}{index}(lit: vec3<f32>, in: VertexOutput) -> vec3<f32> {{\n")
}

const WRAPPER: usize = 4;

fn behind(flag: usize) -> String {
    format!(
        "fn custom_behind(offset: vec2<f32>) -> vec3<f32> {{
    if (shader_params.v[{flag}].x == 0.0) {{
        return vec3<f32>(0.0);
    }}
    let at = custom_pixel / vec2<f32>(textureDimensions(t_opaque)) + offset;
    return textureSampleLevel(t_opaque, s_opaque, saturate(at), 0.0).rgb;
}}
fn custom_no_behind(offset: vec2<f32>) -> vec3<f32> {{
    return vec3<f32>(0.0);
}}
"
    )
}

/// A bake binds no opaque copy, so a block that reads it is written twice.
pub fn emit(out: &mut String, instances: &[Instance], layout: &ParamLayout, base: &str) {
    if !any(instances) {
        return;
    }
    out.push_str(STATE);
    let imports = base.lines().filter(|line| line.starts_with("#import"));
    let words = imports.flat_map(|line| line.split(|c: char| !c.is_alphanumeric() && c != '_'));
    let imported: BTreeSet<&str> = words.collect();
    if let Some(flag) = layout.behind() {
        out.push_str(&behind(flag.slot));
    }
    for (index, source) in sources(instances) {
        // `Baked::animated` looks for it as the engine writes it.
        if source.reads_field("time") {
            out.push_str("// Reads camera.time.\n");
        }
        let args = source.args.iter().filter_map(|name| {
            let slot = layout.slot_of(index, name)?;
            Some(format!(", {}", field(slot)))
        });
        let args: String = args.collect();
        for baked in [false, true] {
            if baked && layout.behind().is_none() {
                continue;
            }
            let prefix = prefix(index, baked);
            let behind = if baked {
                "custom_no_behind"
            } else {
                "custom_behind"
            };
            let _ = write!(
                out,
                "{}    custom_pixel = in.clip_position.xy;
    return custom_out({prefix}{ENTRY}(custom_in(lit), in{args}));
}}
{}
",
                opening(index, baked),
                source.renamed(&prefix, behind, &imported),
            );
        }
    }
}

pub fn baked_look(look: String, layout: &ParamLayout) -> String {
    match layout.behind() {
        Some(_) => look.replace(LIVE, BAKED),
        None => look,
    }
}

pub fn folded(instances: &[Instance], color: String, ret: &str) -> (String, String, String) {
    if !any(instances) {
        return (String::new(), color, ret.to_owned());
    }
    let lines = format!(
        "custom_start(base_color.a, env_brdf);\n        let customized = {color};\n        "
    );
    (lines, "customized".to_owned(), opacity(ret))
}

pub fn opacity(text: &str) -> String {
    let text = text.replace("base_color.a", "custom_alpha");
    text.replace("env_brdf", "custom_brdf")
}

pub fn unlit(body: &str, instances: &[Instance]) -> Result<String, String> {
    if !any(instances) {
        return Ok(body.to_owned());
    }
    if !body.contains(UNLIT_RETURN) {
        return Err("surface base shader is missing the expected unlit return".into());
    }
    let customs = instances.iter().enumerate().filter(|(_, i)| is(i));
    let look = customs.fold("base_color.rgb".to_owned(), |color, (index, _)| {
        format!("{LIVE}{index}({color}, in)")
    });
    let shaded = format!(
        "projection_normal = normalize(in.world_normal);
        var in = in;
        in.world_normal = geometric;
        custom_start(base_color.a, vec3<f32>(0.0));
        let customized = {look};
        return vec4<f32>(transparent::fogged(customized, in.world_position), custom_alpha);"
    );
    let block = format!("{{\n        {shaded}\n        }}");
    Ok(body.replacen(UNLIT_RETURN, &block, 1))
}

#[cfg(test)]
pub(crate) mod tests;
