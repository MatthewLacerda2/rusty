//! A material's `extras`: what the file's generator says the material is. It is text
//! someone else wrote, so a value that does not fit is left out with one warning, never
//! a failed import. Any name of the right form is a surface: which ones a game has a
//! look for is its style's business.

use serde_json::Value;

const MAX_SURFACE_LEN: usize = 64;

#[derive(Debug, Default, PartialEq)]
pub(super) struct Told {
    pub surface: Option<String>,
    pub part_m: Option<f32>,
}

pub(super) fn read(material: &gltf::Material, file: &str) -> Told {
    let Some(raw) = material.extras() else {
        return Told::default();
    };
    let (told, faults) = parse(raw.get());
    if !faults.is_empty() {
        let name = material.name().unwrap_or("<unnamed>");
        log::warn!(
            "[Asset] {file}: material `{name}`: {} ignored",
            faults.join(" and ")
        );
    }
    told
}

/// What `extras` says, and each thing in it that was left out.
pub(super) fn parse(json: &str) -> (Told, Vec<String>) {
    let mut told = Told::default();
    let mut faults = Vec::new();
    let value: Value = match serde_json::from_str(json) {
        Ok(value) => value,
        Err(e) => return (told, vec![format!("unreadable `extras` ({e})")]),
    };
    if let Some(surface) = value.get("surface") {
        match surface.as_str().filter(|s| is_name(s)) {
            Some(name) => told.surface = Some(name.to_string()),
            None => faults.push(format!("`surface` {} (not a surface name)", short(surface))),
        }
    }
    if let Some(part) = value.get("part_m") {
        let width = part.as_f64().map(|w| w as f32);
        match width.filter(|w| w.is_finite() && *w > 0.0) {
            Some(width) => told.part_m = Some(width),
            None => faults.push(format!("`part_m` {} (not a width above 0)", short(part))),
        }
    }
    (told, faults)
}

/// A name goes into material keys, so it holds no separators.
fn is_name(s: &str) -> bool {
    let fits = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    !s.is_empty() && s.len() <= MAX_SURFACE_LEN && s.chars().all(fits)
}

/// The value as a warning shows it, cut so a huge one does not flood the console.
fn short(value: &Value) -> String {
    let text = value.to_string();
    match text.char_indices().nth(40) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}
