//! When the editor backs scenes up (`rusty_edit::backups`): on entering Play, and every
//! [`INTERVAL`] while a scene reads unsaved. And the dialog offering one after a crash.

use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use egui_phosphor::regular as icon;

use crate::EditorUi;
use rusty_core::application::Application;
use rusty_edit::backups::{self, Offer};
use rusty_scene::Scene;
use rusty_script::scripting::ConsoleLogs;

pub const INTERVAL: Duration = Duration::from_secs(120);

#[derive(Debug, Default)]
pub struct Schedule {
    due: Option<Instant>,
}

impl Schedule {
    /// Whether a backup is due at `now`. The interval starts when the scene first reads
    /// unsaved, and a save stops it.
    pub fn due(&mut self, now: Instant, unsaved: bool) -> bool {
        if !unsaved {
            self.due = None;
            return false;
        }
        match self.due {
            Some(due) if now >= due => {
                self.due = Some(now + INTERVAL);
                true
            }
            Some(_) => false,
            None => {
                self.due = Some(now + INTERVAL);
                false
            }
        }
    }

    /// For the frame pacing: an idle editor still wakes for it.
    pub fn next(&self) -> Option<Instant> {
        self.due
    }
}

/// Each open scene with unsaved edits into `dir` (`backups::DIR`), then the prune unless
/// the project turned it off.
pub fn back_up(dir: &Path, editor: &EditorUi, scene: &Scene, app: &mut Application) {
    let now = unix_ms();
    let current = editor.current_scene_path();
    if let Err(err) = backups::write_unsaved(dir, scene, current.as_deref(), now) {
        log::warn!("[Backup] could not back the scene up: {err}");
    }
    prune(dir, app, now);
}

pub fn prune(dir: &Path, app: &mut Application, now_ms: u64) {
    if app.backup_settings().prune {
        backups::prune(dir, now_ms);
    }
}

pub fn unix_ms() -> u64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

pub fn draw(
    editor: &mut EditorUi,
    ctx: &egui::Context,
    scene: &mut Scene,
    console: &mut ConsoleLogs,
) {
    let Some(offer) = editor.backup_offers.first().cloned() else {
        return;
    };
    let mut answer = None;
    egui::Window::new(format!(
        "{}  Recover a scene",
        icon::CLOCK_COUNTER_CLOCKWISE
    ))
    .collapsible(false)
    .resizable(false)
    .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
    .show(ctx, |ui| {
        let what = offer.scene.as_deref().unwrap_or("A scene never saved");
        ui.label(format!("{what} has a backup newer than its last save:"));
        ui.monospace(offer.backup.display().to_string());
        ui.horizontal(|ui| {
            if ui.button("Restore").clicked() {
                answer = Some(true);
            }
            if ui.button("Dismiss").clicked() {
                answer = Some(false);
            }
        });
    });
    if let Some(restore) = answer {
        editor.backup_offers.remove(0);
        let done = match restore {
            true => editor.restore_backup(scene, console, &offer),
            false => backups::dismiss(&offer),
        };
        if let Err(err) = done {
            console.error(format!("[Backup] {err}"));
        }
    }
}

impl EditorUi {
    fn restore_backup(
        &mut self,
        scene: &mut Scene,
        console: &mut ConsoleLogs,
        offer: &Offer,
    ) -> Result<(), String> {
        let shown = offer.backup.to_string_lossy().into_owned();
        if offer.scene.is_none() {
            // No file to go back to: it opens unsaved, for a Save As.
            self.open_scene(scene, console, &shown, false);
            self.set_current_scene_path(None);
            self.is_dirty = true;
            return backups::dismiss(offer);
        }
        let path = backups::restore(&offer.backup)?;
        self.open_scene(scene, console, &path, false);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
