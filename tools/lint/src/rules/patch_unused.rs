//! A `[patch]` the dependency graph no longer takes. When a dependency starts asking
//! for a version the vendored copy is not, cargo resolves the registry's stock crate
//! instead and records the patch under `[[patch.unused]]` in `Cargo.lock`, with no
//! warning a build shows. For `vendor/lua-src` that silently drops the determinism
//! patch; this names the cause where the lockfile changes.

use super::finding::Finding;
use super::scan::Scan;

pub const RULE: &str = "patch-unused";

const LOCK: &str = "Cargo.lock";

/// The value of a `key = "value"` line, if `line` is one.
fn value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = line
        .trim()
        .strip_prefix(key)?
        .trim_start()
        .strip_prefix('=')?;
    Some(rest.trim().trim_matches('"'))
}

/// Each `[[header]]` table of a lockfile: its 1-based line, name, version and source.
fn tables<'a>(lock: &'a str, header: &str) -> Vec<(usize, &'a str, &'a str, &'a str)> {
    let mut found = Vec::new();
    let mut open: Option<(usize, &str, &str, &str)> = None;
    for (i, line) in lock.lines().enumerate() {
        if line.starts_with('[') {
            found.extend(open.take());
            if line.trim() == header {
                open = Some((i + 1, "", "", ""));
            }
        } else if let Some((_, name, version, source)) = open.as_mut() {
            if let Some(v) = value(line, "name") {
                *name = v;
            } else if let Some(v) = value(line, "version") {
                *version = v;
            } else if let Some(v) = value(line, "source") {
                *source = v;
            }
        }
    }
    found.extend(open);
    found
}

pub fn check(lock: &str) -> Vec<Finding> {
    let packages = tables(lock, "[[package]]");
    tables(lock, "[[patch.unused]]")
        .into_iter()
        .map(|(line, name, vendored, _)| {
            let asked: Vec<&str> = packages
                .iter()
                .filter(|(_, n, _, source)| *n == name && source.starts_with("registry+"))
                .map(|(_, _, version, _)| *version)
                .collect();
            let asked = match asked.as_slice() {
                [] => "another version".to_string(),
                versions => format!("`{}` from the registry", versions.join("`, `")),
            };
            Finding {
                path: LOCK.to_string(),
                line,
                rule: RULE,
                message: format!(
                    "the `[patch]` of `{name}` is unused: the graph asks for {asked}, the \
                     vendored copy is `{vendored}`, so cargo builds the stock crate without \
                     the patch. Rebase `vendor/{name}` onto the version asked for, as its \
                     `vendor/{name}/PATCH.md` says, then `cargo update -p {name}`"
                ),
            }
        })
        .collect()
}

pub fn run(scan: &Scan) -> Vec<Finding> {
    check(&std::fs::read_to_string(scan.base.join(LOCK)).unwrap_or_default())
}

#[cfg(test)]
#[path = "patch_unused_tests.rs"]
mod tests;
