use super::{AnimatorComponent, Playback};

fn idle() -> AnimatorComponent {
    AnimatorComponent {
        base: Playback {
            current_clip: "Idle".to_string(),
            ..Default::default()
        },
        speed: 1.0,
        is_playing: true,
        ..Default::default()
    }
}

#[test]
fn play_resets_playhead_and_clears_crossfade() {
    let mut anim = idle();
    anim.base.time = 3.0;
    anim.crossfade("Walk".to_string(), 0.5);
    anim.play("Run".to_string());
    assert_eq!(anim.base.current_clip, "Run");
    assert_eq!(anim.base.time, 0.0);
    assert!(anim.is_playing);
    assert!(!anim.is_crossfading());
    assert_eq!(anim.crossfade_weight(), 1.0);
}

#[test]
fn crossfade_to_same_clip_is_a_plain_play() {
    let mut anim = idle();
    anim.base.time = 1.5;
    anim.crossfade("Idle".to_string(), 0.5);
    assert!(!anim.is_crossfading());
    assert_eq!(anim.base.time, 0.0);
}

#[test]
fn zero_duration_crossfade_is_a_plain_play() {
    let mut anim = idle();
    anim.crossfade("Walk".to_string(), 0.0);
    assert!(!anim.is_crossfading());
    assert_eq!(anim.base.current_clip, "Walk");
}

#[test]
fn graph_reference_defaults_to_none_and_round_trips_by_path() {
    // The path reference: absent it stays out of the JSON; set, it round-trips — the path, never
    // the graph contents.
    let anim = AnimatorComponent::default();
    assert_eq!(anim.graph, None);
    assert!(!serde_json::to_string(&anim).unwrap().contains("graph"));

    let mut anim = idle();
    anim.graph = Some("assets/anims/guard.animgraph".to_string());
    let json = serde_json::to_string(&anim).unwrap();
    let back: AnimatorComponent = serde_json::from_str(&json).unwrap();
    assert_eq!(back.graph.as_deref(), Some("assets/anims/guard.animgraph"));
}

/// A re-import replaces the skin in place under the same bone names; the cache measured from the
/// old one must not pose the new one.
#[test]
fn bone_length_cache_follows_a_reimported_skin() {
    use super::BoneLengths;
    use rusty_asset::humanoid::rig_fixture::{rig, Shape, BONES, HIPS};
    use std::borrow::Cow;
    let root = BONES[HIPS].0;
    let short = rig(Shape::default());
    let tall = rig(Shape {
        height: 1.3,
        ..Shape::default()
    });
    assert_eq!(short.names, tall.names, "a re-export keeps the bone names");
    let legs = || {
        let mut lengths = BoneLengths::default();
        lengths
            .set("mixamorig:LeftLeg", 1.2)
            .expect("a valid factor");
        lengths
    };
    let fresh = legs()
        .lengthened(&tall, root)
        .expect("a factor")
        .into_owned();
    let mut lengths = legs();
    lengths.resolve(&short, root);
    let seen = lengths.lengthened(&tall, root).expect("a factor");
    assert_eq!(*seen, fresh, "the old skin's cache posed the new skin");
    lengths.resolve(&tall, root);
    let cached = lengths.lengthened(&tall, root).expect("a factor");
    assert!(matches!(cached, Cow::Borrowed(_)), "resolve re-measures");
    assert_eq!(*cached, fresh);
}
