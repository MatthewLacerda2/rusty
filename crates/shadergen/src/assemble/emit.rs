use std::fmt::Write as _;

use crate::blocks::{Block, Param, Reflection, Stage};
use crate::custom;
use crate::params::{field, ParamLayout};
use crate::recipe::{BlockSel, ParamValue};

pub type Instance<'a> = (&'static Block, &'a BlockSel);

pub fn check_params(block: &Block, sel: &BlockSel, index: usize) -> Result<(), String> {
    if block.id == custom::ID {
        return custom::check_block(sel, index);
    }
    let at = format!("block {:?} (blocks[{index}])", block.id);
    if sel.code().is_some() {
        return Err(format!("{at}: only `{}` takes `code`", custom::ID));
    }
    for (key, value) in &sel.params {
        let Some(p) = block.params.iter().find(|p| p.name == key) else {
            let declared: Vec<&str> = block.params.iter().map(|p| p.name).collect();
            return Err(format!(
                "{at}: unknown param {key:?}; declared params: {}",
                if declared.is_empty() {
                    "(none)".to_string()
                } else {
                    declared.join(", ")
                }
            ));
        };
        if !p.choices.is_empty() {
            match value {
                ParamValue::Name(n) if p.choices.contains(&n.as_str()) => continue,
                _ => {
                    return Err(format!(
                        "{at}: param {key:?} expects one of {}",
                        p.choices.join(", ")
                    ))
                }
            }
        }
        let fits = match value {
            ParamValue::Scalar(_) => true,
            ParamValue::Vector(v) => p.arity > 1 && v.len() == p.arity,
            ParamValue::Name(_) => false,
        };
        if !fits && p.arity == 1 {
            let got = match value {
                ParamValue::Name(n) => format!("{n:?}"),
                _ => "an array".to_string(),
            };
            return Err(format!("{at}: param {key:?} expects a number, got {got}"));
        }
        if !fits {
            return Err(format!(
                "{at}: param {key:?} expects {} numbers (or one to broadcast)",
                p.arity
            ));
        }
    }
    Ok(())
}

pub fn emit_params(out: &mut String, instances: &[Instance], layout: &ParamLayout) {
    for (index, (block, sel)) in instances.iter().enumerate() {
        for p in block.params {
            if layout.slot_of(index, p.name).is_some() {
                continue;
            }
            let _ = writeln!(
                out,
                "const {}: {} = {};",
                const_name(block, index, p),
                wgsl_type(p),
                literal(p, sel.params.get(p.name))
            );
        }
    }
}

pub fn emit_helpers(out: &mut String, instances: &[Instance]) {
    for (i, (block, _)) in instances.iter().enumerate() {
        if instances[..i].iter().all(|(b, _)| b.id != block.id) {
            let _ = writeln!(out, "{}", block.helper);
        }
    }
}

fn const_name(block: &Block, index: usize, p: &Param) -> String {
    format!("{}_{}_{}", block.id, index, p.name)
}

fn arg(block: &Block, index: usize, p: &Param, layout: &ParamLayout) -> String {
    let Some(s) = layout.slot_of(index, p.name) else {
        return const_name(block, index, p);
    };
    field(s)
}

fn wgsl_type(p: &Param) -> &'static str {
    match p.arity {
        1 => "f32",
        2 => "vec2<f32>",
        3 => "vec3<f32>",
        _ => "vec4<f32>",
    }
}

fn literal(p: &Param, value: Option<&ParamValue>) -> String {
    let lanes = match value {
        Some(ParamValue::Vector(v)) => v.clone(),
        Some(ParamValue::Scalar(s)) => vec![*s; p.arity],
        Some(ParamValue::Name(n)) => vec![choice_index(p, n)],
        None => p.defaults(),
    };
    let parts: Vec<String> = lanes.iter().map(|v| fmt_f32(*v)).collect();
    if p.arity == 1 {
        return parts.join("");
    }
    format!("vec{}<f32>({})", p.arity, parts.join(", "))
}

fn choice_index(p: &Param, name: &str) -> f32 {
    p.choices.iter().position(|c| *c == name).unwrap_or(0) as f32
}

fn fmt_f32(v: f32) -> String {
    let s = format!("{v:?}");
    if s.contains('.') || s.contains('e') || s.contains("inf") || s.contains("nan") {
        s
    } else {
        format!("{s}.0")
    }
}

pub fn chain(instances: &[Instance], seed: &str, layout: &ParamLayout, stage: Stage) -> String {
    let mut expr = seed.to_string();
    for (index, (block, _)) in instances.iter().enumerate() {
        if block.stage != stage {
            continue;
        }
        let args = args(block, index, layout);
        let call = block.call.replace("{index}", &index.to_string());
        expr = call.replace("{prev}", &expr).replace("{args}", &args);
    }
    expr
}

pub fn cuts(instances: &[Instance], layout: &ParamLayout) -> Vec<String> {
    instances
        .iter()
        .enumerate()
        .filter_map(|(index, (block, _))| {
            let cut = block.cut?;
            Some(cut.replace("{args}", &args(block, index, layout)))
        })
        .collect()
}

/// Scales the SSR record and SSIL's realtime light and response, all taken before the colour blocks
/// run, as the blocks scale the colour.
pub fn reflection_folds(instances: &[Instance], layout: &ParamLayout) -> Vec<String> {
    instances
        .iter()
        .enumerate()
        .filter(|(_, (block, _))| block.stage == Stage::Color)
        .filter_map(|(index, (block, _))| {
            let factor = match block.reflection {
                Reflection::Kept => return None,
                Reflection::Scaled(factor) => factor.replace("{args}", &args(block, index, layout)),
                Reflection::Dropped => "vec3<f32>(0.0)".to_string(),
            };
            // Bound once: a factor may sample textures (`triplanar_detail` three times),
            // and every record reads it.
            Some(format!(
                "let fold_factor_{index} = {factor};\n        \
                 ssr_texels = ssr_surface::scale(ssr_texels, fold_factor_{index});\n        \
                 ssil_realtime *= fold_factor_{index};\n        \
                 ssil_response *= fold_factor_{index};"
            ))
        })
        .collect()
}

pub fn args(block: &Block, index: usize, layout: &ParamLayout) -> String {
    block
        .params
        .iter()
        .map(|p| format!(", {}", arg(block, index, p, layout)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fmt_f32_always_emits_a_float_literal() {
        assert_eq!(fmt_f32(1.0), "1.0");
        assert_eq!(fmt_f32(0.5), "0.5");
        assert_eq!(fmt_f32(16.0), "16.0");
    }
}
