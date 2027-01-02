use glam::Vec3;

use super::hearing::{self, Ear, Noise, Noises};
use super::perceivers;
use crate::stand;
use rusty_components::{AIPerceptionComponent, Known, PerceptionUpdate, Sense};
use rusty_scene::Scene;

/// Keeps `stimulus` from `target`, and raises its update.
fn remember(c: &mut AIPerceptionComponent, target: Option<u32>, stimulus: Known) {
    if let Some(t) = target {
        c.memory.outdate(t);
    }
    sense(c, target, stimulus, true);
}

/// What was learnt of `target` since `asked` stands.
pub(super) fn remember_late(
    c: &mut AIPerceptionComponent,
    target: Option<u32>,
    stimulus: Known,
    asked: u64,
) {
    let latest = target.is_some_and(|t| c.memory.is_latest(t, asked));
    sense(c, target, stimulus, latest);
}

fn sense(c: &mut AIPerceptionComponent, target: Option<u32>, mut stimulus: Known, latest: bool) {
    stimulus.sensed = true;
    stimulus.age = 0.0;
    stimulus.fresh = true;
    let m = &mut c.memory;
    m.updates.push(PerceptionUpdate {
        target,
        info: stimulus.clone(),
        forgotten: false,
    });
    if let Some(t) = target.filter(|t| latest && !m.in_sight.contains(t)) {
        m.known.insert(t, stimulus);
    }
}

/// Whether `a` and `b` are one hierarchy line: the same entity, or one above
/// the other.
fn related(scene: &Scene, a: u32, b: u32) -> bool {
    let w = &scene.world;
    w.self_and_ancestors(a).any(|x| x == b) || w.self_and_ancestors(b).any(|x| x == a)
}

/// `instigator`, when it names a live entity.
pub(super) fn alive(scene: &Scene, instigator: Option<u32>) -> Option<u32> {
    instigator.filter(|&i| scene.world.contains(i))
}

/// A noise of `loudness` at `point` (Unreal's `ReportNoiseEvent`): every active
/// perceiver within `hearing_range × loudness` of it that hears by `"Radius"` hears
/// it, walls or not, placed at `point`; the instigator's own hierarchy does not. One
/// that hears by `"Paths"` is asked when the tick serves `noises`, unless the level has
/// none. Returns how many heard it now (0 outside Play).
pub fn report_noise(scene: &mut Scene, noises: &mut Noises, noise: Noise) -> usize {
    if !scene.is_playing() {
        return 0;
    }
    let instigator = alive(scene, noise.instigator);
    let (point, loudness) = (noise.point, noise.loudness);
    let baked = (scene.sound_paths_sets().iter()).any(|(_, paths)| paths.is_some());
    let mut later = Vec::new();
    let mut heard = 0;
    for id in perceivers(scene) {
        if instigator.is_some_and(|i| related(scene, id, i)) {
            continue;
        }
        if hearing::by_paths(scene, id) {
            if baked {
                let ear = hearing::ear(scene, id, loudness);
                if ear.is_some_and(|e| e.0.distance(point) <= e.1) {
                    later.push(Ear::ask(scene, id, instigator));
                }
                continue;
            }
            noises.tell_unbaked();
        }
        let at = scene.world.world_position(id);
        let Some(range) = scene.world.ai_perception(id).map(|c| c.hearing_range) else {
            continue;
        };
        if at.distance(point) > range * loudness {
            continue;
        }
        if let Some(mut c) = scene.world.ai_perception_mut(id) {
            let mut k = Known::now(Sense::Hearing, point);
            k.tag.clone_from(&noise.tag);
            remember(&mut c, instigator, k);
            heard += 1;
        }
    }
    if !later.is_empty() {
        noises.wait(noise, later);
    }
    heard
}

pub fn perceiver_of(scene: &Scene, struck: u32) -> Option<u32> {
    let w = &scene.world;
    w.self_and_ancestors(struck)
        .find(|&id| w.has_ai_perception(id))
        .filter(|&id| w.is_active_in_hierarchy(id))
}

pub fn report_damage(
    scene: &mut Scene,
    struck: u32,
    instigator: Option<u32>,
    at: Vec3,
    (amount, tag): (f64, &str),
) -> Option<u32> {
    if !scene.is_playing() {
        return None;
    }
    let perceiver = perceiver_of(scene, struck)?;
    let instigator = alive(scene, instigator);
    if instigator.is_some_and(|i| related(scene, perceiver, i)) {
        return None;
    }
    let position = instigator.map_or(at, |i| stand::feet(scene, i));
    let mut c = scene.world.ai_perception_mut(perceiver)?;
    let mut k = Known::now(Sense::Damage, position);
    k.tag = tag.to_string();
    k.amount = amount;
    remember(&mut c, instigator, k);
    Some(perceiver)
}

pub fn forget(scene: &mut Scene, id: u32, target: Option<u32>) {
    let Some(mut c) = scene.world.ai_perception_mut(id) else {
        return;
    };
    match target {
        Some(t) => c.memory.forget(t),
        None => c.memory.forget_all(),
    }
}
