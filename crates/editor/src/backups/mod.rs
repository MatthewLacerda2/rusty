//! When the editor backs scenes up (`rusty_edit::backups`): on entering Play, and every
//! [`INTERVAL`] while a scene reads unsaved. And the dialog offering one after a crash.

use std::path::Path;
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use egui_phosphor::regular as icon;

use crate::EditorUi;
use rusty_core::application::Application;
use rusty_edit::backups::{self, Offer};
use rusty_scene::Scene;
use rusty_script::scripting::ConsoleLogs;

pub const INTERVAL: Duration = Duration::from_secs(120);

#[derive(Default)]
pub struct Schedule {
    due: Option<Instant>,
    writer: Option<JoinHandle<()>>,
    gather: backups::Gather,
}

impl Schedule {
    /// The interval starts when the scene first reads unsaved; a save stops it.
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

impl Schedule {
    /// Only the gather takes the frame (what changed since the last backup, `backups::Gather`);
    /// skipped while the last one still writes.
    pub fn back_up(&mut self, dir: &Path, editor: &EditorUi, scene: &Scene, app: &mut Application) {
        if self.writer.as_ref().is_some_and(|w| !w.is_finished()) {
            return;
        }
        let current = editor.current_scene_path();
        let pending = self.gather.unsaved(scene, current.as_deref(), false);
        let (dir, now, prunes) = (dir.to_path_buf(), unix_ms(), app.backup_settings().prune);
        let write = move || {
            for pending in pending {
                let scene = pending.scene.clone();
                let data = pending.finish();
                if let Err(err) = backups::write_data(&dir, scene.as_deref(), &data, now) {
                    log::warn!("[Backup] could not back the scene up: {err}");
                }
            }
            if prunes {
                backups::prune(&dir, now);
            }
        };
        let spawned = std::thread::Builder::new()
            .name("scene-backup".into())
            .spawn(write);
        self.writer = spawned
            .inspect_err(|e| log::warn!("[Backup] no thread to write on: {e}"))
            .ok();
    }

    pub fn wait(&mut self) {
        if let Some(writer) = self.writer.take() {
            // lint: allow(dropped-result) a writer that panicked logged it through the hook
            let _ = writer.join();
        }
    }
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
        ui.label(match offer.scene.as_deref() {
            Some(scene) => format!("{scene} has a backup newer than its last save:"),
            None => "A scene never saved has a backup:".to_owned(),
        });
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
            false => backups::dismiss(&offer.backup),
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
            // Parsed first: a failed load would leave the open scene half replaced.
            let text = rusty_scene::io::read_text(&shown)?;
            rusty_scene::parse_scene_text(&text, &shown)?;
            if !self.open_scene(scene, console, &shown, false) {
                return Err(format!(
                    "{shown} did not load; it is offered again on the next open"
                ));
            }
            // No file to go back to: it opens unsaved, for a Save As, which ends the offer.
            self.set_current_scene_path(None);
            self.restored_untitled = Some(shown);
            self.is_dirty = true;
            return Ok(());
        }
        let path = backups::restore(&offer.backup)?;
        match self.open_scene(scene, console, &path, false) {
            true => Ok(()),
            false => Err(format!("{path} was restored from {shown} but did not load")),
        }
    }
}

#[cfg(test)]
mod tests;
