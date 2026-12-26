use super::wood::{eye, wood, Pair};
use rusty_components::LodFadeMode;

#[test]
fn gpu_a_still_wood_draws_no_shadow_and_a_walk_only_what_changed() {
    let Some(mut pair) = Pair::new() else {
        return;
    };
    let wood = wood(10, LodFadeMode::None);
    let [first, _] = pair.frame("the first frame", &wood.scene, &eye(2.0));
    assert!(first.shadow_draws > 0, "{first:?}");
    let [still, each] = pair.frame("still", &wood.scene, &eye(2.0));
    assert_eq!((still.shadow_draws, still.shadow_cull_tested), (0, 0));
    assert!(
        each.shadow_draws > 0 && each.shadow_cull_tested > 100,
        "{each:?}"
    );
    let (mut tested, mut changes) = ([0; 2], 0);
    for step in 1..60 {
        let eye = eye(2.0 - step as f32 * 0.25);
        let [kept, each] = pair.frame(&format!("step {step}"), &wood.scene, &eye);
        tested[0] += kept.shadow_cull_tested;
        tested[1] += each.shadow_cull_tested;
        changes += u32::from(kept.shadow_draws > 0);
        assert!(
            kept.shadow_cull_tested <= each.shadow_cull_tested + 40,
            "step {step} costs more: {kept:?}, {each:?}"
        );
    }
    eprintln!("[kept shadows] casters tested {tested:?}, {changes} of 59 frames drew");
    assert!(changes > 10, "the walk changes levels: {changes}");
    assert!(tested[0] * 3 < tested[1], "{tested:?}");
}

#[test]
fn gpu_a_cross_fade_casts_each_frame_and_goes_back_to_the_layers() {
    let Some(mut pair) = Pair::new() else {
        return;
    };
    let wood = wood(6, LodFadeMode::CrossFade);
    pair.frame("the first frame", &wood.scene, &eye(2.0));
    let (mut fading, mut settled) = (0, 0);
    for step in 0..80 {
        let eye = eye(2.0 + step as f32 * 0.5);
        pair.frame(&format!("step {step}"), &wood.scene, &eye);
        let [still, _] = pair.frame(&format!("step {step}, still"), &wood.scene, &eye);
        match still.shadow_draws {
            0 => settled += 1,
            _ => fading += 1,
        }
    }
    assert!(
        fading > 5 && settled > 5,
        "fading {fading}, settled {settled}"
    );
}

/// Every tree changes level at once, over and over.
#[test]
fn gpu_a_zoom_and_a_jump_draw_the_layers_whole() {
    let Some(mut pair) = Pair::new() else {
        return;
    };
    let wood = wood(12, LodFadeMode::None);
    for (step, fov) in [60.0, 45.0, 20.0, 8.0, 30.0, 60.0, 90.0]
        .into_iter()
        .enumerate()
    {
        let mut eye = eye(2.0 - (step % 3) as f32 * 20.0);
        eye.fov = fov;
        pair.frame(&format!("fov {fov}"), &wood.scene, &eye);
    }
}
