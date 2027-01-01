//! The entry a `Dissolve` emitter's births are drawn with: the forward shading with the cut
//! left open, kept only where the mask was cut since the last frame.

use super::emit::{args, cuts, Instance};
use super::uv::moved_in;
use crate::custom;
use crate::params::{ParamLayout, DISSOLVES};

pub const DUST_FRAGMENT: &str = "fs_dust";

/// Ahead of the blocks' helpers, which read `cut_open`. The colour's alpha stays below 0 on
/// an unlit surface, which no block reaches.
const STATE: &str = "var<private> cut_open: bool = false;
var<private> cut_color: vec4<f32> = vec4<f32>(-1.0);
";

/// The first `dissolve`: a second one's cut still cuts.
fn dissolving(instances: &[Instance]) -> Option<usize> {
    instances.iter().position(|(b, _)| b.id == DISSOLVES.0)
}

pub fn state(instances: &[Instance]) -> &'static str {
    dissolving(instances).map_or("", |_| STATE)
}

pub fn import(instances: &[Instance]) -> &'static str {
    dissolving(instances).map_or("", |_| "#import forward::dust\n")
}

/// The lines that keep `color`, what the blocks made of the surface before the fog, and its name.
pub fn kept(instances: &[Instance], color: String) -> (String, String) {
    if dissolving(instances).is_none() {
        return (String::new(), color);
    }
    let kept = "cut_color = transparent::straight(authored, base_color.a, env_brdf);";
    let kept = match custom::any(instances) {
        true => custom::opacity(kept),
        false => kept.to_owned(),
    };
    let lines = format!("let authored = {color};\n        {kept}\n        ");
    (lines, "authored".to_owned())
}

pub fn entry_point(instances: &[Instance], layout: &ParamLayout) -> String {
    let Some(at) = dissolving(instances) else {
        return String::new();
    };
    let (param, moved) = match moved_in(instances, layout) {
        Some(moved) => ("in_raw", moved),
        None => ("in", String::new()),
    };
    let args = args(instances[at].0, at, layout);
    let cut = |i: usize| instances[i].0.cut.is_some();
    let others = (0..instances.len()).filter(|&i| cut(i));
    let others: String = (others.zip(cuts(instances, layout)))
        .filter(|(i, _)| *i != at)
        .map(|(_, cut)| format!("    _ = {cut};\n"))
        .collect();
    format!(
        "
// ---- the pixels cut since the last frame, as particles ----
@fragment
@early_depth_test(force)
fn {DUST_FRAGMENT}({param}: VertexOutput) {{
{moved}    let normal = facing_normal(in.world_normal, seen_from_behind(in.world_normal, in.world_position, true));
    let band = srf_dissolve_band(in{args});
    // Shading takes derivatives, so a pixel's quad neighbours stay with it: they are within
    // `fwidth` of its mask.
    if (!dust::in_band(band.x, band.y, 2.0 * fwidth(band.x))) {{
        discard;
    }}
{others}    cut_open = true;
    _ = surface_color({param});
    fade_clip(in);
    if (!dust::in_band(band.x, band.y, 0.0) || cut_color.a < 0.0) {{
        return;
    }}
    dust::spawn(in.world_position, normal, transparent::finite_hdr(cut_color), in.clip_position.xy);
}}
"
    )
}
