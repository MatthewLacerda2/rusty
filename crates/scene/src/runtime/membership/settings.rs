//! The settings that are a scene's own while it is active: the World holds the active one's.

use glam::Vec3;

use crate::Scene;

/// `Serialize` for `io::edited`'s fingerprint, never written to a file.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct SceneSettings {
    pub skybox_path: String,
    pub skybox: crate::SkyboxSettings,
    pub ambient_color: Vec3,
    pub ambient_intensity: f32,
    pub ambient: crate::AmbientSettings,
    pub nav_settings: crate::nav_settings::NavMeshSettings,
    pub fog: crate::FogSettings,
    pub sky: crate::SkySettings,
    pub lighting_settings: crate::lighting::LightingSettings,
    pub room_reverb: bool,
    pub sound_propagation: Option<rusty_core::settings::audio::Propagation>,
}

impl Scene {
    pub fn settings(&self) -> SceneSettings {
        SceneSettings {
            skybox_path: self.skybox_path.clone(),
            skybox: self.skybox,
            ambient_color: self.ambient_color,
            ambient_intensity: self.ambient_intensity,
            ambient: self.ambient,
            nav_settings: self.nav_settings.clone(),
            fog: self.fog,
            sky: self.sky,
            lighting_settings: self.lighting_settings,
            room_reverb: self.room_reverb,
            sound_propagation: self.sound_propagation,
        }
    }

    pub(super) fn put_settings(&mut self, settings: SceneSettings) {
        self.end_sky_fade();
        self.skybox_path = settings.skybox_path;
        self.skybox = settings.skybox;
        self.ambient_color = settings.ambient_color;
        self.ambient_intensity = settings.ambient_intensity;
        self.ambient = settings.ambient;
        self.nav_settings = settings.nav_settings;
        self.fog = settings.fog;
        self.sky = settings.sky;
        self.lighting_settings = settings.lighting_settings;
        self.room_reverb = settings.room_reverb;
        self.sound_propagation = settings.sound_propagation;
    }
}
