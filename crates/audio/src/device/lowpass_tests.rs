use std::f32::consts::TAU;

use crate::backend::{AudioBackend, PlayParams, VoiceId, VoiceMix};
use crate::device::backend::backend_tests::{flat, rig};
use crate::device::capture::RATE;
use crate::occlusion::{Muffle, WALL_LOSS};

/// `frames` of a `hz` sine at amplitude 0.5.
fn sine(hz: f32, frames: usize) -> Vec<f32> {
    let w = TAU * hz / RATE as f32;
    (0..frames).map(|i| 0.5 * (w * i as f32).sin()).collect()
}

fn peak(hz: f32, loss: f32) -> (f32, Vec<(f32, f32)>) {
    let tone = sine(hz, RATE as usize);
    let mut b = rig(&tone);
    let muffle = Muffle::by(loss);
    let mix = VoiceMix {
        gain: muffle.gain(),
        low_pass: muffle.cutoff(),
        ..VoiceMix::FLAT
    };
    let params = PlayParams {
        mix,
        looping: true,
        ..flat("clip")
    };
    assert!(b.play(VoiceId(1), &params));
    let out = b.device().render(4_800);
    let settled = &out[2_400..];
    (settled.iter().map(|f| f.0.abs()).fold(0.0, f32::max), out)
}

#[test]
fn an_unoccluded_voice_is_bit_identical_to_its_clip() {
    let (_, out) = peak(5_000.0, 0.0);
    let tone = sine(5_000.0, 64);
    let left: Vec<f32> = out[..64].iter().map(|f| f.0).collect();
    assert_eq!(left, tone);
}

#[test]
fn a_wall_muffles_the_highs_and_keeps_the_lows() {
    let (high, _) = peak(8_000.0, WALL_LOSS);
    let (low, _) = peak(100.0, WALL_LOSS);
    assert!(high < 0.01, "8 kHz through the wall: {high}");
    assert!(
        low > 0.5 * 0.35 * 0.9,
        "100 Hz keeps its (attenuated) level: {low}"
    );
    assert!(low < 0.5 * 0.35 * 1.01, "and is attenuated: {low}");
}
