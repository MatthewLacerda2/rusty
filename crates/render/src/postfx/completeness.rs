//! Test hooks: the completeness gate ([`super::effects::completeness`]) over every effect there is,
//! which the root's `post_effect_layers` and `post_effect_cases` tests run.

use super::effects::{all, completeness};
pub use completeness::{check, Authored, Layers, PassUse, TextureUse};

pub fn problems(authored: Authored, api: &[&str], sections: &[&str]) -> Vec<String> {
    completeness::problems(all(), authored, api, sections)
}

pub fn effect_names() -> Vec<&'static str> {
    completeness::effect_names(all())
}

pub fn engine_from(authored: Authored) -> Layers {
    completeness::engine_from(all(), authored)
}
