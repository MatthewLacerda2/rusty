use super::emit::{chain, Instance};
use super::uv::moved_in;
use crate::blocks::Stage;
use crate::custom;
use crate::params::ParamLayout;

pub const META_VERTEX: &str = "vs_meta";
pub const META_FRAGMENT: &str = "fs_meta";

pub const IMPORT: &str = "#import forward::meta\n";

/// Ahead of the blocks' helpers. A bake has no eye: it looks along the normal.
pub const EYE: &str = "var<private> head_on: bool = false;
// What a world mapping projects by: `in.world_normal` may be turned to the viewer.
var<private> projection_normal: vec3<f32>;
fn toward_eye(in: VertexOutput) -> vec3<f32> {
    if (head_on) {
        return normalize(in.world_normal);
    }
    return normalize(camera.camera_pos - in.world_position);
}
";

/// The blocks fold the colour a surface shows, so its emission is what they make of it unlit,
/// and its albedo what a white light adds to that.
pub fn entry_points(instances: &[Instance], layout: &ParamLayout) -> String {
    let look = custom::baked_look(chain(instances, "lit", layout, Stage::Color), layout);
    let opening = match custom::any(instances) {
        true => "    custom_start(material().color_tint.a, vec3<f32>(0.0));\n",
        false => "",
    };
    let (param, moved) = match moved_in(instances, layout) {
        Some(moved) => ("in_raw", moved),
        None => ("in", String::new()),
    };
    format!(
        "
// ---- a bake's meta pass ----
fn authored_look(lit: vec3<f32>, in: VertexOutput) -> vec3<f32> {{
{opening}    return {look};
}}

@vertex
fn {META_VERTEX}(@location(0) cell: vec2<f32>, @location(1) position: vec3<f32>, @location(2) normal: vec3<f32>, @location(3) tex_coords: vec2<f32>, @location(4) color: vec4<f32>) -> VertexOutput {{
    var out: VertexOutput;
    out.clip_position = vec4<f32>(cell, 0.5, 1.0);
    out.world_position = position;
    out.world_normal = normal;
    out.tex_coords = tex_coords;
    out.color = color;
    return out;
}}

@fragment
fn {META_FRAGMENT}({param}: VertexOutput) -> meta::Targets {{
{moved}    head_on = true;
    projection_normal = meta::mesh_normal(normalize(in.world_normal));
    let s = meta::surface(in.tex_coords, in.world_position, normalize(in.world_normal), in.color);
    let dark = authored_look(s.emission, in);
    return meta::targets(authored_look(s.emission + s.albedo, in), dark);
}}
"
    )
}
