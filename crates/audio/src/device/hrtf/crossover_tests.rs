//! Voices moving, crossing over and ending in `headphones_3d`, on the rendered samples.

use glam::Vec3;

use super::filter_tests::{at, phones, play, AHEAD, LEFT};
use crate::device::backend::backend_tests::{flat, rig};
use crate::device::capture::RATE;
use crate::device::decode::CachedClip;
use crate::{AudioBackend, PlayParams, SpeakerMode, VoiceId, VoiceMix};

/// A 500 Hz tone, whole cycles long.
fn hum(level: f32) -> Vec<f32> {
    let step = std::f32::consts::TAU / 96.0;
    (0..96).map(|i| (i as f32 * step).sin() * level).collect()
}

fn jump(out: &[(f32, f32)]) -> f32 {
    let apart = |a: f32, b: f32| (b - a).abs();
    out.windows(2)
        .map(|w| apart(w[0].0, w[1].0).max(apart(w[0].1, w[1].1)))
        .fold(0.0, f32::max)
}

/// The steepest the hum gets from any one place, so a step stands out of it.
fn steady() -> f32 {
    let places = (0..16).map(|i| {
        let (x, z) = (i as f32 * std::f32::consts::TAU / 16.0).sin_cos();
        let mut b = phones(&hum(0.25));
        play(&mut b, 1, at(Vec3::new(x, 0.0, z)), true);
        b.device().render(1024);
        jump(&b.device().render(1024))
    });
    places.fold(0.0, f32::max)
}

#[test]
fn a_source_circling_the_head_has_no_step() {
    let mut b = phones(&hum(0.25));
    play(&mut b, 1, at(AHEAD), true);
    let mut out = b.device().render(800);
    // Once round in half a second, retuned at each 60 Hz tick.
    for tick in 0..=30 {
        let (x, z) = (tick as f32 * std::f32::consts::TAU / 30.0).sin_cos();
        b.set_mix(VoiceId(1), &at(Vec3::new(x, 0.0, z)));
        out.extend(b.device().render(800));
    }
    let (round, still) = (jump(&out[800..]), steady());
    assert!(round < still * 1.2, "{round} against {still}");
}

#[test]
fn only_the_loudest_voices_are_filtered_and_a_voice_crosses_over_without_a_click() {
    let mut b = phones(&[]);
    b.cache()
        .insert("clip", CachedClip::new(1, RATE, hum(0.01)));
    let quiet = VoiceMix {
        gain: 0.5,
        pan: -1.0,
        ..at(LEFT)
    };
    play(&mut b, 0, quiet, true);
    b.device().render(1024);
    let right = |out: &[(f32, f32)]| out.iter().fold(0.0f32, |m, f| m.max(f.1.abs()));
    assert!(
        right(&b.device().render(960)) > 1e-4,
        "filtered: the far ear hears"
    );
    // 32 louder voices, silent in the mix: their pan and gain are full, their clip is not.
    b.cache()
        .insert("still", CachedClip::new(1, RATE, vec![0.0; 96]));
    for id in 1..=32 {
        let params = PlayParams {
            mix: at(AHEAD),
            looping: true,
            ..flat("still")
        };
        assert!(b.play(VoiceId(id), &params));
    }
    let out = b.device().render(RATE as usize / 4);
    assert!(jump(&out) < 0.0015, "no click as it leaves: {}", jump(&out));
    assert_eq!(right(&out[out.len() - 960..]), 0.0, "panned: hard left");
    b.stop(VoiceId(7));
    b.advance(0.0);
    let back = b.device().render(RATE as usize / 4);
    assert!(
        jump(&back) < 0.0015,
        "no click as it joins: {}",
        jump(&back)
    );
    assert!(right(&back[back.len() - 960..]) > 1e-4, "filtered again");
}

#[test]
fn a_change_of_speaker_mode_while_playing_does_not_click() {
    let mut b = rig(&hum(0.5));
    play(&mut b, 1, at(LEFT), true);
    let mut out = b.device().render(1000);
    let modes = [SpeakerMode::Headphones3d, SpeakerMode::Headphones];
    for mode in modes.into_iter().chain(modes) {
        b.set_speaker_mode(mode);
        out.extend(b.device().render(5000));
    }
    // The hum alone climbs 0.033 a sample, the near ear's boost about twice that.
    assert!(jump(&out) < 0.09, "{}", jump(&out));
}

#[test]
fn a_pause_leaves_no_tail_and_a_one_shot_ends_after_the_far_ear() {
    let mut samples = vec![0.0; 16];
    samples[15] = 0.25;
    let mut b = phones(&samples);
    play(&mut b, 1, at(LEFT), false);
    let out = b.device().render(128);
    assert!(
        out[16..].iter().any(|f| f.1 != 0.0),
        "heard past the clip's end"
    );
    b.device().render(512);
    assert!(!b.is_live(VoiceId(1)));

    let mut b = phones(&hum(0.5));
    play(&mut b, 1, at(LEFT), true);
    b.device().render(1024);
    let paused = VoiceMix {
        paused: true,
        ..at(Vec3::X)
    };
    b.set_mix(VoiceId(1), &paused);
    assert_eq!(b.device().render(512), vec![(0.0, 0.0); 512]);
    b.set_mix(VoiceId(1), &at(Vec3::X));
    let first = b.device().render(8);
    assert!(
        first.iter().all(|f| f.0.abs() < 1e-3),
        "far ear still: {first:?}"
    );
}

#[test]
fn a_loud_direction_stays_under_full_scale() {
    let mut b = phones(&hum(1.0));
    play(&mut b, 1, at(LEFT), true);
    play(&mut b, 2, at(LEFT), true);
    let out = b.device().render(4096);
    let peak = out
        .iter()
        .fold(0.0f32, |m, f| m.max(f.0.abs()).max(f.1.abs()));
    assert!(peak <= 1.0 && peak > 0.9, "{peak}");
}
