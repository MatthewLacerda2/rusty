use super::finding::Finding;
use super::scan::Scan;
use crate::code::bare_lines;
use crate::modules::module_path;

pub const RULE: &str = "device-thread";

const REACHED: [&str; 6] = [
    "src/gpu/",
    "src/ibl/",
    "src/postfx/",
    "src/rays/",
    "src/render/",
    "src/uidraw/",
];
const OWNER: &str = "src/gpu/device_thread.rs";
/// A scoped thread is joined by its scope, so it passes.
const SPAWNS: [&str; 2] = ["thread::Builder", "thread::spawn"];

pub fn check(path: &str, source: &str, test: &[bool]) -> Vec<Finding> {
    let at = module_path(path);
    if !REACHED.iter().any(|r| at.starts_with(r)) || at == OWNER {
        return Vec::new();
    }
    let lines = bare_lines(source);
    let live = |i: usize| !test.get(i).copied().unwrap_or(false);
    let spawns = |line: &str| SPAWNS.iter().any(|s| line.contains(s));
    let flagged = lines
        .iter()
        .enumerate()
        .filter(|(i, line)| live(*i) && spawns(line));
    flagged
        .map(|(i, _)| Finding {
            path: path.to_string(),
            line: i + 1,
            rule: RULE,
            message: format!(
                "a thread nobody joins crashes the process when it exits while the driver runs \
                 on it: start it through `render::gpu::device_thread::DeviceThread`, which joins \
                 on drop. One that never calls the device says so with \
                 `// lint: allow({RULE}) <why>`"
            ),
        })
        .collect()
}

pub fn run(scan: &Scan) -> Vec<Finding> {
    scan.each_file(|p, s| check(p, s, scan.test_lines(p)))
}

#[cfg(test)]
#[path = "device_thread_tests.rs"]
mod tests;
