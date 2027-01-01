use std::panic::{catch_unwind, AssertUnwindSafe};

use naga::valid::{Capabilities, ModuleInfo, ShaderStages, ValidationFlags, Validator};
use naga::Module;
use naga_oil::compose::{Composer, ComposerError, ComposerErrorInner};

use super::scan::Fault;
use super::{limits, opening, prefix, BAKED, ID, LIVE, WRAPPER};
use crate::compose::{composer_with_common, try_compose};
use crate::groups;
use crate::recipe::ShaderRecipe;

pub fn refusal(index: usize, fault: &Fault) -> String {
    let line = fault.line.map_or(String::new(), |l| format!(", line {l}"));
    format!("block {ID:?} (blocks[{index}]){line}: {}", fault.why)
}

/// Refuses what `recipe`'s `custom` blocks may not do, by block and by the author's own line.
pub fn check(engine_shaders: &str, recipe: &ShaderRecipe, module: &str) -> Result<Module, String> {
    let customs: Vec<usize> = (recipe.blocks.iter().enumerate())
        .filter_map(|(i, sel)| (sel.id == ID).then_some(i))
        .collect();
    let mut composer = composer_with_common(engine_shaders)?;
    let run = || {
        let composed = try_compose(&mut composer, module, "authored.wgsl", &[]);
        composed.map_err(|e| explain(recipe, &customs, &composer, &e))
    };
    let composed = catch_unwind(AssertUnwindSafe(run));
    let composed =
        composed.unwrap_or_else(|_| Err(unlined(&customs, "WGSL's compiler broke on it")))?;
    let caps = Capabilities::default() | Capabilities::EARLY_DEPTH_TEST;
    let info = Validator::new(ValidationFlags::all(), caps).validate(&composed);
    let info = info.map_err(|e| unlined(&customs, &e.into_inner().to_string()))?;
    for index in customs {
        let named = |why| refusal(index, &Fault { line: None, why });
        for baked in [false, true] {
            limits::memory(&composed, &info, &prefix(index, baked)).map_err(named)?;
        }
        reads(&composed, &info, index).map_err(named)?;
    }
    Ok(composed)
}

fn unlined(customs: &[usize], why: &str) -> String {
    let blocks: Vec<String> = customs.iter().map(|i| format!("blocks[{i}]")).collect();
    let why = customs
        .iter()
        .fold(why.to_owned(), |why, i| plain(&why, *i));
    format!("block {ID:?} ({}): {why}", blocks.join(", "))
}

/// The names as their author wrote them.
fn plain(why: &str, index: usize) -> String {
    let why = why.replace(&prefix(index, true), "");
    let why = why.replace(&prefix(index, false), "");
    why.replace("custom_no_behind", super::SCENE_BEHIND)
        .replace("custom_behind", super::SCENE_BEHIND)
}

/// What every layout binds, a bake's included.
fn bound(group: u32, binding: u32) -> bool {
    match group {
        groups::GLOBAL => binding == 0,
        groups::MATERIAL => true,
        groups::DRAW => binding == 0 || binding == 4,
        _ => false,
    }
}

fn reads(module: &Module, info: &ModuleInfo, index: usize) -> Result<(), String> {
    // A bake's copy is the author's without the opaque copy.
    let look = [BAKED, LIVE].map(|look| format!("{look}{index}"));
    let of = |name: &String| {
        let mut functions = module.functions.iter();
        functions.find(|(_, f)| f.name.as_ref() == Some(name))
    };
    let Some((handle, _)) = look.iter().find_map(of) else {
        return Err("its function is missing from the module".to_owned());
    };
    let info = &info[handle];
    if !info.available_stages.contains(ShaderStages::FRAGMENT) {
        return Err("it calls what no fragment can".to_owned());
    }
    for (global, var) in module.global_variables.iter() {
        let Some(at) = &var.binding else { continue };
        if !info[global].is_empty() && !bound(at.group, at.binding) {
            let name = var.name.as_deref().unwrap_or("a binding");
            let name = name.split("X_naga_oil").next().unwrap_or(name);
            return Err(format!(
                "it reads `{name}`, which no surface block can; the scene behind is `scene_behind`"
            ));
        }
    }
    Ok(())
}

fn explain(
    recipe: &ShaderRecipe,
    customs: &[usize],
    composer: &Composer,
    error: &ComposerError,
) -> String {
    let (why, spans) = told(&error.inner);
    let source = error.source.source(composer);
    // `naga_oil` keeps an imported module's number above a position's low 21 bits.
    let ours = spans.into_iter().filter(|at| at >> 21 == 0);
    let lines = ours.filter_map(|at| {
        let before = source.get(..at.checked_sub(error.source.offset())?)?;
        Some(before.matches('\n').count())
    });
    let lines: Vec<usize> = lines.collect();
    for &index in customs {
        let code = recipe.blocks[index].code().unwrap_or_default();
        for baked in [false, true] {
            let Some(at) = source.find(&opening(index, baked)) else {
                continue;
            };
            let first = source[..at].matches('\n').count() + WRAPPER;
            let region = first..=first + code.lines().count();
            if let Some(line) = lines.iter().find(|l| region.contains(l)) {
                let (line, why) = (Some(line - first + 1), plain(&why, index));
                return refusal(index, &Fault { line, why });
            }
        }
    }
    unlined(customs, &why)
}

fn told(error: &ComposerErrorInner) -> (String, Vec<usize>) {
    match error {
        ComposerErrorInner::WgslParseError(e) => {
            let spans = e
                .labels()
                .filter_map(|(span, _)| Some(span.to_range()?.start));
            (e.message().to_owned(), spans.collect())
        }
        ComposerErrorInner::ShaderValidationError(e)
        | ComposerErrorInner::HeaderValidationError(e) => {
            let mut why = e.as_inner().to_string();
            let mut cause = std::error::Error::source(e.as_inner());
            while let Some(next) = cause {
                why = format!("{why}: {next}");
                cause = next.source();
            }
            // The whole function is one of them: the narrowest says where.
            let spans = e.spans().filter_map(|(span, _)| span.to_range());
            let mut spans: Vec<_> = spans.collect();
            spans.sort_by_key(|span| span.len());
            (why, spans.into_iter().map(|span| span.start).collect())
        }
        ComposerErrorInner::ImportNotFound(_, at) => {
            let why = "a name here is one of the engine's shader modules, not a value";
            (why.to_owned(), vec![*at])
        }
        other => (other.to_string(), Vec::new()),
    }
}
