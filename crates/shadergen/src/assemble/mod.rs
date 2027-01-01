mod depth;
mod dust;
mod emit;
mod meta;
mod postfx;
pub(crate) mod ui;
mod uv;
pub(crate) mod vertex;

use std::fmt::Write as _;

pub(crate) use emit::Instance;
use emit::{chain, check_params, emit_helpers, emit_params, reflection_folds};

use super::blocks::{find, Stage};
use super::custom;
use super::params::{uniform_decl, ParamLayout};
use super::recipe::{PassKind, ShaderRecipe};
use super::textures;

pub use depth::{CUT_PREPASS, CUT_SHADOW};
pub use dust::DUST_FRAGMENT;
pub use meta::{META_FRAGMENT, META_VERTEX};

/// `shader.wgsl`'s last line of `surface_color`, character for character: it fogs and
/// composites last, so an authored look is fogged and blended like any surface.
const SURFACE_RETURN: &str =
    "return transparent::composite(lighting_color, base_color.a, env_brdf, in.world_position, N, in.clip_position.xy, in.instance.y);";

/// Shadows `in` with the facing-corrected normal the surface is shaded with, so a rim on
/// a two-sided face seen from behind belongs to the face the viewer sees.
const FACED_IN: &str = "{\n        projection_normal = normalize(in.world_normal);\n        var in = in;\n        in.world_normal = geometric;\n        ";

pub fn assemble(recipe: &ShaderRecipe, surface_base: &str) -> Result<String, String> {
    assemble_with_params(recipe, surface_base).map(|(wgsl, _)| wgsl)
}

pub fn assemble_with_params(
    recipe: &ShaderRecipe,
    surface_base: &str,
) -> Result<(String, ParamLayout), String> {
    let resolved = resolve(recipe)?;
    let layout = ParamLayout::from_instances(recipe.pass, &resolved)?;
    let wgsl = match recipe.pass {
        PassKind::Surface => assemble_surface(recipe, &resolved, &layout, surface_base)?,
        PassKind::Postfx => postfx::assemble(recipe, &resolved, &layout),
        PassKind::Ui => ui::assemble(recipe, &resolved, &layout, surface_base)?,
    };
    Ok((wgsl, layout))
}

fn resolve(recipe: &ShaderRecipe) -> Result<Vec<Instance<'_>>, String> {
    recipe
        .blocks
        .iter()
        .enumerate()
        .map(|(index, sel)| {
            let block = find(recipe.pass, &sel.id)
                .ok_or_else(|| format!("unknown {} block: {}", recipe.pass.name(), sel.id))?;
            check_params(block, sel, index)?;
            Ok((block, sel))
        })
        .collect()
}

/// What sits above the base: the blocks' bindings, params and helpers.
fn additions(
    recipe: &ShaderRecipe,
    resolved: &[Instance],
    layout: &ParamLayout,
    base: &str,
) -> String {
    let mut additions = String::new();
    let _ = writeln!(
        additions,
        "\n// ---- authored surface blocks ({}) ----",
        recipe.name
    );
    if !layout.params.is_empty() {
        additions.push_str(&uniform_decl());
    }
    for slot in textures::SLOTS {
        let sampled = |(b, _): &Instance| b.textures.contains(&slot.name);
        if resolved.iter().any(sampled) || custom::samples(resolved, slot) {
            additions.push_str(&textures::decl(slot));
        }
    }
    additions.push_str(meta::EYE);
    additions.push_str(dust::state(resolved));
    emit_params(&mut additions, resolved, layout);
    emit_helpers(&mut additions, resolved);
    custom::emit(&mut additions, resolved, layout, base);
    additions
}

fn assemble_surface(
    recipe: &ShaderRecipe,
    resolved: &[Instance],
    layout: &ParamLayout,
    base: &str,
) -> Result<String, String> {
    if !base.contains(SURFACE_RETURN) {
        return Err("surface base shader is missing the expected final-return splice point".into());
    }

    let additions = additions(recipe, resolved, layout, base);
    let folded = chain(resolved, "lighting_color", layout, Stage::Color);
    let mut new_return = String::from(FACED_IN);
    for fold in reflection_folds(resolved, layout) {
        let _ = write!(new_return, "{fold}\n        ");
    }
    let (opening, folded, composited) = custom::folded(resolved, folded, SURFACE_RETURN);
    new_return.push_str(&opening);
    let (keeping, folded) = dust::kept(resolved, folded);
    new_return.push_str(&keeping);
    new_return.push_str(&composited.replace("lighting_color", &folded));
    new_return.push_str("\n    }");

    let header = format!(
        "// {name}.wgsl — authored surface variant, assembled from {n} block(s).\n\
         // Base: the forward/surface pass; lighting kept verbatim, the look varied by\n\
         // the blocks folded into the final color, the UVs or the vertex hook.\n",
        name = recipe.name,
        n = resolved.len()
    );

    let body = uv::splice(&base.replace(SURFACE_RETURN, &new_return), resolved, layout)?;
    let body = vertex::splice(&body, resolved, layout)?;
    let body = depth::ssr_surface(&body, resolved, layout)?;
    let body = custom::unlit(&body, resolved)?;
    let (imports, body) = hoist_imports(&body);
    let depth = depth::entry_points(resolved, layout);
    let baked = meta::entry_points(resolved, layout);
    let dust = dust::entry_point(resolved, layout);
    let behind = layout.behind().map_or("", |_| custom::IMPORT);
    let import = [meta::IMPORT, dust::import(resolved), behind].concat();
    Ok(format!(
        "{header}{imports}{import}{additions}\n{body}{depth}{baked}{dust}"
    ))
}

/// naga_oil resolves an imported name only on lines after its `#import`, and the blocks'
/// helpers sit above the base, so the base's imports lead the variant.
fn hoist_imports(base: &str) -> (String, String) {
    let (imports, rest): (Vec<&str>, Vec<&str>) = base
        .split_inclusive('\n')
        .partition(|line| line.starts_with("#import"));
    (imports.concat(), rest.concat())
}

#[cfg(test)]
mod tests;
