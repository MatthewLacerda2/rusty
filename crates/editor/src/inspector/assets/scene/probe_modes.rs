//! A probe's type and, for a realtime one, how it updates.

use crate::widgets::DragRange;
use rusty_scene::{ProbeMode, ReflectionProbe, RefreshMode, TimeSlicing};

/// Unity's *Type*, *Refresh Mode* and *Time Slicing*, and the engine's *Fade time*.
pub(super) fn mode_rows(ui: &mut egui::Ui, i: usize, p: &mut ReflectionProbe) -> bool {
    let mut changed = menu(
        ui,
        ("reflection_mode", i),
        "Type",
        &mut p.mode,
        &ProbeMode::ALL,
    );
    if p.is_realtime() {
        let all = &RefreshMode::ALL;
        changed |= menu(
            ui,
            ("reflection_refresh", i),
            "Refresh mode",
            &mut p.refresh_mode,
            all,
        );
        changed |= menu(
            ui,
            ("reflection_slicing", i),
            "Time slicing",
            &mut p.time_slicing,
            &TimeSlicing::ALL,
        );
        let (lo, hi) = ReflectionProbe::FADE_TIME.into_inner();
        ui.horizontal(|ui| {
            let fade = egui::DragValue::new(&mut p.fade_time).ranged(lo..=hi);
            changed |= ui.add(fade.speed(0.05).suffix(" s")).changed();
            ui.label("Fade time");
        });
    }
    changed
}

fn menu<T: Copy + PartialEq + std::fmt::Debug>(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    label: &str,
    value: &mut T,
    options: &[T],
) -> bool {
    let before = *value;
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt(id)
            .selected_text(format!("{value:?}"))
            .show_ui(ui, |ui| {
                for &o in options {
                    ui.selectable_value(value, o, format!("{o:?}"));
                }
            });
        ui.label(label);
    });
    *value != before
}
