use std::sync::Arc;

use glam::Vec3;

use super::build::{build, Node};
use crate::scene::SlotDraw;
use rusty_components::mesh::{clip_runs, Vertex};
use rusty_components::RenderFace;

/// `rt/tree.wgsl`'s `RT_LOW`: a [`Tri`] word's bits under its top byte.
pub(crate) const LOW: u32 = 0xff_ffff;

/// A run's word: its cull mode, then its material record's slot.
pub(crate) mod face {
    pub const SKIP: u32 = 0;
    pub const FRONT: u32 = 1;
    pub const BACK: u32 = 2;
    pub const BOTH: u32 = 3;
    /// A ray mesh's: past [`COLOR_SHIFT`] a colour, not a record.
    pub const STANDS_IN: u32 = 4;
    pub const RECORD_SHIFT: u32 = 3;
    pub const COLOR_SHIFT: u32 = 8;
}

pub(super) fn slot_face(slot: &SlotDraw) -> u32 {
    if slot.transparent || slot.clip.is_some() {
        return face::SKIP;
    }
    let code = match slot.face {
        RenderFace::Front => face::FRONT,
        RenderFace::Back => face::BACK,
        RenderFace::Both => face::BOTH,
    };
    code | slot.key.record << face::RECORD_SHIFT
}

/// A triangle's corners, its run (its material slot in the mesh) and its corners' vertex
/// colours. The words' [`LOW`] bits hold the run, then the second and third corners' RGB;
/// their top bytes, a channel each, the first corner's.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Tri {
    pub a: [f32; 3],
    pub word_a: u32,
    pub b: [f32; 3],
    pub word_b: u32,
    pub c: [f32; 3],
    pub word_c: u32,
}

/// Per corner: UV0 in `xy`, the lightmap UV in `zw`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct TriUv {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
}

impl Tri {
    pub(crate) fn corners(&self) -> [Vec3; 3] {
        [self.a, self.b, self.c].map(Vec3::from_array)
    }

    pub(crate) fn run(&self) -> u32 {
        self.word_a & LOW
    }
}

/// One mesh's own tree, in its local space, its node and triangle indices from 0.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct MeshTree {
    pub nodes: Vec<Node>,
    pub tris: Vec<Tri>,
    pub uvs: Vec<TriUv>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Runs {
    /// Triangles, their run.
    pub spans: Vec<(u32, u32)>,
    pub count: u32,
}

impl Runs {
    fn of(tris: &[Tri]) -> Self {
        let same = tris.chunk_by(|a, b| a.run() == b.run());
        let spans: Vec<_> = same.map(|s| (s.len() as u32, s[0].run())).collect();
        let count = spans.iter().map(|s| s.1 + 1).max().unwrap_or(0);
        Self { spans, count }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Extent {
    pub root: Option<Node>,
    pub nodes: u32,
    pub tris: u32,
    pub runs: Arc<Runs>,
}

impl MeshTree {
    pub(crate) fn extent(&self) -> Extent {
        Extent {
            root: self.nodes.first().copied(),
            nodes: self.nodes.len() as u32,
            tris: self.tris.len() as u32,
            runs: Arc::new(Runs::of(&self.tris)),
        }
    }

    pub(crate) fn build(
        vertices: &[Vertex],
        indices: &[u32],
        ranges: impl Iterator<Item = std::ops::Range<u32>>,
    ) -> Self {
        let mut tris = Vec::new();
        let mut uvs = Vec::new();
        let runs = clip_runs(ranges, indices.len() as u32);
        assert!(runs.len() <= LOW as usize, "a mesh's runs fit the run bits");
        for (run, range) in runs.iter().enumerate() {
            let range = range.start as usize..range.end as usize;
            for corners in indices[range].chunks_exact(3) {
                if let Some((tri, uv)) = triangle(vertices, corners, run as u32) {
                    tris.push(tri);
                    uvs.push(uv);
                }
            }
        }
        let bounds: Vec<(Vec3, Vec3)> = tris
            .iter()
            .map(|t| {
                let [a, b, c] = t.corners();
                (a.min(b).min(c), a.max(b).max(c))
            })
            .collect();
        let (nodes, order) = build(&bounds, super::build::TRIANGLES);
        Self {
            nodes,
            tris: order.iter().map(|&i| tris[i as usize]).collect(),
            uvs: order.iter().map(|&i| uvs[i as usize]).collect(),
        }
    }
}

fn triangle(vertices: &[Vertex], corners: &[u32], run: u32) -> Option<(Tri, TriUv)> {
    let v = |i: usize| vertices.get(corners[i] as usize);
    let (a, b, c) = (v(0)?, v(1)?, v(2)?);
    let p = |v: &Vertex| Vec3::from_array(v.position);
    let area = (p(b) - p(a)).cross(p(c) - p(a)).length_squared();
    if !(area > 0.0 && area.is_finite()) {
        return None;
    }
    let word = |low: u32, channel: usize| low | u32::from(a.color[channel]) << 24;
    let rgb = |v: &Vertex| u32::from_le_bytes(v.color) & LOW;
    let uv = |v: &Vertex| {
        [
            v.tex_coords[0],
            v.tex_coords[1],
            v.lightmap_uv[0],
            v.lightmap_uv[1],
        ]
    };
    let tri = Tri {
        a: a.position,
        word_a: word(run, 0),
        b: b.position,
        word_b: word(rgb(b), 1),
        c: c.position,
        word_c: word(rgb(c), 2),
    };
    Some((
        tri,
        TriUv {
            a: uv(a),
            b: uv(b),
            c: uv(c),
        },
    ))
}
