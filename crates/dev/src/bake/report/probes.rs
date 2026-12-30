use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::fit::{FIT, FIT_LEVEL};
use super::{entity_name, point, Kind, Report, Stages, TOP};
use crate::bake::steps::Stage;
use rusty_components::mesh::Vertex;
use rusty_components::RenderMode;
use rusty_lighting::placement::FitScene;
use rusty_scene::lighting::probe::{ProbeVolume, BLEND_PROBES};
use rusty_scene::Scene;

/// Metres to the nearest probe past which an object samples far light: twice the placement's
/// default spacing.
pub const FAR: f32 = 8.0;

#[derive(Debug, Default)]
pub struct Timeline {
    last: Option<(Stage, Instant)>,
    pub light: Duration,
    pub reflections: Vec<Duration>,
}

impl Timeline {
    pub fn note(&mut self, stage: Stage) {
        self.note_at(stage, Instant::now());
    }

    pub fn note_at(&mut self, stage: Stage, now: Instant) {
        let Some((was, at)) = self.last.replace((stage, now)) else {
            return;
        };
        let took = now.saturating_duration_since(at);
        match was {
            Stage::Light { .. } => self.light += took,
            Stage::Reflection { done, .. } => {
                let list = &mut self.reflections;
                list.resize(list.len().max(done + 1), Duration::ZERO);
                list[done] += took;
            }
            Stage::Done => {}
        }
    }

    pub fn stages(&self) -> (Stages, Stages) {
        let (mut light, mut reflection) = (Stages::start(), Stages::start());
        light.push("trace", self.light);
        reflection.push("capture", self.reflections.iter().sum());
        (light, reflection)
    }
}

/// The reflection probes' only when they were baked, so a skipped bake leaves their last one.
pub fn keep_both(scene: &Scene, path: &str, timeline: &Timeline, reflections: bool) {
    let (mut light, mut reflection) = timeline.stages();
    let print = scene_fingerprint(scene);
    let level = light.time(FIT_LEVEL, || FitScene::of(scene));
    super::keep(path, report(scene, &mut light, print, &level));
    if !reflections {
        return;
    }
    let dir = crate::bake::reflection::reflection_dir(path);
    let times = &timeline.reflections;
    super::keep(
        path,
        super::reflections::report(scene, (&mut reflection, times), &dir, print, &level),
    );
}

pub fn report(scene: &Scene, stages: &mut Stages, scene_print: u64, level: &FitScene) -> Report {
    let volume = &scene.probes;
    let fit = stages.time(FIT, || level.light(volume));
    let probes = volume.probes();
    let keys: String = probes.iter().map(|p| format!("{:?}", p.position)).collect();
    let fingerprint = keyed(scene_print, &keys);
    // Plus 16 bytes: the `Vec4` shadowmask occlusion each probe carries beside its SH.
    let per_probe = std::mem::size_of::<rusty_scene::lighting::sh::Sh9>() + 16;
    let output = (probes.len() * per_probe) as u64;
    let s = scene.lighting_settings.lightmaps.sanitized();
    let settings = json!({
        "samples": s.probe_sample_count(),
        "bounces": s.bounces,
        "seed": s.seed,
        "blendProbes": BLEND_PROBES,
    });
    let (min, max) = bounds(volume);
    Report::new(Kind::Probes, stages, settings, fingerprint, output).with(json!({
        "count": probes.len(),
        "manual": probes.iter().filter(|p| p.manual).count(),
        "bounds": { "min": min.map(point), "max": max.map(point) },
        "sampling": if volume.grid().is_some() { "grid" } else { "nearest" },
        "farObjects": far_objects(scene, volume),
        "fit": super::fit::light(&fit),
    }))
}

fn bounds(volume: &ProbeVolume) -> (Option<glam::Vec3>, Option<glam::Vec3>) {
    let at = volume.probes().iter().map(|p| p.position);
    (
        at.clone().reduce(glam::Vec3::min),
        at.reduce(glam::Vec3::max),
    )
}

pub(super) fn far_objects(scene: &Scene, volume: &ProbeVolume) -> Value {
    let world = &scene.world;
    let probes = volume.probes();
    let mut ids = world.ids_with_mesh();
    ids.sort_unstable();
    let dynamic =
        (ids.into_iter()).filter(|&id| !world.is_static(id) && world.is_active_in_hierarchy(id));
    let distance = |id: u32| {
        let centre = super::drawn_centre(scene, id)?;
        let nearest = probes
            .iter()
            .map(|p| p.position.distance(centre))
            .reduce(f32::min);
        Some((id, centre, nearest.unwrap_or(f32::INFINITY)))
    };
    let mut far: Vec<_> = dynamic.filter_map(distance).filter(|f| f.2 > FAR).collect();
    far.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
    let listed = far.iter().take(TOP).map(|&(id, centre, d)| {
        let nearest = d.is_finite().then_some(d);
        json!({ "entity": id, "name": entity_name(scene, id), "centre": point(centre), "nearest": nearest })
    });
    json!({ "count": far.len(), "list": listed.collect::<Vec<_>>() })
}

