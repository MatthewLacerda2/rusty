//! The player's texture memory budget, a choice over the running quality preset's
//! `texture_streaming.budget_mb`.

use super::GRAPHICS_NAMESPACE;
use crate::storage::Storage;

pub const TEXTURE_BUDGET_KEY: &str = "texture_budget";

/// Megabytes, never below [`TextureBudget::MIN`]; no ceiling is tied to the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureBudget(u32);

impl TextureBudget {
    pub const MIN: u32 = 64;

    pub fn new(mb: u32) -> Self {
        Self(mb.max(Self::MIN))
    }

    /// `mb` as a script gives it: whole megabytes, raised to the floor. `None` for a NaN.
    pub fn from_megabytes(mb: f64) -> Option<Self> {
        (!mb.is_nan()).then(|| Self::new(mb as u32))
    }

    pub fn get(self) -> u32 {
        self.0
    }

    /// A saved value that is no number, or below the range, is ignored with a warning.
    pub fn load(storage: &Storage) -> Option<Self> {
        let value = storage.get(GRAPHICS_NAMESPACE, TEXTURE_BUDGET_KEY)?;
        let read = value.as_f64().filter(|&mb| mb >= f64::from(Self::MIN));
        if read.is_none() {
            log::warn!(
                "[Graphics] the saved {GRAPHICS_NAMESPACE}.{TEXTURE_BUDGET_KEY} {value} is not a \
                 number from {} up; using the quality preset's",
                Self::MIN
            );
        }
        read.and_then(Self::from_megabytes)
    }

    /// No choice deletes the key, so the preset's budget runs at the next launch.
    pub fn store(choice: Option<Self>, storage: &mut Storage) {
        match choice {
            Some(budget) => {
                let value = serde_json::Value::from(budget.0);
                storage.set(GRAPHICS_NAMESPACE, TEXTURE_BUDGET_KEY, value);
            }
            None => {
                storage.delete(GRAPHICS_NAMESPACE, TEXTURE_BUDGET_KEY);
            }
        }
    }
}

#[cfg(test)]
#[path = "texture_budget_tests.rs"]
mod tests;
