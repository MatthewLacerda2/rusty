//! Which voices get the ears' filters.

use std::cmp::Reverse;
use std::sync::atomic::Ordering;

use super::super::voice::VoiceControl;
use super::filter::VOICES;
use crate::backend::VoiceId;

/// Mark the loudest [`VOICES`] of the 3D, audible voices, and no other. A paused voice
/// takes only a place no playing one wants; a tie keeps the voice already filtered,
/// then the older one.
pub(in crate::device) fn rank<'a>(voices: impl Iterator<Item = (VoiceId, &'a VoiceControl)>) {
    let mut wanting = Vec::new();
    for (id, voice) in voices {
        let audible = voice.gain.get() > 0.0 && voice.spatial_blend.get() > 0.0;
        if audible && voice.is_live() {
            let paused = voice.paused.load(Ordering::Relaxed);
            wanting.push((paused, voice.gain.get(), id, voice));
        } else {
            voice.unfilter();
        }
    }
    wanting.sort_by(|a, b| {
        let held = |v: &VoiceControl| Reverse(v.filtered.load(Ordering::Relaxed));
        let older = || held(a.3).cmp(&held(b.3)).then(a.2.cmp(&b.2));
        let louder = || b.1.total_cmp(&a.1).then_with(older);
        a.0.cmp(&b.0).then_with(louder)
    });
    for (place, (_, _, _, voice)) in wanting.iter().enumerate() {
        voice.filtered.store(place < VOICES, Ordering::Relaxed);
    }
}
