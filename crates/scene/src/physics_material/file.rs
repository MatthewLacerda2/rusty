//! stored-format: the `.physmat` physics material asset

use std::path::Path;

use rusty_components::PhysicsMaterial;

pub fn parse(text: &str) -> Result<PhysicsMaterial, String> {
    let m: PhysicsMaterial = serde_json::from_str(text).map_err(|e| e.to_string())?;
    sanitized(m)
}

pub fn to_json(material: &PhysicsMaterial) -> String {
    let mut text = serde_json::to_string_pretty(material).unwrap_or_default();
    text.push('\n');
    text
}

pub(super) fn sanitized(m: PhysicsMaterial) -> Result<PhysicsMaterial, String> {
    let sound = [m.sound_absorption, m.sound_blocking];
    let numbers = [[m.friction, m.bounciness], sound].concat();
    if !numbers.iter().all(|v| v.is_finite()) {
        return Err(
            "friction, bounciness, sound_absorption and sound_blocking must be finite".into(),
        );
    }
    Ok(PhysicsMaterial {
        friction_combine: m.friction_combine,
        bounce_combine: m.bounce_combine,
        sound_absorption: m.sound_absorption.clamp(0.0, 1.0),
        sound_blocking: m.sound_blocking.clamp(0.0, 1.0),
        ..PhysicsMaterial::new(m.friction, m.bounciness)
    })
}

pub(super) fn read(path: &Path) -> Result<PhysicsMaterial, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    parse(&text)
}

pub(super) fn write(path: &Path, material: &PhysicsMaterial) -> Result<(), String> {
    let shown = path.display();
    if path.extension().and_then(|e| e.to_str()) != Some(super::EXTENSION) {
        return Err(format!("'{shown}' must end in .{}", super::EXTENSION));
    }
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("'{shown}': {e}"))?;
    }
    let text = to_json(material);
    rusty_core::fs::written::write(path, text.as_bytes()).map_err(|e| format!("'{shown}': {e}"))
}
