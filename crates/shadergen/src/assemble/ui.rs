use std::fmt::Write as _;

use super::emit::{chain, emit_helpers, emit_params, Instance};
use crate::blocks::Stage;
use crate::params::{ParamLayout, UI_UNIFORM_DECL};
use crate::recipe::ShaderRecipe;

/// `ui.wgsl`'s `graphic`, character for character: `fs_main` and `fs_world` take a graphic's
/// colour from it (`fs_mask` and `fs_backdrop` read `shade` alone).
pub(crate) const GRAPHIC: &str =
    "fn graphic(in: VertexOut) -> vec4<f32> {\n    return shade(in);\n}";

pub(super) fn assemble(
    recipe: &ShaderRecipe,
    resolved: &[Instance],
    layout: &ParamLayout,
    base: &str,
) -> Result<String, String> {
    if !base.contains(GRAPHIC) {
        return Err("ui base shader is missing the expected `graphic` splice point".into());
    }
    let mut out = String::new();
    let _ = writeln!(
        out,
        "// {name}.wgsl — authored ui variant, assembled from {n} block(s).\n\
         // Base: the UI pass (`ui.wgsl`) kept verbatim; `graphic()` folds the blocks\n\
         // over the graphic's premultiplied colour, on screen and world canvases.",
        name = recipe.name,
        n = resolved.len()
    );
    out.push_str(UI_UNIFORM_DECL);
    out.push_str(SCAFFOLD);
    out.push_str("\n// ---- authored ui blocks ----\n");
    emit_params(&mut out, resolved, layout);
    emit_helpers(&mut out, resolved);
    let folded = chain(resolved, "shade(in)", layout, Stage::Color);
    let graphic = format!(
        "fn graphic(in: VertexOut) -> vec4<f32> {{\n    let f = ui_frag(in);\n    return {folded};\n}}"
    );
    let _ = write!(out, "\n{}", base.replace(GRAPHIC, &graphic));
    Ok(out)
}

const SCAFFOLD: &str = r#"
#import hash::cell_hash
struct UiFrag {
    uv: vec2<f32>,
    size: vec2<f32>,
    pixel: vec2<f32>,
    time: f32,
    duv: mat2x2<f32>,
};

fn ui_inverse(m: mat2x2<f32>) -> mat2x2<f32> {
    let det = m[0].x * m[1].y - m[1].x * m[0].y;
    let inv = 1.0 / select(det, 1e-12, abs(det) < 1e-12);
    return mat2x2<f32>(vec2<f32>(m[1].y, -m[0].y), vec2<f32>(-m[1].x, m[0].x)) * inv;
}

fn ui_frag(in: VertexOut) -> UiFrag {
    let axes = mat2x2<f32>(shader_params.origin_x.zw, shader_params.axis_y_size.xy);
    var f: UiFrag;
    f.uv = ui_inverse(axes) * (in.canvas - shader_params.origin_x.xy);
    f.size = shader_params.axis_y_size.zw;
    f.pixel = in.clip.xy;
    f.time = shader_params.time.x;
    let rect = mat2x2<f32>(dpdx(f.uv), dpdy(f.uv));
    let tex = mat2x2<f32>(dpdx(in.uv), dpdy(in.uv));
    f.duv = tex * ui_inverse(rect);
    return f;
}

fn ui_tap(in: VertexOut, f: UiFrag, d: vec2<f32>) -> vec4<f32> {
    var t = in;
    t.uv = in.uv + f.duv * d;
    t.local = vec4<f32>(in.local.xy + d * in.local.zw * 2.0, in.local.zw);
    let p = f.uv + d;
    let inside = all(p >= vec2<f32>(0.0)) && all(p <= vec2<f32>(1.0));
    return shade(t) * select(0.0, 1.0, inside);
}

fn ui_shift(c: vec4<f32>, in: VertexOut, f: UiFrag, d: vec2<f32>) -> vec4<f32> {
    let s = clamp(c + ui_tap(in, f, d) - ui_tap(in, f, vec2<f32>(0.0)), vec4<f32>(0.0), vec4<f32>(1.0));
    return vec4<f32>(min(s.rgb, vec3<f32>(s.a)), s.a);
}

// `p` is a cell: its fraction is dropped.
fn ui_hash(p: vec2<f32>) -> f32 {
    return cell_hash(vec2<i32>(floor(p)));
}

fn ui_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let u = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(p));
    let a = mix(ui_hash(i), ui_hash(i + vec2<f32>(1.0, 0.0)), u.x);
    let b = mix(ui_hash(i + vec2<f32>(0.0, 1.0)), ui_hash(i + vec2<f32>(1.0, 1.0)), u.x);
    return mix(a, b, u.y);
}

fn ui_reveal(t: f32, progress: f32, softness: f32) -> f32 {
    let s = max(softness, 1e-4);
    return clamp((clamp(progress, 0.0, 1.0) * (1.0 + s) - t) / s, 0.0, 1.0);
}
"#;
