//! Each frame: which probes are realtime, and which render now (Unity's refresh modes).

use glam::Vec3;

use super::RealtimeProbes;
use crate::{CubemapFace, Renderer};
use rusty_scene::{RefreshMode, Scene, SceneId};

/// A change wakes every probe again, as Unity's `Awake` runs on a load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Wake {
    scene: SceneId,
    playing: bool,
    probes: usize,
}

impl RealtimeProbes {
    fn follow(&mut self, indices: &[usize], wake: Wake) {
        if self.woke != Some(wake) {
            self.woke = Some(wake);
            self.live.iter_mut().for_each(|l| l.rendered = false);
        }
        self.set(indices);
    }
}

/// A probe whose shown cube was lost (it left the resident set) renders again.
pub(crate) fn due(mode: RefreshMode, rendered: bool, shown: bool, asked: bool) -> bool {
    match mode {
        RefreshMode::EveryFrame => true,
        RefreshMode::OnAwake => !rendered || !shown,
        RefreshMode::ViaScripting => asked || (rendered && !shown),
    }
}

impl Renderer {
    /// Before placement. A render aside (the Inspector's preview) changes nothing.
    pub(crate) fn follow_realtime_probes(&mut self, scene: &Scene) {
        if self.is_aside() {
            return;
        }
        let probes = self.bindable_probes(scene);
        let indices: Vec<usize> = (probes.iter().enumerate())
            .filter(|(_, p)| p.is_realtime())
            .map(|(i, _)| i)
            .collect();
        let wake = Wake {
            scene: scene.id(),
            playing: scene.is_playing(),
            probes: probes.len(),
        };
        self.realtime_probes.follow(&indices, wake);
    }

    /// Then places again, so a new cube shows this frame.
    pub(crate) fn refresh_realtime_probes(&mut self, scene: &Scene, camera_pos: Vec3) {
        if self.is_aside() {
            return;
        }
        let set = &scene.reflection_probes;
        let asked = set.renders.waiting();
        for &local in &asked {
            if !set.probes.get(local).is_some_and(|p| p.is_realtime()) {
                set.renders.finish(local); // gone or baked: nothing to wait for
            }
        }
        if self.realtime_probes.live.is_empty() {
            return;
        }
        let offset = scene.own_reflection_offset();
        let modes: Vec<RefreshMode> = (self.bindable_probes(scene).iter())
            .map(|p| p.refresh_mode)
            .collect();
        let mut any = false;
        for live in self.realtime_probes.live.clone() {
            let Some(&mode) = modes.get(live.index) else {
                continue;
            };
            let local = (live.index.checked_sub(offset)).filter(|&l| l < set.len());
            let asked = local.is_some_and(|l| asked.contains(&l));
            if !due(mode, live.rendered, live.ready[live.shown], asked) || !self.holds_back(live) {
                continue;
            }
            let faces = self.render_realtime_faces(scene, live.index, &CubemapFace::ALL);
            if faces && self.finish_realtime_probe(live.index) {
                any = true;
                if let Some(local) = local.filter(|_| asked) {
                    set.renders.finish(local);
                }
            }
        }
        if any {
            self.update_reflection_probes(scene, camera_pos);
        }
    }

    fn holds_back(&self, live: super::Live) -> bool {
        let back = live.key(1 - live.shown);
        self.reflection_probes.slot(&back, live.size).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::due;
    use rusty_scene::RefreshMode::{EveryFrame, OnAwake, ViaScripting};

    #[test]
    fn each_refresh_mode_renders_when_unity_does() {
        // (mode, rendered, shown, asked) → due
        let cases = [
            (EveryFrame, true, true, false, true),
            (OnAwake, false, false, false, true),
            (OnAwake, true, true, false, false),
            (OnAwake, true, false, false, true),
            (ViaScripting, false, false, false, false),
            (ViaScripting, true, true, false, false),
            (ViaScripting, true, true, true, true),
            (ViaScripting, false, false, true, true),
            (ViaScripting, true, false, false, true),
        ];
        for (mode, rendered, shown, asked, want) in cases {
            let got = due(mode, rendered, shown, asked);
            assert_eq!(got, want, "{mode:?}, {rendered}, {shown}, {asked}");
        }
    }
}
