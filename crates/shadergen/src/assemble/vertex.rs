use super::emit::{chain, Instance};
use crate::blocks::Stage;
use crate::params::ParamLayout;

/// `shader.wgsl`'s identity hook, character for character. Every vertex stage drawing a
/// mesh calls it, so the replaced body moves the vertex in all of them.
const SURFACE_VERTEX: &str =
    "fn surface_vertex(v: SurfaceVertex, time: f32, toward: vec3<f32>) -> SurfaceVertex {\n    return v;\n}";

pub fn moves(instances: &[Instance]) -> bool {
    instances.iter().any(|(b, _)| b.stage == Stage::Vertex)
}

pub fn replaced(source: &str) -> bool {
    !source.contains(SURFACE_VERTEX)
}

/// Whether the hook leaves its vertices where they are as time passes.
pub fn still(source: &str) -> bool {
    let signature = SURFACE_VERTEX.split_once('\n').map(|(s, _)| s);
    let body = signature.and_then(|s| source.split_once(s)?.1.split_once("\n}"));
    body.is_some_and(|(body, _)| !body.contains("time"))
}

pub fn splice(body: &str, instances: &[Instance], layout: &ParamLayout) -> Result<String, String> {
    if !moves(instances) {
        return Ok(body.to_string());
    }
    if !body.contains(SURFACE_VERTEX) {
        return Err("surface base shader is missing the expected surface_vertex hook".into());
    }
    let moved = chain(instances, "v", layout, Stage::Vertex);
    let hook = SURFACE_VERTEX.replace("return v;", &format!("return {moved};"));
    Ok(body.replacen(SURFACE_VERTEX, &hook, 1))
}
