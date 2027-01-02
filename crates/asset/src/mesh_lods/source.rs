use std::ops::Range;

use glam::Vec3;
use meshopt::{SimplifyOptions, VertexDataAdapter};

use crate::clusters;
use crate::mesh_data::{SubMesh, Vertex};

/// Against a position error of one mesh extent. At 0.5 a monkey of 15,744 triangles strayed 1.5
/// times as far.
const NORMAL_WEIGHT: f32 = 0.15;
/// Of the UVs' own span, so a tiled texture weighs as an unwrapped one.
const UV_WEIGHT: f32 = 0.5;
const JOINT_WEIGHT: f32 = 1.0;
/// `meshopt`'s advice.
const OVERDRAW_THRESHOLD: f32 = 1.05;

pub(super) struct Source<'a> {
    pub indices: &'a [u32],
    pub runs: Vec<Range<u32>>,
    pub positions: Vec<[f32; 3]>,
    /// Per vertex, the first at its position.
    pub welded: Vec<u32>,
    /// On a border of two runs: simplified apart, they must still meet.
    locked: Vec<bool>,
    traits: Vec<f32>,
    weights: Vec<f32>,
    skinned: Option<&'a [Vertex]>,
}

impl<'a> Source<'a> {
    pub fn of(sub: &'a SubMesh) -> Option<Self> {
        let indices: &[u32] = &sub.indices;
        let runs = clusters::runs_of(&sub.ranges, indices.len());
        let positions: Vec<[f32; 3]> = sub.vertices.iter().map(|v| v.position).collect();
        let readable = !indices.is_empty()
            && clusters::covers(&runs, indices.len() as u32)
            && indices.iter().all(|&i| (i as usize) < positions.len())
            && positions.iter().flatten().all(|c| c.is_finite());
        if !readable {
            return None;
        }
        let welded = meshopt::generate_position_remap(&adapter(&positions)?);
        let locked = borders(indices, &runs, &welded);
        let (traits, weights) = traits(sub);
        Some(Self {
            indices,
            runs,
            positions,
            welded,
            locked,
            traits,
            weights,
            skinned: sub.skin.as_ref().map(|_| &sub.vertices[..]),
        })
    }

    pub fn corners(&self, triangle: &[u32]) -> [Vec3; 3] {
        [0, 1, 2].map(|k| self.positions[triangle[k] as usize].into())
    }

    pub fn is_skinned(&self) -> bool {
        self.skinned.is_some()
    }

    pub fn bone(&self, triangle: &[u32]) -> u32 {
        let Some(vertices) = self.skinned else {
            return 0;
        };
        let pulls = || {
            let corners = triangle.iter().map(|&i| &vertices[i as usize]);
            corners.flat_map(|v| v.joint_indices.iter().zip(&v.joint_weights))
        };
        let pull = |of| {
            let own = pulls().filter(|(joint, _)| **joint == of);
            own.map(|(_, weight)| weight).sum::<f32>()
        };
        let strongest = pulls().fold((0, 0.0), |best, (&joint, _)| {
            let pull = pull(joint);
            if pull > best.1 || (pull == best.1 && joint < best.0) {
                (joint, pull)
            } else {
                best
            }
        });
        strongest.0
    }

    pub fn normal(&self, vertex: u32) -> Vec3 {
        let at = vertex as usize * self.weights.len();
        Vec3::from_slice(&self.traits[at..]).normalize_or_zero()
    }