pub fn scene_fingerprint(scene: &Scene) -> u64 {
    let mut hash = rusty_core::hash::Content::default();
    let world = &scene.world;
    let prints = rusty_lighting::occlusion::Fingerprints::of_scene(scene);
    let mut ids = world.ids_with_mesh();
    ids.sort_unstable();
    let drawn = |&id: &u32| world.is_static(id) && world.is_active_in_hierarchy(id);
    for id in ids.into_iter().filter(drawn) {
        hash.write(&id.to_le_bytes());
        match prints.of(scene, id) {
            Some((print, _)) => hash.write(&print.to_le_bytes()),
            None => raw_geometry(scene, id, &mut hash),
        }
        let slots = world.material(id).map_or(1, |m| m.materials.len().max(1));
        if scene.material_assets_of(id).any(|m| m.vertex_colors) {
            vertex_colors(scene, id, &mut hash);
        }
        for slot in 0..slots {
            let material = scene.material_entry_at(id, slot).map(|(_, m)| m);
            hash.write(format!("{material:?}").as_bytes());
            if material.is_some_and(|m| m.render_mode == RenderMode::Cutout) {
                map_places(scene, id, &mut hash);
            }
        }
    }
    let mut lights = world.ids_with_light();
    lights.sort_unstable();
    for id in lights {
        let light = world
            .light(id)
            .map(|l| format!("{:?}", &*l))
            .unwrap_or_default();
        hash.write(format!("{id}{light}{:?}", world.local_to_world(id)).as_bytes());
    }
    let environment = (
        (
            &scene.skybox_path,
            scene.ambient_color,
            scene.ambient_intensity,
        ),
        (&scene.ambient, &scene.sky, &scene.skybox, &scene.fog),
        (&*scene.lightmaps, &scene.lighting_settings),
    );
    // Where the light probes stand, never the SH this bake writes into them.
    let probes = scene.probes.probes().iter().map(|p| (p.position, p.manual));
    hash.write(format!("{:?}", probes.collect::<Vec<_>>()).as_bytes());
    hash.write(format!("{environment:?}").as_bytes());
    hash.finish()
}

fn raw_geometry(scene: &Scene, id: u32, hash: &mut rusty_core::hash::Content) {
    let matrix = scene.world.local_to_world(id).to_cols_array();
    hash.write(bytemuck::cast_slice(&matrix));
    if let Some(mesh) = scene.world.mesh(id) {
        mesh.vertices
            .iter()
            .for_each(|v| hash.write(bytemuck::cast_slice(&v.position)));
        hash.write(bytemuck::cast_slice(&mesh.indices));
    }
}

/// By corner, as the occlusion print reads positions, and with the alpha, which cuts a Cutout. A
/// white mesh writes nothing: it draws as one without colours.
fn vertex_colors(scene: &Scene, id: u32, hash: &mut rusty_core::hash::Content) {
    let Some(mesh) = scene.world.mesh(id) else {
        return;
    };
    if mesh.vertices.iter().all(|v| v.color == Vertex::WHITE) {
        return;
    }
    let corners = mesh.indices.iter().map(|&i| mesh.vertices.get(i as usize));
    corners.for_each(|v| hash.write(&v.map_or(Vertex::WHITE, |v| v.color)));
}

/// By corner too: where a Cutout's holes are.
fn map_places(scene: &Scene, id: u32, hash: &mut rusty_core::hash::Content) {
    if let Some(mesh) = scene.world.mesh(id) {
        let corners = mesh.indices.iter().map(|&i| mesh.vertices.get(i as usize));
        let uvs = corners.map(|v| v.map_or([0.0; 2], |v| v.tex_coords));
        uvs.for_each(|uv| hash.write(bytemuck::cast_slice(&uv)));
    }
}

pub fn keyed(scene_print: u64, keys: &str) -> u64 {
    let mut hash = rusty_core::hash::Content::default();
    hash.write(&scene_print.to_le_bytes());
    hash.write(keys.as_bytes());
    hash.finish()
}
