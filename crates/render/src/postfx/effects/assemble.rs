use std::fmt::Write as _;

use super::list::{span, Effects, Placed};
use super::textures::{PlacedTexture, GROUP};
use super::Phase;
use crate::gpu::shaders::ShaderRegistry;

pub(crate) const COMPOSITE: &str = "postfx/composite (assembled)";
pub(crate) const BAKE: &str = "postfx/lut_bake (assembled)";

pub(crate) fn register_modules(effects: &Effects, registry: &mut ShaderRegistry) {
    for module in effects.iter().filter_map(|e| e.module) {
        registry.add_module(module);
    }
}

/// [`register_modules`] for a tree that may lack one: the first that does not register.
pub(crate) fn try_register_modules(
    effects: &Effects,
    registry: &mut ShaderRegistry,
) -> Result<(), String> {
    for module in effects.iter().filter_map(|e| e.module) {
        if !registry.has_module(module) {
            registry.try_add_module(module)?;
        }
    }
    Ok(())
}

pub(super) fn module_of(effect: &super::PostEffect) -> &'static str {
    let name = effect.name;
    effect
        .module
        .unwrap_or_else(|| panic!("post effect `{name}` has functions but no module"))
}

pub(crate) fn import_path(file: &str) -> String {
    file.trim_end_matches(".wgsl").replace('/', "::")
}

fn imports<F>(placed: &[Placed<F>]) -> String {
    let mut seen: Vec<&str> = Vec::new();
    let mut out = String::new();
    for module in placed.iter().filter_map(|p| p.effect.module) {
        if !seen.contains(&module) {
            seen.push(module);
            let _ = writeln!(out, "#import {}", import_path(module));
        }
    }
    out
}

fn call(
    module: &str,
    function: &str,
    mut args: Vec<String>,
    array: &str,
    offset: usize,
    slots: usize,
) -> String {
    args.extend((offset..offset + slots).map(|i| format!("{array}[{i}]")));
    format!("{}{});\n", call_head(module, function), args.join(", "))
}

pub(super) fn call_head(module: &str, function: &str) -> String {
    let short = import_path(module);
    let short = short.rsplit("::").next().unwrap_or_default();
    format!("    c = {short}::{function}(c, ")
}

pub(crate) fn composite_source(effects: &Effects) -> String {
    let layout = effects.composite();
    let len = span(layout, |c| c.slots);
    let calls = |phase: Phase| -> String {
        let mut out = String::new();
        for p in layout {
            let f = p.function;
            if f.phase == phase {
                let mut args = vec!["f".to_string()];
                args.extend(PlacedTexture::of(effects, f).map(|t| t.wgsl_name()));
                let module = module_of(p.effect);
                out += &call(module, f.function, args, "fx", p.offset, f.slots);
            }
        }
        out
    };
    format!(
        "// The post-FX composite, assembled by `render::postfx::effects::assemble`.

#import fullscreen
#import postfx::frame::{{Frag, fragment, t_color, s_color, t_lut}}
#import postfx::grade::lut_sample
{imports}
// Every composite function's params, at the slots `effects::composite_layout` gave it.
@group(0) @binding(9) var<uniform> fx: array<vec4<f32>, {len}>;
{declarations}
struct VsOut {{
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}};

@vertex
fn vs_fullscreen(@builtin(vertex_index) vid: u32) -> VsOut {{
    var out: VsOut;
    out.uv = fullscreen::uv(vid);
    out.pos = fullscreen::triangle_down(vid);
    return out;
}}

@fragment
fn fs_composite(in: VsOut) -> @location(0) vec4<f32> {{
    let f = fragment(in.uv, in.pos.xy);
    // The scene, focused and motion-blurred upstream when the view runs them.
    var c = textureSample(t_color, s_color, in.uv).rgb;
{hdr}    // The grade + tonemap (HDR -> display): one tetrahedral read of the LUT.
    c = lut_sample(t_lut, c);
{display}    return vec4<f32>(c, 1.0);
}}
",
        imports = imports(layout),
        declarations = declarations(effects),
        hdr = calls(Phase::Hdr),
        display = calls(Phase::Display),
    )
}

fn declarations(effects: &Effects) -> String {
    let mut out = String::new();
    for (binding, t) in effects.textures().iter().enumerate() {
        let name = t.wgsl_name();
        let _ = writeln!(
            out,
            "@group({GROUP}) @binding({binding}) var {name}: texture_2d<f32>;"
        );
    }
    out
}

pub(crate) fn bake_source(effects: &Effects) -> String {
    let layout = effects.grade();
    let len = span(layout, |g| g.slots);
    let calls: String = layout
        .iter()
        .map(|p| {
            let module = module_of(p.effect);
            let g = p.function;
            call(module, g.function, Vec::new(), "g", p.offset, g.slots)
        })
        .collect();
    format!(
        "// The grading LUT's bake, assembled by `render::postfx::effects::assemble`.

#import postfx::grade::{{LUT_SIZE, decode}}
{imports}
// Every grade function's params, at the slots `effects::grade_layout` gave it.
@group(0) @binding(0) var<uniform> g: array<vec4<f32>, {len}>;
@group(0) @binding(1) var lut: texture_storage_3d<rgba16float, write>;

@compute @workgroup_size(4, 4, 4)
fn cs_bake(@builtin(global_invocation_id) id: vec3<u32>) {{
    if (any(id >= vec3<u32>(u32(LUT_SIZE)))) {{
        return;
    }}
    var c = decode(vec3<f32>(id) / (LUT_SIZE - 1.0));
{calls}    textureStore(lut, id, vec4<f32>(c, 1.0));
}}
",
        imports = imports(layout),
    )
}
