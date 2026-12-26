use super::look::Look;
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

/// A far picture turns to the light; the near crown dissolves, then sways.
#[test]
fn gpu_a_cut_of_its_own_is_kept_unless_the_clock_moves_it() {
    let Some(mut pair) = Pair::new() else {
        return;
    };
    let [picture, dissolve, sway] = ["impostor", "dissolve", "plant_sway"].map(Look::bake);
    let mut wood = wood(4, LodFadeMode::None);
    wood.wear("far", &picture);
    wood.wear("leaves", &dissolve);
    pair.frame("the first frame", &wood.scene, &eye(2.0));
    let [still, each] = pair.frame("still", &wood.scene, &eye(2.0));
    assert_eq!(still.shadow_draws, 0, "{still:?}");
    assert!(each.shadow_draws > 0, "{each:?}");
    for amount in [0.4, 0.7] {
        let leaves = wood.scene.materials.get_mut("leaves").unwrap();
        leaves
            .shader_params
            .insert("dissolve.amount".into(), vec![amount]);
        let [cut, _] = pair.frame("dissolving", &wood.scene, &eye(2.0));
        assert!(cut.shadow_draws > 0, "{cut:?}");
    }
    for step in 0..12 {
        let at = eye(2.0 + step as f32 * 2.0);
        pair.frame(&format!("step {step}"), &wood.scene, &at);
    }
    wood.wear("leaves", &sway);
    for time in [0.3, 0.8, 1.1] {
        wood.scene.shader_time = time;
        let [kept, _] = pair.frame("swaying", &wood.scene, &eye(2.0));
        assert!(kept.shadow_draws > 0, "{kept:?}");
    }
}

/// By a zoom and a jump, then by an edit under a still eye, whose cascades stand.
#[test]
fn gpu_every_tree_changing_level_at_once_draws_the_layers_whole() {
    let Some(mut pair) = Pair::new() else {
        return;
    };
    // Past the patches a layer takes, then past the boxes a frame does.
    for side in [8, 12] {
        let mut wood = wood(side, LodFadeMode::None);
        for (z, fov) in [(-18.0, 8.0), (2.0, 90.0), (2.0, 60.0)] {
            let mut eye = eye(z);
            eye.fov = fov;
            pair.frame(&format!("fov {fov}"), &wood.scene, &eye);
        }
        for height in [0.9, 0.04, 0.9] {
            for &tree in &wood.trees {
                let mut lod = wood.scene.world.lod_group_mut(tree).unwrap();
                lod.levels[0].screen_height = height;
            }
            pair.frame(&format!("LOD0 to {height}"), &wood.scene, &eye(2.0));
        }
    }
}