    pub fn run(&self, run: Range<u32>) -> &'a [u32] {
        &self.indices[run.start as usize..run.end as usize]
    }

    pub fn full(&self) -> Vec<Vec<u32>> {
        let runs = self.runs.iter().cloned();
        runs.map(|run| self.run(run).to_vec()).collect()
    }

    pub fn simplified(&self, run: &[u32], triangles: usize) -> Vec<u32> {
        let Some(vertices) = adapter(&self.positions) else {
            return run.to_vec();
        };
        meshopt::simplify_with_attributes_and_locks(
            run,
            &vertices,
            &self.traits,
            &self.weights,
            self.weights.len() * size_of::<f32>(),
            &self.locked,
            triangles * 3,
            f32::MAX,
            SimplifyOptions::Sparse,
            None,
        )
    }

    pub fn ordered(&self, runs: &[Vec<u32>]) -> (Vec<u32>, Vec<Range<u32>>) {
        let mut out = Vec::with_capacity(runs.iter().map(Vec::len).sum());
        let place = |run: &Vec<u32>| {
            let start = out.len() as u32;
            let mut list = meshopt::optimize_vertex_cache(run, self.positions.len());
            if let Some(vertices) = adapter(&self.positions) {
                meshopt::optimize_overdraw_in_place(&mut list, &vertices, OVERDRAW_THRESHOLD);
            }
            out.extend(list);
            start..out.len() as u32
        };
        let placed = runs.iter().map(place).collect();
        (out, placed)
    }
}

fn adapter(positions: &[[f32; 3]]) -> Option<VertexDataAdapter<'_>> {
    VertexDataAdapter::new(bytemuck::cast_slice(positions), 12, 0).ok()
}

fn borders(indices: &[u32], runs: &[Range<u32>], welded: &[u32]) -> Vec<bool> {
    const NONE: u32 = u32::MAX;
    let mut owner = vec![NONE; welded.len()];
    let mut shared = vec![false; welded.len()];
    for (of, run) in runs.iter().enumerate() {
        for &i in &indices[run.start as usize..run.end as usize] {
            let at = welded[i as usize] as usize;
            shared[at] |= owner[at] != NONE && owner[at] != of as u32;
            owner[at] = of as u32;
        }
    }
    welded.iter().map(|&w| shared[w as usize]).collect()
}

/// What a collapse should not smear. A skinned vertex has where its joints sit, so a straight arm
/// keeps the loops its elbow bends at.
fn traits(sub: &SubMesh) -> (Vec<f32>, Vec<f32>) {
    let mut weights = vec![NORMAL_WEIGHT; 3];
    let mut uv_sets: Vec<fn(&Vertex) -> [f32; 2]> = vec![|v| v.tex_coords];
    if sub.vertices.iter().any(|v| v.lightmap_uv != [0.0; 2]) {
        uv_sets.push(|v| v.lightmap_uv);
    }
    for of in &uv_sets {
        weights.extend([UV_WEIGHT / span(sub.vertices.iter().map(of)); 2]);
    }
    let joints: Option<Vec<[f32; 3]>> = sub.skin.as_ref().map(|skin| {
        let at = skin.bind_global.iter();
        at.map(|m| m.w_axis.truncate().to_array()).collect()
    });
    if joints.is_some() {
        weights.extend([JOINT_WEIGHT / span(sub.vertices.iter().map(|v| v.position)); 3]);
    }
    let mut out = Vec::with_capacity(sub.vertices.len() * weights.len());
    for v in &sub.vertices {
        out.extend(v.normal);
        uv_sets.iter().for_each(|of| out.extend(of(v)));
        if let Some(joints) = &joints {
            out.extend(joint_point(v, joints));
        }
    }
    // A NaN would reach the collapse order of every vertex.
    out.iter_mut()
        .filter(|f| !f.is_finite())
        .for_each(|f| *f = 0.0);
    (out, weights)
}

fn joint_point(v: &Vertex, joints: &[[f32; 3]]) -> [f32; 3] {
    let mut out = [0.0; 3];
    for (&joint, &weight) in v.joint_indices.iter().zip(&v.joint_weights) {
        let at = joints.get(joint as usize).copied().unwrap_or_default();
        (0..3).for_each(|k| out[k] += at[k] * weight);
    }
    out
}

/// The longest side of the values' box, or 1.
fn span<const N: usize>(values: impl Iterator<Item = [f32; N]>) -> f32 {
    let (mut low, mut high) = ([f32::INFINITY; N], [f32::NEG_INFINITY; N]);
    for v in values {
        for k in 0..N {
            low[k] = low[k].min(v[k]);
            high[k] = high[k].max(v[k]);
        }
    }
    let side = (0..N).map(|k| high[k] - low[k]).fold(0.0, f32::max);
    if side.is_normal() {
        side
    } else {
        1.0
    }
}
