use super::fade_tests::{rig, sky};

#[test]
fn gpu_a_fade_bakes_each_sky_once_and_leaves_only_the_new_one_resident() {
    let a = sky("held_a.png", [230, 40, 40]);
    let Some(mut rig) = rig(&a) else {
        return;
    };
    let b = sky("held_b.png", [40, 40, 230]);
    assert_eq!(rig.bakes(), 1);
    rig.scene.begin_sky_fade(&b, 1.0);
    assert_eq!(rig.bakes(), 0, "the old cube draws on");
    assert!(!rig.r.gpu_textures.contains_key(b.as_str()), "nor loaded");
    rig.scene.sky_loaded(true);
    assert_eq!(rig.bakes(), 1, "the new sky's");
    for _ in 0..3 {
        rig.scene.tick_sky_fade(0.25);
        assert_eq!(rig.bakes(), 0, "mixed, never baked again");
    }
    assert!(rig.r.gpu_textures.contains_key(a.as_str()));
    rig.scene.tick_sky_fade(0.25);
    assert_eq!(rig.bakes(), 0, "its cube is handed over");
    assert!(!rig.r.gpu_textures.contains_key(a.as_str()), "the old goes");
    assert!(rig.r.sky_fade.is_empty());
    assert_eq!(rig.bakes(), 0);
}
