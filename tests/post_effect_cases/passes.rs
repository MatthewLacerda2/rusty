//! The completeness gate's pass-declaration cases: a pass that writes nothing, a scene
//! pass that skips its own targets, a write of another effect's, an effect that does
//! not exist, and a history read never written.
//!
//! guards: crates/render/src/postfx/

use super::engine;
use rusty::render::postfx::completeness::{check, Layers, PassUse};

fn pass<'a>(l: &'a mut Layers, effect: &str, scene: bool) -> &'a mut PassUse {
    let found = l
        .passes
        .iter_mut()
        .find(|p| p.effect == effect && p.scene == scene);
    found.unwrap_or_else(|| panic!("`{effect}` has a pass of that kind"))
}

#[test]
fn every_pass_declares_what_it_touches() {
    let l = engine();
    let effects = |scene: bool| l.passes.iter().filter(move |p| p.scene == scene).count();
    assert_eq!(
        (effects(true), effects(false)),
        (6, 3),
        "every pass is listed"
    );
    let problems = check(&l);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn a_pass_with_a_missing_or_wrong_declaration_is_flagged() {
    let mut l = engine();
    pass(&mut l, "fxaa", false).writes.clear();
    pass(&mut l, "bloom", true).writes = vec!["SceneColor".into()];
    pass(&mut l, "lens_flare", true)
        .writes
        .push("Effect(\"bloom\")".into());
    pass(&mut l, "motion_blur", true)
        .reads
        .push("Effect(\"blur\")".into());
    pass(&mut l, "taa", true)
        .writes
        .retain(|w| w != "Effect(\"taa\")");
    let problems = check(&l).join("\n");
    for needle in [
        "`fxaa`'s LDR pass 20 declares no writes",
        "`bloom`'s scene pass 40 does not write its own targets",
        "`lens_flare`'s scene pass 50 writes `bloom`'s targets",
        "`motion_blur`'s scene pass 20 names `blur`, which render::postfx::effects lacks",
        "`taa`'s scene pass 15 reads Effect(\"taa\") as last frame's but never writes it",
    ] {
        assert!(
            problems.contains(needle),
            "not flagged: {needle}\n{problems}"
        );
    }
}
