use serde::{Deserialize, Serialize};

/// The editor's scene backups (`cache/scene-backups/`): only whether old ones are
/// deleted. Which are old is fixed (`rusty_editor::backups`): past two days, and never
/// a scene's ten newest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupSettings {
    pub prune: bool,
}

impl Default for BackupSettings {
    fn default() -> Self {
        Self { prune: true }
    }
}
