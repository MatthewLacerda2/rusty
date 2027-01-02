//! Every shader's compiled size, the post effects' assembled two among them.

pub use rusty_gpu::shaders::cost::Cost;
use rusty_gpu::shaders::cost::{self, Assembled};

use crate::postfx::effects::{all, assemble};

/// Every entry point under `base`, sorted, and each failed shader with its reason.
pub fn costs(base: &str) -> (Vec<Cost>, Vec<(String, String)>) {
    let assembled = Assembled {
        register: |registry| assemble::try_register_modules(all(), registry),
        sources: &[
            (assemble::COMPOSITE, || assemble::composite_source(all())),
            (assemble::BAKE, || assemble::bake_source(all())),
        ],
    };
    cost::costs(base, &assembled)
}

#[cfg(test)]
mod mode_tests;
#[cfg(test)]
mod table_tests;
#[cfg(test)]
mod tree_tests;
