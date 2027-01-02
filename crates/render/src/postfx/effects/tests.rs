use super::*;
use rusty_gpu::frame::graph::FrameResource;

#[test]
fn every_function_has_its_own_slots_in_stage_order() {
    let composite = all().composite();
    for pair in composite.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let key = |p: &Placed<Composite>| (p.function.phase, p.function.order);
        assert!(
            key(a) < key(b),
            "{} and {} share a place",
            a.effect.name,
            b.effect.name
        );
        assert_eq!(
            a.offset + a.function.slots,
            b.offset,
            "slots are packed in order"
        );
    }
    let grade = all().grade();
    for pair in grade.windows(2) {
        assert!(
            pair[0].function.order < pair[1].function.order,
            "grade orders are unique"
        );
        assert_eq!(pair[0].offset + pair[0].function.slots, pair[1].offset);
    }
    assert_eq!(
        all().composite_slots_len(),
        all()
            .composite_slots(&EffectCx {
                post: Default::default(),
                graphics: Default::default(),
                full: true,
            })
            .len()
    );
}

#[test]
fn scene_passes_have_their_own_order_and_a_finishing_pass_runs_last() {
    for ldr in [false, true] {
        let mut orders: Vec<u16> = all()
            .iter()
            .flat_map(|e| e.passes)
            .filter_map(|pass| match *pass {
                Pass::Scene { order, .. } if !ldr => Some(order),
                Pass::Ldr { order, .. } if ldr => Some(order),
                _ => None,
            })
            .collect();
        let all = orders.len();
        orders.sort_unstable();
        orders.dedup();
        assert_eq!(orders.len(), all, "two passes of one kind share an order");
    }
    let ldr = all().ldr_passes();
    let finishing = ldr.iter().position(|p| {
        matches!(
            p,
            Pass::Ldr {
                run: LdrRun::Finish(_),
                ..
            }
        )
    });
    if let Some(at) = finishing {
        assert_eq!(at, ldr.len() - 1, "the finishing pass runs last");
    }
}

#[test]
fn scene_color_names_every_pass_that_redraws_the_scene_and_no_other() {
    let drawn = all().redraws().iter();
    let drawn = drawn.map(|(_, effect, _)| FrameResource::Effect(effect));
    let named: Vec<_> = std::iter::once(FrameResource::SceneColor)
        .chain(drawn)
        .collect();
    assert_eq!(named, crate::postfx::reads::SCENE_COLOR);
}
