//! The compiled size of every shader entry point (`make shader-cost`, `docs/testing.md`).

use naga::back::spv;
use naga::valid::{Capabilities, ValidationFlags, Validator};
use rusty_shadergen::compose;

use super::{try_register_walk, ShaderRegistry};

const OP_ENTRY_POINT: u32 = 15;
const OP_FUNCTION: u32 = 54;
const OP_FUNCTION_END: u32 = 56;
const OP_FUNCTION_CALL: u32 = 57;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cost {
    pub shader: String,
    pub entry: String,
    /// Instructions of the module written for this entry point alone.
    pub instructions: usize,
    /// The entry function with every call expanded.
    pub inlined: usize,
}

pub type Source = fn() -> String;

/// Shaders the crate above writes at run time: no file holds them.
pub struct Assembled {
    /// The modules they import.
    pub register: fn(&mut ShaderRegistry) -> Result<(), String>,
    /// Name and source.
    pub sources: &'static [(&'static str, Source)],
}

/// Every entry point under `base` and of `assembled`, sorted, and each failed shader with why.
/// A module `base` lacks fails only the shaders importing it.
pub fn costs(base: &str, assembled: &Assembled) -> (Vec<Cost>, Vec<(String, String)>) {
    let (mut rows, mut failed) = (Vec::new(), Vec::new());
    for (name, module) in compose_all(base, assembled) {
        match module.and_then(|m| entry_costs(&name, &m)) {
            Ok(found) => rows.extend(found),
            Err(e) => failed.push((name, e)),
        }
    }
    rows.sort_by(|a, b| (&a.shader, &a.entry).cmp(&(&b.shader, &b.entry)));
    (rows, failed)
}

type Composed = (String, Result<compose::Module, String>);

fn compose_all(base: &str, assembled: &Assembled) -> Vec<Composed> {
    let (composer, mut broken) = compose::composer_lenient(base);
    let mut registry = ShaderRegistry {
        composer,
        base: base.to_string(),
        added: Vec::new(),
    };
    let (tops, mut unregistered) = try_register_walk(&mut registry, base, &compose::listed(base));
    retry_modules(&mut registry, base, &mut broken, &mut unregistered);
    let (unread, unregistered): (Vec<_>, Vec<_>) = unregistered
        .into_iter()
        .partition(|(_, why)| why.starts_with("cannot read "));
    broken.extend(unregistered);
    let names: Vec<&str> = broken.iter().map(|(n, _)| n.as_str()).collect();
    let note = if names.is_empty() {
        String::new()
    } else {
        format!(" (modules not loaded from this tree: {})", names.join(", "))
    };
    let mut out: Vec<Composed> = unread.into_iter().map(|(n, why)| (n, Err(why))).collect();
    for name in tops {
        let path = format!("{base}/{name}");
        let module = std::fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {path}: {e}"))
            .and_then(|source| compose::compose(&mut registry.composer, &source, &path))
            .map_err(|e| e + &note);
        out.push((name, module));
    }
    let registered = (assembled.register)(&mut registry);
    for &(name, source) in assembled.sources {
        let module = registered
            .clone()
            .and_then(|()| compose::compose(&mut registry.composer, &source(), name))
            .map_err(|e| e + &note);
        out.push((name.to_string(), module));
    }
    out
}

/// Registers the failed modules again until a pass adds none.
fn retry_modules(
    registry: &mut ShaderRegistry,
    base: &str,
    broken: &mut Vec<(String, String)>,
    unregistered: &mut Vec<(String, String)>,
) {
    while !broken.is_empty() {
        let before = broken.len() + unregistered.len();
        *broken = std::mem::take(broken)
            .into_iter()
            .filter_map(|(name, _)| {
                compose::add_listed(&mut registry.composer, base, &name)
                    .err()
                    .map(|why| (name, why))
            })
            .collect();
        *unregistered = std::mem::take(unregistered)
            .into_iter()
            .filter_map(|(name, _)| registry.try_add_module(&name).err().map(|why| (name, why)))
            .collect();
        if broken.len() + unregistered.len() == before {
            break;
        }
    }
}

fn entry_costs(shader: &str, module: &naga::Module) -> Result<Vec<Cost>, String> {
    let info = Validator::new(ValidationFlags::all(), Capabilities::all())
        .validate(module)
        .map_err(|e| format!("does not validate: {e:?}"))?;
    module
        .entry_points
        .iter()
        .map(|entry| {
            let pipeline = spv::PipelineOptions {
                shader_stage: entry.stage,
                entry_point: entry.name.clone(),
            };
            let words = spv::write_vec(module, &info, &spv::Options::default(), Some(&pipeline))
                .map_err(|e| format!("{}: SPIR-V failed: {e:?}", entry.name))?;
            let (instructions, inlined) = sizes(&words);
            Ok(Cost {
                shader: shader.to_string(),
                entry: entry.name.clone(),
                instructions,
                inlined,
            })
        })
        .collect()
}

/// Of the module, then of its first entry point, calls expanded.
fn sizes(words: &[u32]) -> (usize, usize) {
    let (mut total, mut entry) = (0, None);
    let mut functions: Vec<(u32, usize, Vec<u32>)> = Vec::new();
    let mut at = 5;
    while at < words.len() {
        let (len, op) = ((words[at] >> 16) as usize, words[at] & 0xffff);
        if len == 0 || at + len > words.len() {
            break;
        }
        total += 1;
        match op {
            OP_ENTRY_POINT if entry.is_none() && len > 2 => entry = Some(words[at + 2]),
            OP_FUNCTION if len > 2 => functions.push((words[at + 2], 0, Vec::new())),
            OP_FUNCTION_CALL if len > 3 => {
                if let Some(f) = functions.last_mut() {
                    f.2.push(words[at + 3]);
                }
            }
            _ => {}
        }
        if let Some(f) = functions.last_mut() {
            f.1 += 1;
        }
        if op == OP_FUNCTION_END {
            functions.push((0, 0, Vec::new()));
        }
        at += len;
    }
    let inlined = entry.map_or(0, |id| expand(id, &functions, 0));
    (total, inlined)
}

/// The depth cap stops a malformed loop.
fn expand(id: u32, functions: &[(u32, usize, Vec<u32>)], depth: usize) -> usize {
    let Some((_, own, calls)) = functions.iter().find(|f| f.0 == id) else {
        return 0;
    };
    if depth > 64 {
        return *own;
    }
    own - calls.len()
        + calls
            .iter()
            .map(|c| expand(*c, functions, depth + 1))
            .sum::<usize>()
}

#[cfg(test)]
#[path = "cost_tests.rs"]
mod tests;
