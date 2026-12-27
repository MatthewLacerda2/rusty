//! Resolves a particle emitter's *Mesh* shape against the World, this tick, and spawns
//! through it. Every birth goes through [`Scene::emit_particles`] or
//! [`Scene::emit_sub_particles`], or asks [`Scene::birth_source`] first.

use glam::Vec3;

use crate::Scene;
use rusty_components::particle::{AreaTable, BirthSource, EmitShape, MeshSurface};

/// What the target offers now.
enum Target {
    Mesh(MeshSurface),
    /// Destroyed or inactive.
    Gone,
    /// No triangle with an area.
    Bare,
}

impl Scene {
    /// Read the target in the pose it has now, so after the animation step for this tick's.
    pub fn birth_source(&mut self, id: u32) -> BirthSource {
        if self.world.particles(id).is_some_and(|p| p.dissolves()) {
            self.warn_cpu_dissolve(id);
            return BirthSource::Gone;
        }
        let Some((target, external, held)) = self.world.particles(id).and_then(|p| match p.shape {
            EmitShape::Mesh { target, external } => {
                Some((target, external, p.runtime.surface.clone()))
            }
            _ => None,
        }) else {
            return BirthSource::Shape;
        };
        let found = match target {
            Some(t) if !self.world.is_active_in_hierarchy(t) => Target::Gone,
            Some(t) => self.surface_of(t, held.as_ref()),
            None if external => Target::Gone,
            None => self.surface_of(id, held.as_ref()),
        };
        let lost = held.is_some();
        let (source, table, warning) = match found {
            Target::Mesh(s) => {
                let table = Some(s.table.clone());
                (BirthSource::Surface(s), table, None)
            }
            Target::Gone => {
                let why = "target is destroyed or inactive: it emits nothing";
                (BirthSource::Gone, held, Some(why))
            }
            Target::Bare if lost => {
                let why = "mesh is gone or has no area: it emits nothing";
                (BirthSource::Gone, held, Some(why))
            }
            Target::Bare => {
                let why = "there is no mesh with an area: it emits from the point";
                (BirthSource::Shape, None, Some(why))
            }
        };
        if let Some(mut p) = self.world.particles_mut(id) {
            p.runtime.surface = table;
            if let Some(why) = warning.filter(|_| !p.runtime.surface_warned) {
                p.runtime.surface_warned = true;
                log::warn!("[Particles] entity {id}: Mesh shape: {why}");
            }
        }
        source
    }

    fn warn_cpu_dissolve(&mut self, id: u32) {
        let told =
            (self.world.particles(id)).is_none_or(|p| p.on_gpu() || p.runtime.surface_warned);
        if let Some(mut p) = self.world.particles_mut(id).filter(|_| !told) {
            p.runtime.surface_warned = true;
            log::warn!("[Particles] entity {id}: Dissolve shape: a Cpu emitter emits nothing: set simulation to \"Gpu\"");
        }
    }

    fn surface_of(&self, id: u32, held: Option<&std::sync::Arc<AreaTable>>) -> Target {
        let Some(mesh) = self.world.mesh(id) else {
            return Target::Bare;
        };
        let scale = self.world.lossy_scale(id);
        let table = AreaTable::of(held, &mesh, scale);
        if table.is_empty() || scale == Vec3::ZERO {
            return Target::Bare;
        }
        // The pose the bones have now: the drawn palette is built at `Render`, which a
        // headless tick never reaches.
        let mut palette = Vec::new();
        if !(mesh.is_skinned() && self.skin_palette(id, &mut palette)) {
            palette = mesh.active_palette().to_vec();
        }
        Target::Mesh(MeshSurface {
            vertices: mesh.vertices.clone(),
            indices: mesh.indices.clone(),
            table,
            local_to_world: self.world.local_to_world(id),
            palette,
        })
    }

    /// `Particles.Emit` and `Burst`: `count` births where the emitter stands. Returns how
    /// many spawned.
    pub fn emit_particles(&mut self, id: u32, count: impl Into<Option<u32>>) -> u32 {
        let source = self.birth_source(id);
        let frame = self.world.emitter_frame(id);
        self.world.particles_mut(id).map_or(0, |mut p| {
            let count = count.into().unwrap_or(p.burst_count);
            p.emit_from_source(frame, count, &source)
        })
    }

    /// A sub-emitter's `burst_count` at a particle's `position`.
    pub fn emit_sub_particles(&mut self, id: u32, position: Vec3, velocity: Vec3) {
        let source = self.birth_source(id);
        let frame = self.world.emitter_frame(id);
        if let Some(mut p) = self.world.particles_mut(id) {
            let count = p.burst_count;
            p.emit_sub(frame, position, velocity, count, &source);
        }
    }
}
