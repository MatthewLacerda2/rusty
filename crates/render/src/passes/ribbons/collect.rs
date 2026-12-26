//! One camera's ribbons as vertex, index and draw lists, kept from frame to frame:
//! cleared, never remade.

use glam::Vec3;

use super::strip::{self, Line, RibbonVertex};
use crate::draw::batch::sort::{back_to_front, view_depth};
use rusty_asset::MapRef;
use rusty_components::{ParticleBlend, RibbonStyle};
use rusty_scene::{Camera, Scene};

pub(super) struct RibbonDraw {
    pub(super) blend: ParticleBlend,
    pub(super) texture: Option<MapRef>,
    pub(super) first: u32,
    pub(super) count: u32,
}

#[derive(Default)]
pub(super) struct Ribbons {
    pub(super) vertices: Vec<RibbonVertex>,
    pub(super) indices: Vec<u32>,
    /// Back to front, each with its view depth.
    pub(super) draws: Vec<(RibbonDraw, f32)>,
    line: Line,
    heads: Vec<(u64, u32)>,
}

/// The raw points of the strips a draw holds: its centroid is what sorts it.
#[derive(Default)]
struct Centroid {
    sum: Vec3,
    points: usize,
}

impl Ribbons {
    pub(super) fn collect(&mut self, scene: &Scene, camera: &Camera) {
        self.vertices.clear();
        self.indices.clear();
        self.draws.clear();
        let visible = |&id: &u32| {
            scene.world.is_active_in_hierarchy(id)
                && rusty_scene::layer_in_mask(scene.world.layer(id), camera.culling_mask)
        };
        let eye = (camera.position, camera.forward());
        for id in scene.world.ids_with_trail().into_iter().filter(visible) {
            let Some(trail) = scene.world.trail(id) else {
                continue;
            };
            let (first, mut centroid) = (self.indices.len(), Centroid::default());
            let head_first = trail.positions().rev();
            self.strip(head_first, false, &trail.style, &mut centroid);
            self.finish(first, centroid, &trail.style, eye);
        }
        for id in scene.world.ids_with_line().into_iter().filter(visible) {
            let Some(line) = scene.world.line(id) else {
                continue;
            };
            let points = line.world_positions(scene.world.local_to_world(id));
            let (first, mut centroid) = (self.indices.len(), Centroid::default());
            let points = points.iter().copied();
            self.strip(points, line.looping, &line.style, &mut centroid);
            self.finish(first, centroid, &line.style, eye);
        }
        // One draw per emitter: its trails share their style.
        let mut heads = std::mem::take(&mut self.heads);
        for id in scene.world.ids_with_particles().into_iter().filter(visible) {
            let Some(emitter) = scene.world.particles(id) else {
                continue;
            };
            if emitter.on_gpu() {
                continue;
            }
            let (first, mut centroid) = (self.indices.len(), Centroid::default());
            let style = &emitter.trails.style;
            let runtime = &emitter.runtime;
            for path in runtime.trails.walk(&runtime.particles, &mut heads) {
                self.strip(path, false, style, &mut centroid);
            }
            self.finish(first, centroid, style, eye);
        }
        self.heads = heads;
        back_to_front(&mut self.draws);
    }

    fn strip(
        &mut self,
        points: impl Iterator<Item = Vec3>,
        looping: bool,
        style: &RibbonStyle,
        centroid: &mut Centroid,
    ) {
        let mut own = Centroid::default();
        let points = points.inspect(|&p| {
            own.sum += p;
            own.points += 1;
        });
        let added = strip::build(
            points,
            looping,
            style,
            &mut self.line,
            &mut self.vertices,
            &mut self.indices,
        );
        if added > 0 {
            centroid.sum += own.sum;
            centroid.points += own.points;
        }
    }

    /// One draw of every index from `first` on, if any.
    fn finish(
        &mut self,
        first: usize,
        centroid: Centroid,
        style: &RibbonStyle,
        (cam_pos, cam_fwd): (Vec3, Vec3),
    ) {
        let count = (self.indices.len() - first) as u32;
        if count == 0 {
            return;
        }
        let draw = RibbonDraw {
            blend: style.blend,
            texture: style.texture.clone(),
            first: first as u32,
            count,
        };
        let centre = centroid.sum / centroid.points as f32;
        let depth = view_depth(centre, cam_pos, cam_fwd);
        self.draws.push((draw, depth));
    }
}
