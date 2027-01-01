//! Audio authoring ops (Unity's *Add Component › Audio*): the audio source, the
//! portal, the reverb zone and the sound zone, and the scene's own setting.

pub mod portal;
pub mod reverb_zone;
pub mod sound_zone;
pub mod source;

use rusty_core::settings::audio::Propagation;

pub fn set_room_reverb(scene: &mut rusty_scene::Scene, on: bool) {
    scene.room_reverb = on;
}

/// `None`: the game's.
pub fn set_sound_propagation(scene: &mut rusty_scene::Scene, mode: Option<Propagation>) {
    scene.sound_propagation = mode;
}
