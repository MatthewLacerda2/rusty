use glam::Vec3;

use super::*;
use crate::occlusion::Muffle;
use crate::recording::RecordingBackend;
use crate::MixEnv;

fn hard_left() -> (AudioSourceComponent, [f32; 3]) {
    let src = AudioSourceComponent {
        clip: "loop.ogg".to_string(),
        looping: true,
        spatial_blend: 1.0,
        ..Default::default()
    };
    (src, [-0.5, 0.0, 0.0])
}

#[test]
fn default_home_theater_hands_over_the_unshaped_mix() {
    let (backend, rec) = RecordingBackend::new();
    let mut m = AudioMaestro::with_backend(backend);
    assert_eq!(m.speaker_mode(), SpeakerMode::HomeTheater);
    let (src, at) = hard_left();
    m.set_master_volume(0.7);
    m.play_source(1, &src, at, 0);
    let expected = mix::resolve_voice(
        &MixEnv::default(),
        &src,
        1.0,
        Vec3::from(at),
        Muffle::default(),
        None,
    );
    let handed = rec.borrow().current(rec.borrow().last_voice()).unwrap();
    assert_eq!(
        handed,
        expected.with_master(0.7),
        "bit-identical to the pre-#546 fold"
    );
    assert_eq!(handed.pan, -1.0);
}

#[test]
fn headphones_narrow_live_and_new_voices_and_tell_the_bus() {
    let (backend, rec) = RecordingBackend::new();
    let mut m = AudioMaestro::with_backend(backend);
    let (src, at) = hard_left();
    m.play_source(1, &src, at, 0);
    let live = rec.borrow().last_voice();

    m.set_speaker_mode(SpeakerMode::Headphones);
    assert_eq!(rec.borrow().speaker_modes, vec![SpeakerMode::Headphones]);
    let narrowed = rec.borrow().current(live).unwrap();
    assert!(
        narrowed.pan.abs() < 1.0 && narrowed.pan < 0.0,
        "{narrowed:?}"
    );

    let shot = mix::Shot::new("boom.ogg", at);
    m.play_at(&shot, 0, 1);
    let fresh = rec.borrow().current(rec.borrow().last_voice()).unwrap();
    assert_eq!(fresh.pan, narrowed.pan, "a new voice starts narrowed too");
    assert_eq!(
        m.voice_mix(1).unwrap().pan,
        -1.0,
        "stored mix stays unshaped"
    );
}

#[test]
fn tv_leaves_the_voice_mix_to_the_bus() {
    let (backend, rec) = RecordingBackend::new();
    let mut m = AudioMaestro::with_backend(backend);
    let (src, at) = hard_left();
    m.play_source(1, &src, at, 0);
    let voice = rec.borrow().last_voice();
    let before = rec.borrow().current(voice).unwrap();
    m.set_speaker_mode(SpeakerMode::Tv);
    assert_eq!(rec.borrow().current(voice).unwrap(), before);
    assert_eq!(rec.borrow().speaker_modes, vec![SpeakerMode::Tv]);
}

#[test]
fn a_swapped_in_backend_takes_the_current_mode() {
    let mut m = AudioMaestro::default();
    m.set_speaker_mode(SpeakerMode::Tv);
    let (backend, rec) = RecordingBackend::new();
    m.set_backend(backend);
    assert_eq!(rec.borrow().speaker_modes, vec![SpeakerMode::Tv]);
    assert_eq!(m.speaker_mode(), SpeakerMode::Tv);
}

#[test]
fn headphones_3d_hands_over_where_the_source_is_and_leaves_the_pan() {
    let (backend, rec) = RecordingBackend::new();
    let mut m = AudioMaestro::with_backend(backend);
    m.set_speaker_mode(SpeakerMode::Headphones3d);
    // The default listener faces -Z: a source up, to the left and behind.
    let (src, _) = hard_left();
    m.play_source(1, &src, [-1.0, 2.0, 2.0], 0);
    let handed = rec.borrow().current(rec.borrow().last_voice()).unwrap();
    let expected = Vec3::new(-1.0, 2.0, -2.0) / 3.0;
    assert!((handed.direction - expected).length() < 1e-6, "{handed:?}");
    assert!(
        (handed.pan + 1.0 / 3.0).abs() < 1e-6,
        "not narrowed: {handed:?}"
    );
    // Half way into the near field, half way to the centre.
    m.play_source(2, &src, [0.0, 0.25, 0.0], 0);
    let near = rec.borrow().current(rec.borrow().last_voice()).unwrap();
    assert!((near.direction - Vec3::Y * 0.5).length() < 1e-6, "{near:?}");
}
