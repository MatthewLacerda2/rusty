//! `headphones_3d` on the samples the device renders.

use glam::Vec3;

use crate::device::backend::backend_tests::{flat, rig};
use crate::device::capture::{Capture, RATE};
use crate::device::decode::CachedClip;
use crate::device::KiraBackend;
use crate::{AudioBackend, PlayParams, SpeakerMode, VoiceId, VoiceMix};

pub(super) const LEFT: Vec3 = Vec3::NEG_X;
pub(super) const AHEAD: Vec3 = Vec3::Z;

pub(super) fn at(direction: Vec3) -> VoiceMix {
    VoiceMix {
        spatial_blend: 1.0,
        direction,
        ..VoiceMix::FLAT
    }
}

pub(super) fn phones(samples: &[f32]) -> KiraBackend<Capture> {
    let mut b = rig(samples);
    b.set_speaker_mode(SpeakerMode::Headphones3d);
    b
}

pub(super) fn play(b: &mut KiraBackend<Capture>, id: u64, mix: VoiceMix, looping: bool) {
    let params = PlayParams {
        mix,
        looping,
        ..flat("clip")
    };
    assert!(b.play(VoiceId(id), &params));
}

/// What a click from `direction` sounds like in each ear.
fn click(direction: Vec3) -> (Vec<f32>, Vec<f32>) {
    let mut samples = vec![0.0; 512];
    samples[0] = 0.25;
    let mut b = phones(&samples);
    play(&mut b, 1, at(direction), false);
    b.device().render(512).into_iter().unzip()
}

fn energy(ear: &[f32]) -> f32 {
    ear.iter().map(|x| x * x).sum()
}

fn onset(ear: &[f32]) -> usize {
    let peak = ear.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    ear.iter().position(|x| x.abs() > peak * 0.2).unwrap()
}

fn difference(a: &[f32], b: &[f32]) -> f32 {
    let apart: Vec<f32> = a.iter().zip(b).map(|(a, b)| a - b).collect();
    energy(&apart) / energy(a)
}

#[test]
fn a_source_on_the_left_reaches_the_left_ear_first_and_louder() {
    let (l, r) = click(LEFT);
    assert!(onset(&l) + 20 < onset(&r), "{} {}", onset(&l), onset(&r));
    assert!(
        energy(&l) > energy(&r) * 4.0,
        "{} {}",
        energy(&l),
        energy(&r)
    );
    let (right_l, right_r) = click(Vec3::X);
    assert_eq!((right_l, right_r), (r, l), "the other side is its mirror");
}

#[test]
fn behind_and_above_differ_from_ahead_and_centred_is_equal_in_both() {
    let (ahead, other) = click(AHEAD);
    assert_eq!(ahead, other);
    for direction in [Vec3::NEG_Z, Vec3::Y] {
        let (l, r) = click(direction);
        assert_eq!(l, r, "{direction}");
        let apart = difference(&ahead, &l);
        assert!(apart > 0.1, "{direction} is told from ahead: {apart}");
    }
    let (l, r) = click(Vec3::ZERO);
    assert_eq!(
        (l[0], r[0], energy(&l[1..])),
        (0.25, 0.25, 0.0),
        "at the ear"
    );
}

#[test]
fn a_2d_voice_and_the_other_modes_play_what_they_did() {
    let tone: Vec<f32> = (0..64).map(|i| (i as f32 * 0.7).sin() * 0.5).collect();
    let two_d = VoiceMix {
        pan: -0.4,
        direction: LEFT,
        ..VoiceMix::FLAT
    };
    let spatial = VoiceMix {
        spatial_blend: 1.0,
        ..two_d
    };
    let cases = [
        (SpeakerMode::Headphones3d, two_d),
        (SpeakerMode::HomeTheater, spatial),
    ];
    for (mode, mix) in cases {
        let mut b = rig(&tone);
        b.set_speaker_mode(mode);
        play(&mut b, 1, mix, false);
        let heard = b.device().render(64);
        let panned: Vec<_> = tone.iter().map(|x| (*x, x * 0.6)).collect();
        assert_eq!(heard, panned, "{mode:?}");
    }
}

#[test]
fn a_stereo_clip_is_made_mono_before_the_ears() {
    let mut b = phones(&[]);
    let left_only = [0.25, 0.0].repeat(512);
    b.cache()
        .insert("clip", CachedClip::new(2, RATE, left_only));
    play(&mut b, 1, at(AHEAD), false);
    let (l, r): (Vec<f32>, Vec<f32>) = b.device().render(512).into_iter().unzip();
    assert_eq!(l, r);
    assert!(energy(&l) > 0.0);
}
