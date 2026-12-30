use super::finding::Finding;
use super::scan::Scan;

pub const RULE: &str = "ray-query";
const HOME: &str = "engine/shaders/rt/query.wgsl";
/// Every WGSL builtin that takes a ray query holds one of these.
const CALLS: &[&str] = &["rayQuery", "HitVertexPositions"];

pub fn check(path: &str, source: &str) -> Vec<Finding> {
    if path == HOME {
        return Vec::new();
    }
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            // comment-cut: WGSL has no strings, so everything before `//` is code
            let code = line.split("//").next().unwrap_or("");
            CALLS.iter().any(|call| code.contains(call))
        })
        .map(|(i, _)| Finding {
            path: path.to_string(),
            line: i + 1,
            rule: RULE,
            message: "a release build runs ray queries unchecked, on the word of \
                      engine/shaders/rt/query.wgsl alone; trace through `rt::trace`, or add \
                      what it lacks to that file"
                .to_string(),
        })
        .collect()
}

pub fn run(scan: &Scan) -> Vec<Finding> {
    scan.shaders()
        .iter()
        .flat_map(|(path, source)| check(path, source))
        .collect()
}

#[cfg(test)]
#[path = "ray_query_tests.rs"]
mod tests;
