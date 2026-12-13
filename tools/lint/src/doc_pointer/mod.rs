//! `doc-pointer`: the paths, `make` verbs, *Sections* and API namespaces the docs
//! name resolve (docs/linting.md, *Doc pointers*).

mod anchors;
mod spans;
#[cfg(test)]
mod tests;

use crate::repo::{git, ls_files};
use crate::rules::{allowed_in, Finding};
use crate::size::VENDORED;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const DOC_POINTER: &str = "doc-pointer";
const NAMESPACES: &str = "one stable set of namespaces (";
const FIX: &str = "or mark the line `<!-- lint: allow(doc-pointer) <why> -->` (an example, \
                   a path not made yet)";

pub struct Tree {
    base: PathBuf,
    known: BTreeSet<String>,
    tops: BTreeSet<String>,
    verbs: BTreeSet<String>,
}

impl Tree {
    pub fn read(base: &Path) -> Result<Tree, String> {
        let flags = ["--cached", "--others", "--exclude-standard"];
        let files: Vec<String> = ls_files(base, &flags, &[])?
            .into_iter()
            .filter(|p| base.join(p).is_file())
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        let mut known = BTreeSet::new();
        for file in &files {
            let mut at = file.as_str();
            known.insert(at.to_string());
            while let Some((dir, _)) = at.rsplit_once('/') {
                known.insert(dir.to_string());
                at = dir;
            }
        }
        let tops = files
            .iter()
            .filter_map(|f| Some(f.split_once('/')?.0.to_string()))
            .collect();
        let makefile = fs::read_to_string(base.join("Makefile")).unwrap_or_default();
        Ok(Tree {
            base: base.to_path_buf(),
            known,
            tops,
            verbs: make_verbs(&makefile),
        })
    }

    fn exists(&self, path: &str) -> bool {
        self.known.contains(path.trim_end_matches('/')) || self.ignored(path)
    }

    /// A path git ignores is one a tool writes (a log, a worktree), never the tree's.
    fn ignored(&self, path: &str) -> bool {
        git(&self.base)
            .args(["check-ignore", "-q", "--", path])
            .status()
            .is_ok_and(|s| s.success())
    }

    /// Beside the doc at `from`, else from the root.
    fn resolve(&self, from: &str, file: &str) -> Option<String> {
        let dir = from.rsplit_once('/').map_or("", |(d, _)| d);
        [join(dir, file), join("", file)]
            .into_iter()
            .flatten()
            .find(|p| self.known.contains(p))
    }
}

/// `None` when `..` climbs out of the repo.
fn join(dir: &str, file: &str) -> Option<String> {
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for part in file.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

pub fn make_verbs(makefile: &str) -> BTreeSet<String> {
    makefile
        .lines()
        .filter_map(|l| {
            let (name, rest) = l.split_once(':')?;
            let named = name.starts_with(|c: char| c.is_ascii_lowercase())
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
            (named && !rest.starts_with('=')).then(|| name.to_string())
        })
        .collect()
}

pub fn is_doc(path: &str) -> bool {
    path.ends_with(".md") && !path.starts_with(&format!("{VENDORED}/"))
}

pub fn gate(base: &Path, args: &[String]) -> (Vec<String>, Option<String>) {
    let tree = match Tree::read(base) {
        Ok(tree) => tree,
        Err(why) => {
            let note = format!(
                "lint: git can't list the tree, so the docs' pointers go unchecked\n\
                 git said:\n{why}"
            );
            return (Vec::new(), Some(note));
        }
    };
    let docs: Vec<String> = if args.is_empty() {
        tree.known
            .iter()
            .filter(|p| is_doc(p) && base.join(p).is_file())
            .cloned()
            .collect()
    } else {
        args.iter()
            .map(|p| p.trim_start_matches("./").to_string())
            .filter(|p| is_doc(p))
            .collect()
    };
    let mut cache = BTreeMap::new();
    let found = docs.iter().flat_map(|p| {
        let source = fs::read_to_string(base.join(p)).unwrap_or_default();
        file(p, &source, &tree, &mut cache)
    });
    (found.map(|f| f.to_string()).collect(), None)
}

/// `cache` keeps each pointed-at file's anchors across docs.
pub fn file(
    path: &str,
    source: &str,
    tree: &Tree,
    cache: &mut BTreeMap<String, Vec<String>>,
) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut fenced = false;
    let lines: Vec<&str> = source.lines().collect();
    for (i, line) in lines.iter().copied().enumerate() {
        if spans::fence(line) {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let mut say = |message: String| found.push((i + 1, message));
        let mut missing = BTreeSet::new();
        for (_, code) in spans::code_spans(line) {
            if let Some(p) = spans::path_of(code, &tree.tops).filter(|p| !tree.exists(p)) {
                missing.insert(p);
                say(format!(
                    "`{p}` is in neither the tree nor a path git ignores; point at where it \
                     lives now, {FIX}"
                ));
            }
            if let Some(v) = spans::verb_of(code).filter(|v| !tree.verbs.contains(*v)) {
                say(format!(
                    "`make {v}` is not a target of the root `Makefile`; name the verb it \
                     became (`make help` lists them), {FIX}"
                ));
            }
        }
        let next = lines
            .get(i + 1)
            .filter(|n| !n.trim().is_empty() && !spans::fence(n));
        for (doc, section) in spans::sections(line, next.copied()) {
            if missing.contains(doc.as_str()) {
                continue;
            }
            let Some(target) = tree.resolve(path, &doc) else {
                say(format!(
                    "`{doc}` names no tracked file beside this doc or at the root; write \
                     its path from the root, {FIX}"
                ));
                continue;
            };
            let offered = cache.entry(target.clone()).or_insert_with(|| {
                anchors::anchors(&fs::read_to_string(tree.base.join(&target)).unwrap_or_default())
            });
            if !anchors::offers(offered, &section) {
                say(format!(
                    "`{target}` has no heading or bold lead *{section}*; point at the \
                     section's name now, {FIX}"
                ));
            }
        }
    }
    if path == "CLAUDE.md" {
        found.extend(namespaces(source, tree));
    }
    found
        .into_iter()
        .filter(|(line, _)| !allowed_in(path, source, *line, DOC_POINTER))
        .map(|(line, message)| Finding {
            path: path.to_string(),
            line,
            rule: DOC_POINTER,
            message,
        })
        .collect()
}

fn namespaces(source: &str, tree: &Tree) -> Vec<(usize, String)> {
    let Some(line) = source.lines().position(|l| l.contains(NAMESPACES)) else {
        let gone = format!(
            "the API namespace list (\"{NAMESPACES}…)\") is gone; restore it, or move this \
             check (`doc_pointer::namespaces`) to where the list lives now"
        );
        return vec![(1, gone)];
    };
    let text = source.lines().skip(line).collect::<Vec<_>>().join(" ");
    let list = text[text.find(NAMESPACES).unwrap_or(0) + NAMESPACES.len()..]
        .split(')')
        .next()
        .unwrap_or("");
    spans::code_spans(list)
        .into_iter()
        .map(|(_, name)| name)
        .filter(|n| !tree.exists(&format!("docs/api/{n}.md")))
        .map(|n| {
            let msg = format!(
                "the API namespace `{n}` has no `docs/api/{n}.md`; add its page, or drop it \
                 from the list"
            );
            (line + 1, msg)
        })
        .collect()
}
