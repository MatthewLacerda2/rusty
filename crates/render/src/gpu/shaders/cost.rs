//! The compiled size of every shader entry point (`make shader-cost`, `docs/testing.md`).

use naga::back::spv;
use naga::valid::{Capabilities, ValidationFlags, Validator};

use super::compose_all;

const OP_ENTRY_POINT: u32 = 15;
const OP_FUNCTION: u32 = 54;
const OP_FUNCTION_END: u32 = 56;
const OP_FUNCTION_CALL: u32 = 57;

/// One entry point's compiled size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cost {
    pub shader: String,
    pub entry: String,
    /// Instructions of the module written for this entry point alone.
    pub instructions: usize,
    /// The entry function with every call expanded: a function called twice counts twice.
    pub inlined: usize,
}

/// Every entry point under `base`, sorted, and a line per shader that failed.
///
/// # Errors
/// When the shared modules under `base` do not compose.
pub fn costs(base: &str) -> Result<(Vec<Cost>, Vec<String>), String> {
    let (mut rows, mut failed) = (Vec::new(), Vec::new());
    for (name, module) in compose_all(base)? {
        match module.and_then(|m| entry_costs(&name, &m)) {
            Ok(found) => rows.extend(found),
            Err(e) => failed.push(format!("{name}: {e}")),
        }
    }
    rows.sort_by(|a, b| (&a.shader, &a.entry).cmp(&(&b.shader, &b.entry)));
    Ok((rows, failed))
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

/// A module's instruction count and its first entry point expanded through its calls.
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

/// `id`'s instructions with each call replaced by its callee. The depth cap stops a malformed loop.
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
