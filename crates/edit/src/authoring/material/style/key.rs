//! `<style>.<surface>.<class>.<variant>`, then `plain` on a part without its surface's
//! joints, or a fitted floor's slab (0.1 mm) and where joints start. It alone says a style set a
//! slot.

use rusty_core::hash::fnv1a64;

use super::class::Class;

/// Where a style draws white. No class has this name.
const MISSING: &str = "missing";

const PLAIN: &str = "plain";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Variant {
    Listed(u32),
    /// One per model, by the hash of its path.
    Model(u32),
}

impl Variant {
    pub fn number(self) -> u32 {
        match self {
            Variant::Listed(n) | Variant::Model(n) => n,
        }
    }

    fn token(self) -> String {
        match self {
            Variant::Listed(n) => n.to_string(),
            Variant::Model(n) => format!("m{n:08x}"),
        }
    }
}

pub(super) fn maps_key(style: &str, surface: &str, class: Class, variant: Variant) -> String {
    format!("{style}.{surface}.{}.{}", class.name(), variant.token())
}

pub(super) fn missing(style: &str, surface: Option<&str>) -> String {
    format!("{style}.{}.{MISSING}.0", surface.unwrap_or("unnamed"))
}

pub(super) fn plain(maps_key: &str) -> String {
    format!("{maps_key}.{PLAIN}")
}

/// Joints that start elsewhere are the same maps, shifted: one set serves them all.
pub(super) fn shifted(maps_key: &str, start: [u32; 2]) -> String {
    let mut key = maps_key.to_string();
    for (axis, at) in ["u", "v"].iter().zip(start) {
        if at > 0 {
            key.push_str(&format!(".{axis}{at}"));
        }
    }
    key
}

/// The key whose maps a style's material wears.
pub(in crate::authoring::material) fn maps_of(key: &str) -> &str {
    let mut rest = key;
    while let Some((head, last)) = rest.rsplit_once('.') {
        let shift = last.strip_prefix(['u', 'v']).is_some_and(digits);
        if !shift || !is_style_key(head) {
            break;
        }
        rest = head;
    }
    rest
}

/// A prefab stamped where the name was taken carries it as `"<key> (n)"`.
pub fn is_style_key(key: &str) -> bool {
    let key = match key.strip_suffix(')').and_then(|k| k.rsplit_once(" (")) {
        Some((key, n)) if digits(n) => key,
        _ => key,
    };
    let parts: Vec<&str> = key.split('.').collect();
    let [style, surface, class, variant, more @ ..] = parts.as_slice() else {
        return false;
    };
    let listed = digits(variant);
    let per_model = variant.strip_prefix('m').is_some_and(|h| {
        h.len() == 8
            && h.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    });
    is_name(style)
        && is_name(surface)
        && (Class::ALL.iter().any(|c| c.name() == *class) || *class == MISSING)
        && (listed || per_model)
        && (more == [PLAIN] || laid(more))
}

fn laid(more: &[&str]) -> bool {
    more.len() <= 3
        && (more.iter().enumerate()).all(|(i, t)| match i {
            0 => digits(t),
            _ => t.strip_prefix(['u', 'v']).is_some_and(digits),
        })
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

pub(super) fn is_name(s: &str) -> bool {
    let fits = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    !s.is_empty() && s.len() <= 64 && s.chars().all(fits)
}

pub(super) fn pick(model: &str, surface: &str, seed: u32) -> u32 {
    let mixed = fnv1a64(format!("{model}\n{surface}\n{seed}").as_bytes());
    // FNV's low bits follow the last bytes: fold the high half in.
    ((mixed >> 32) ^ mixed) as u32
}

#[cfg(test)]
#[path = "key_tests.rs"]
mod tests;
