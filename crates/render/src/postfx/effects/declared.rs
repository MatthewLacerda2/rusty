//! The chain's steps in the order `post_fx` runs them, and its row derived from them.

use super::completeness::{Layers, PassUse};
use super::layout::sorted;
use super::{LdrRun, Pass, PostEffect, POST_EFFECTS};
use crate::draw::graph::{Access, FrameResource, FrameResource::*};
use crate::postfx::reads::SCENE_COLOR;
use std::sync::LazyLock;

/// Reads as this frame's: a `last` read is the chain's own, held by the completeness gate.
#[derive(Debug)]
pub(crate) struct ChainStep {
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "named by the order check's messages")
    )]
    pub list: &'static str,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "named by the order check's messages")
    )]
    pub name: &'static str,
    pub reads: Vec<FrameResource>,
    pub writes: Vec<FrameResource>,
}

const SCENE_LIST: &str = "POST_EFFECTS' scene passes";
const LDR_LIST: &str = "POST_EFFECTS' LDR passes";
const RUN: &str = "PostFx::run";

/// A finishing pass and the copy end it: either may draw.
pub(crate) fn chain() -> &'static [ChainStep] {
    static CHAIN: LazyLock<Vec<ChainStep>> = LazyLock::new(|| {
        let finishes = |p: &Pass| {
            matches!(
                p,
                Pass::Ldr {
                    run: LdrRun::Finish(_),
                    ..
                }
            )
        };
        let ldr = sorted(true);
        let (finishing, ldr): (Vec<_>, Vec<_>) = ldr.into_iter().partition(|(_, p)| finishes(p));
        let mut steps: Vec<ChainStep> = sorted(false).into_iter().map(pass(SCENE_LIST)).collect();
        steps.push(composite());
        steps.extend(ldr.into_iter().chain(finishing).map(pass(LDR_LIST)));
        steps.push(step(RUN, "copy", vec![Ldr], vec![ChainOutput]));
        steps
    });
    &CHAIN
}

fn pass(list: &'static str) -> impl Fn((&'static PostEffect, &'static Pass)) -> ChainStep {
    move |(effect, pass)| {
        let t = pass.touches();
        step(list, effect.name, t.reads.to_vec(), t.writes.to_vec())
    }
}

fn composite() -> ChainStep {
    let mut reads = SCENE_COLOR.to_vec();
    reads.extend([SceneDepth, Environment]);
    let functions = POST_EFFECTS.iter().flat_map(|e| e.composite);
    reads.extend(functions.flat_map(|c| c.reads.iter().copied()));
    step(RUN, "composite", reads, vec![Ldr, ChainOutput])
}

fn step(
    list: &'static str,
    name: &'static str,
    reads: Vec<FrameResource>,
    writes: Vec<FrameResource>,
) -> ChainStep {
    ChainStep {
        list,
        name,
        reads,
        writes,
    }
}

/// Every read no earlier step wrote, and every write.
pub(crate) fn access() -> Access {
    static UNION: LazyLock<(Vec<FrameResource>, Vec<FrameResource>)> = LazyLock::new(|| {
        let (mut reads, mut writes) = (Vec::new(), Vec::new());
        for step in chain() {
            for &r in &step.reads {
                if !writes.contains(&r) && !reads.contains(&r) {
                    reads.push(r);
                }
            }
            for &w in &step.writes {
                if !writes.contains(&w) {
                    writes.push(w);
                }
            }
        }
        (reads, writes)
    });
    Access {
        reads: &UNION.0,
        writes: &UNION.1,
        uploads: &[],
    }
}

pub(crate) fn pass_uses() -> Vec<PassUse> {
    let names = |list: &[FrameResource]| list.iter().map(|r| format!("{r:?}")).collect();
    let uses = POST_EFFECTS
        .iter()
        .flat_map(|e| e.passes.iter().map(move |p| (e, p)));
    uses.map(|(e, p)| {
        let (t, scene) = (p.touches(), matches!(p, Pass::Scene { .. }));
        let order = match p {
            Pass::Scene { order, .. } | Pass::Ldr { order, .. } => order,
        };
        PassUse {
            effect: e.name.into(),
            pass: format!("{} pass {order}", if scene { "scene" } else { "LDR" }),
            scene,
            reads: names(t.reads),
            last: names(t.last),
            writes: names(t.writes),
        }
    })
    .collect()
}

pub(crate) fn undeclared(l: &Layers) -> Vec<String> {
    let effect = |r: &str| {
        Some(
            r.strip_prefix("Effect(\"")?
                .strip_suffix("\")")?
                .to_string(),
        )
    };
    let mut problems = Vec::new();
    for p in &l.passes {
        let (name, pass) = (&p.effect, &p.pass);
        let at = format!("`{name}`'s {pass}");
        let own = format!("Effect(\"{name}\")");
        if p.writes.is_empty() {
            problems.push(format!(
                "{at} declares no writes: list what it draws in its `Touches`"
            ));
        } else if p.scene && !p.writes.contains(&own) {
            problems.push(format!(
                "{at} does not write its own targets: add `{own}` to its writes"
            ));
        }
        for other in p
            .writes
            .iter()
            .filter_map(|w| effect(w))
            .filter(|o| o != name)
        {
            problems.push(format!(
                "{at} writes `{other}`'s targets: an effect writes only its own (`{own}`)"
            ));
        }
        let named = p.reads.iter().chain(&p.last).chain(&p.writes);
        for e in named.filter_map(|r| effect(r)) {
            if !l.render.iter().any(|(n, ..)| *n == e) {
                problems.push(format!(
                    "{at} names `{e}`, which render::postfx::effects lacks"
                ));
            }
        }
        for last in p.last.iter().filter(|r| !p.writes.contains(r)) {
            problems.push(format!(
                "{at} reads {last} as last frame's but never writes it: a history is read, \
                 then written for the next frame"
            ));
        }
    }
    problems
}
