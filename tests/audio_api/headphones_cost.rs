//! What 32 moving `headphones_3d` voices cost the thread that mixes them, against
//! `headphones`.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "a measurement of real time, run by hand"
)]

use std::time::Instant;

use glam::Vec3;
use rusty::audio::device::capture::{Capture, RATE};
use rusty::audio::device::KiraBackend;
use rusty::audio::mixer::GroupId;
use rusty::audio::{AudioBackend, PlayParams, SpeakerMode, VoiceId, VoiceMix};

const SECONDS: u32 = 20;

/// A tenth of a second of mono noise as a 16-bit WAV.
fn noise() -> String {
    let samples: Vec<i16> = (0..RATE / 10)
        .map(|i| (i * 7919 % 101) as i16 * 32 - 1600)
        .collect();
    let data = samples.len() as u32 * 2;
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + data).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend([16, 0, 0, 0, 1, 0, 1, 0]);
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend([2, 0, 16, 0]);
    wav.extend(b"data");
    wav.extend(data.to_le_bytes());
    wav.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    let path = crate::temp::dir().join("headphones_cost.wav");
    std::fs::write(&path, wav).expect("the clip is written");
    path.to_string_lossy().into_owned()
}

/// Voice `id` on its way round the head.
fn mix(id: u64, tick: u32) -> VoiceMix {
    let (x, z) = (id as f32 + tick as f32 * 0.05).sin_cos();
    VoiceMix {
        gain: 1.0,
        pan: x,
        spatial_blend: 1.0,
        direction: Vec3::new(x, 0.3, z).normalize(),
        speed: 1.0,
        doppler: 1.0,
        paused: false,
        low_pass: 22_000.0,
    }
}

#[test]
// lint: allow(skip) a timing measurement in a release build, run by hand, never a gate
#[ignore = "a release-build measurement, run by hand"]
fn headphones_3d_cost() {
    let clip = noise();
    for mode in [SpeakerMode::Headphones, SpeakerMode::Headphones3d] {
        let mut b = KiraBackend::<Capture>::with_backend(()).expect("the mixer starts");
        b.add_group(GroupId::MASTER, None);
        b.set_speaker_mode(mode);
        for id in 0..32 {
            let params = PlayParams {
                clip: clip.clone(),
                looping: true,
                mix: mix(id, 0),
                group: GroupId::MASTER,
            };
            assert!(b.play(VoiceId(id), &params));
        }
        let start = Instant::now();
        for tick in 0..SECONDS * 60 {
            (0..32).for_each(|id| b.set_mix(VoiceId(id), &mix(id, tick)));
            b.advance(1.0 / 60.0);
        }
        let ms = start.elapsed().as_secs_f64() * 1_000.0 / f64::from(SECONDS);
        println!(
            "{}: {ms:.1} ms of mixing a second of audio, 32 voices",
            mode.name()
        );
    }
}
