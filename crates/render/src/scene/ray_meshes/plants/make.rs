//! The worker's half: it reads what it is given and files, never the scene.

use std::ops::Range;
use std::path::Path;

use glam::{Mat4, Vec3};

use super::kept;
use super::plant::{crown, Part};
use crate::scene::MeshHandle;
use rusty_asset::mesh_data::Shared;
use rusty_components::mesh::{MeshRevision, Vertex};
use rusty_lighting::plant::{faces_of, Shape, Tint, DEFAULT_FILL};
use rusty_scene::mesh_library::Geometry;

#[derive(Clone)]
pub(super) struct Source {
    pub vertices: Shared<Vertex>,
    pub indices: Shared<u32>,
    pub runs: Vec<(Part, Range<u32>)>,
    /// For the next start.
    pub keep: bool,
}

#[derive(Clone, Default)]
pub(super) struct Ask {
    pub shapes: Vec<(MeshHandle, MeshRevision, Source)>,
    pub tints: Vec<Tint>,
}

impl Ask {
    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty() && self.tints.is_empty()
    }
}

/// Empty of a mesh that is mostly no plant.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Grown {
    pub shape: Shape,
    /// Each run's area, and its colours summed over it: white, then as painted.
    pub runs: Vec<(f32, [Vec3; 2])>,
}

impl Grown {
    /// Nothing of a mesh whose still, solid part is the larger: ivy on a wall is no reason to
    /// make the house a ball.
    pub fn of(source: &Source) -> Self {
        let (mut leaves, mut wood, mut runs) = (Vec::new(), Vec::new(), Vec::new());
        let (mut plant, mut still) = (0.0, 0.0);
        let crown = crown(&source.runs);
        for (part, run) in &source.runs {
            let corners = &source.indices[run.start as usize..run.end as usize];
            let (faces, colours) = faces_of(&source.vertices, corners, Mat4::IDENTITY);
            let area: f32 = faces.iter().map(|(_, area)| area).sum();
            runs.push((area, colours));
            match part {
                Part::Clear => continue,
                Part::Still => still += area,
                Part::Leaf | Part::Bends => plant += area,
            }
            match *part == crown {
                true => leaves.extend(faces),
                false => wood.extend(faces),
            }
        }
        if !(plant > still && plant.is_finite()) {
            return Self::default();
        }
        let shape = Shape::of((&leaves, &wood), Mat4::IDENTITY, DEFAULT_FILL);
        let shape = shape.filter(|s| s.corners.iter().all(|c| c.is_finite()));
        shape.map_or_else(Self::default, |shape| Self { shape, runs })
    }

    pub fn geometry(&self) -> Geometry {
        let corners = self.shape.corners.iter();
        let vertices: Vec<Vertex> = corners
            .map(|&at| Vertex::new(at, Vec3::Y, [0.0; 2]))
            .collect();
        let indices = self.shape.triangles.concat();
        (vertices.into(), indices.into())
    }
}

pub(super) struct Made {
    pub shapes: Vec<(MeshHandle, MeshRevision, Option<Grown>)>,
    pub tints: Vec<(Tint, Option<Vec3>)>,
}

impl Made {
    pub fn nothing(asked: &Ask) -> Self {
        let shapes = asked.shapes.iter().map(|(h, r, _)| (*h, *r, None));
        Self {
            shapes: shapes.collect(),
            tints: asked.tints.iter().map(|t| (t.clone(), None)).collect(),
        }
    }
}

/// `folder` holds what an earlier run made.
pub(super) fn make(asked: &Ask, folder: Option<&Path>) -> Made {
    let shapes = asked.shapes.iter().map(|(shape, revision, source)| {
        let grown = match source.keep {
            true => kept::shape(folder, source),
            false => Grown::of(source),
        };
        (*shape, *revision, Some(grown))
    });
    let tints = asked.tints.iter();
    Made {
        shapes: shapes.collect(),
        tints: tints.map(|t| (t.clone(), kept::mean(folder, t))).collect(),
    }
}
