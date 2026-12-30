//! One reflection probe or more to a space, each box turned to fit it.

mod capture;
mod level;
mod open;
mod split;
mod turn;
mod walls;

use glam::{Quat, Vec3};

use self::level::Level;
use self::split::Fitted;
use super::fit::{each, projects};
use super::Layout;
use rusty_scene::lighting::floor::FloorGrid;
use rusty_scene::lighting::settings::ReflectionSettings;
use rusty_scene::{ReflectionProbe, Scene};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReflectionPlacement {
    /// Metres: the floor plan's, with no navmesh.
    pub cell: f32,
    pub max_probes: usize,
}

impl Default for ReflectionPlacement {
    fn default() -> Self {
        Self {
            cell: 0.5,
            max_probes: ReflectionSettings::default().max_probes as usize,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReflectionPlan {
    pub position: Vec3,
    /// In the frame `rotation` turns about `position`, as a probe's.
    pub box_min: Vec3,
    pub box_max: Vec3,
    pub rotation: Quat,
    pub box_projection: bool,
    pub blend_distance: f32,
    pub importance: i32,
}

/// Ranks under every fitted probe's importance (1).
pub const OPEN_AIR_IMPORTANCE: i32 = 0;
/// Points a side of a box.
const COVER: usize = 8;
/// Cubic metres: a smaller space within another's box is a nook of it.
const NOOK: f32 = 8.0;

impl ReflectionPlan {
    pub fn probe(&self) -> ReflectionProbe {
        let mut probe = ReflectionProbe::new(self.position, Vec3::ZERO);
        (probe.box_min, probe.box_max) = (self.box_min, self.box_max);
        probe.rotation = self.rotation;
        probe.box_projection = self.box_projection;
        probe.blend_distance = self.blend_distance;
        probe.importance = self.importance;
        probe
    }

    fn volume(&self) -> f32 {
        let size = (self.box_max - self.box_min).max(Vec3::ZERO);
        size.element_product()
    }

    /// The share of its box a manual probe's volume takes.
    fn covered(&self, by: &ReflectionProbe) -> f32 {
        let size = self.box_max - self.box_min;
        let inside = (0..COVER.pow(3)).filter(|k| {
            let at = [k % COVER, k / COVER % COVER, k / COVER / COVER];
            let at = (Vec3::from(at.map(|v| v as f32)) + 0.5) / COVER as f32;
            let local = self.box_min + size * at - self.position;
            by.contains(self.position + self.rotation * local)
        });
        inside.count() as f32 / COVER.pow(3) as f32
    }
}

/// `floor` is where actors stand.
pub fn plan_reflection_probes(
    scene: &Scene,
    layout: &Layout,
    floor: Option<&FloorGrid>,
    params: &ReflectionPlacement,
    manual: &[ReflectionProbe],
) -> Vec<ReflectionPlan> {
    let Some(spaces) = &layout.spaces else {
        return Vec::new();
    };
    let max = params.max_probes.saturating_sub(manual.len());
    if max == 0 {
        log::warn!(
            "[Lighting] the manual reflection probes fill the {}-probe ceiling; placed none",
            params.max_probes
        );
        return Vec::new();
    }
    let level = Level::of(scene, (spaces, &layout.rays), floor);
    let walled: Vec<usize> = (0..spaces.spaces.len())
        .filter(|&s| !spaces.spaces[s].open && level.ours(s))
        .collect();
    let mut fitted: Vec<Fitted> = (each(&walled, |_, &s| split::fit(&level, s)).into_iter())
        .flatten()
        .collect();
    drop_nooks(&level, &mut fitted);
    let taken = |p: &ReflectionPlan, m: &ReflectionProbe| p.covered(m) >= 0.5;
    let open = open::plan(&level).filter(|p| !manual.iter().any(|m| taken(p, m)));
    // One drawn unprojected fits no room.
    let free = |p: &ReflectionPlan| !manual.iter().any(|m| projects(m) && taken(p, m));
    for space in &mut fitted {
        space.parts.retain(free);
    }
    let all = |fitted: &[Fitted]| -> usize { fitted.iter().map(|f| f.parts.len()).sum() };
    let wanted = all(&fitted) + usize::from(open.is_some());
    if wanted > max {
        join(&mut fitted, wanted - max, free);
    }
    let parts = fitted.into_iter().flat_map(|f| f.parts);
    let mut plans: Vec<ReflectionPlan> = parts.chain(open).collect();
    if plans.len() > max {
        keep_largest(&mut plans, max);
    }
    if wanted > max {
        log::warn!(
            "[Lighting] the level's {} spaces want {wanted} reflection probes, past the \
             {max}-probe ceiling; placed {}, some spaces on fewer or none",
            walled.len(),
            plans.len()
        );
    }
    plans
}

/// Leaves out the smallest spaces another's box holds.
fn drop_nooks(level: &Level, fitted: &mut Vec<Fitted>) {
    let boxes: Vec<(usize, ReflectionProbe)> = (fitted.iter())
        .flat_map(|f| f.parts.iter().map(|p| (f.space, p.probe())))
        .filter(|(s, _)| level.spaces.spaces[*s].volume >= NOOK)
        .collect();
    fitted.retain(|f| {
        let space = &level.spaces.spaces[f.space];
        space.volume >= NOOK || !boxes.iter().any(|(_, b)| b.contains(space.widest))
    });
}

/// Gives split spaces their one box back, the least lost first.
fn join(fitted: &mut [Fitted], over: usize, free: impl Fn(&ReflectionPlan) -> bool) {
    let mut split: Vec<usize> = (0..fitted.len())
        .filter(|&k| fitted[k].parts.len() > 1 && free(&fitted[k].whole))
        .collect();
    split.sort_by(|&a, &b| (fitted[a].gain.total_cmp(&fitted[b].gain)).then(a.cmp(&b)));
    let mut left = over;
    for k in split {
        if left == 0 {
            break;
        }
        left = left.saturating_sub(fitted[k].parts.len() - 1);
        fitted[k].parts = vec![fitted[k].whole];
    }
}

fn keep_largest(plans: &mut Vec<ReflectionPlan>, max: usize) {
    let mut order: Vec<usize> = (0..plans.len()).collect();
    let size = |k: usize| plans[k].volume();
    order.sort_by(|&a, &b| size(b).total_cmp(&size(a)).then(a.cmp(&b)));
    let mut keep = vec![false; plans.len()];
    order.into_iter().take(max).for_each(|i| keep[i] = true);
    let mut kept = keep.into_iter();
    plans.retain(|_| kept.next().unwrap_or(false));
}

#[cfg(test)]
#[path = "tests/mod.rs"]
mod tests;
