//! Only the editor's own work is weighed as an edit (`scene::edits`): the dashboard, then the
//! viewport's pointer edits. The watch, the frame's followers and the render are no edit.

use super::EditorFrontend;
use crate::Shell;
use rusty_app::GameWorld;
use rusty_editor::ViewportInteraction;

impl EditorFrontend {
    /// Draw the dashboard, recording what it edits.
    pub(super) fn recorded_dashboard(
        &mut self,
        shell: &mut Shell,
        game: &mut GameWorld,
    ) -> ViewportInteraction {
        self.record_edits(game);
        let interaction = self.draw_dashboard(shell, game);
        self.pause_edits(game);
        interaction
    }

    /// Apply the viewport's pointer edits (picking, the gizmo, the rect tool),
    /// recorded, then close the frame's window.
    pub(super) fn recorded_viewport_interaction(
        &mut self,
        game: &GameWorld,
        interaction: &ViewportInteraction,
        pixels_per_point: f32,
    ) {
        self.record_edits(game);
        self.handle_viewport_interaction(game, interaction, pixels_per_point);
        self.close_edits(game);
    }

    fn record_edits(&self, game: &GameWorld) {
        game.scene().borrow_mut().begin_edits();
    }

    fn pause_edits(&self, game: &GameWorld) {
        game.scene().borrow_mut().pause_edits();
    }

    /// End the frame's recording: close the window unless a gesture holds it open, so a drag
    /// is one edit, landing at its release.
    fn close_edits(&self, game: &GameWorld) {
        let held = self.held();
        let mut scene = game.scene().borrow_mut();
        scene.pause_edits();
        if !held {
            scene.commit_edits();
        }
    }

    fn held(&self) -> bool {
        self.egui_ctx.input(|i| i.pointer.any_down())
            || rusty_editor::header::typing_holds_edits(&self.egui_ctx)
            || self.editor_ui.gizmo_drag.is_some()
            || self.editor_ui.rect_drag.is_some()
    }
}
