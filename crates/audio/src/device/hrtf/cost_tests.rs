//! What 32 moving voices cost the thread that mixes them.

use std::time::Instant;

use glam::Vec3;

use crate::device::backend::backend_tests::{flat, rig};
use crate::device::capture::RATE;
use crate::device::decode::CachedClip;
use crate::{AudioBackend, PlayParams, SpeakerMode, VoiceId, VoiceMix};

#[test]
// lint: allow(skip) a timing measurement in a release build, run by hand, never a gate
#[ignore = "a release-build measurement, run by hand"]
fn headphones_3d_cost() {
    const SECONDS: usize = 20;
    for mode in [SpeakerMode::Headphones, SpeakerMode::Headphones3d] {
        let mut b = rig(&[]);
        let noise = (0..4_800).map(|i| ((i * 7919) % 101) as f32 / 1_000.0 - 0.05);
        b.cache()
            .insert("clip", CachedClip::new(1, RATE, noise.collect::<Vec<_>>()));
        b.set_speaker_mode(mode);
        let at = |id: u64, tick: usize| {
            let (x, z) = (id as f32 + tick as f32 * 0.05).sin_cos();
            VoiceMix {
                spatial_blend: 1.0,
                direction: Vec3::new(x, 0.3, z).normalize(),
                pan: x,
                ..VoiceMix::FLAT
            }
        };
        for id in 0..32 {
            let params = PlayParams {
                mix: at(id, 0),
                looping: true,
                ..flat("clip")
            };
            assert!(b.play(VoiceId(id), &params));
        }
        let start = Instant::now();
        for tick in 0..SECONDS * 60 {
            (0..32).for_each(|id| b.set_mix(VoiceId(id), &at(id, tick)));
            b.device().render(RATE as usize / 60);
        }
        let ms = start.elapsed().as_secs_f64() * 1_000.0 / SECONDS as f64;
        println!(
            "{}: {ms:.1} ms of mixing a second of audio, 32 voices",
            mode.name()
        );
    }
}
