use serde_json::{json, Value};

use rusty_components::{
    AudioPortalComponent, AudioSourceComponent, ReverbZoneComponent, SoundZoneComponent,
};

pub(crate) fn audio_value(a: &AudioSourceComponent) -> Value {
    json!({
        "clip": a.clip,
        "volume": a.volume,
        "loop": a.looping,
        "play_on_start": a.play_on_start,
        "is_time_scaled": a.is_time_scaled,
        "spatial_blend": a.spatial_blend,
        "initial_distance": a.initial_distance,
        "final_distance": a.final_distance,
        "output_group": a.output_group,
        "occlusion_enabled": a.occlusion_enabled,
        "doppler_level": a.doppler_level,
    })
}

pub(crate) fn audio_portal_value(p: &AudioPortalComponent) -> Value {
    json!({
        "open": p.open,
        "center": super::vec3(p.center),
        "size": super::vec3(p.size),
    })
}

pub(crate) fn sound_zone_value(z: &SoundZoneComponent) -> Value {
    json!({
        "active": z.active,
        "center": super::vec3(z.center),
        "size": super::vec3(z.size),
    })
}

pub(crate) fn reverb_zone_value(z: &ReverbZoneComponent) -> Value {
    let p = z.params;
    json!({
        "min_distance": z.min_distance,
        "max_distance": z.max_distance,
        "preset": z.preset.name(),
        "decay_time": p.decay_time,
        "pre_delay": p.pre_delay,
        "damping": p.damping,
        "wet": p.wet,
    })
}

super::fields::snapshot! {
    AudioPortalComponent => audio_portal_value,
    AudioSourceComponent => audio_value,
    ReverbZoneComponent => reverb_zone_value,
    SoundZoneComponent => sound_zone_value,
}
