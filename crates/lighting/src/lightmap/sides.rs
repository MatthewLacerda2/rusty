use rusty_components::RenderFace;
use rusty_core::collections::Map;

use super::input::BakeMesh;

impl BakeMesh {
    /// Winds each run (its end, its face) toward the side its material draws, so the tracer
    /// knows only fronts and two-sided runs: a `Back` run takes its own vertices, their normals
    /// turned. A `mirrored` transform has turned every triangle over but no normal.
    pub(super) fn turn_to_drawn_side(&mut self, runs: &[(u32, RenderFace)], mirrored: bool) {
        let mut start = 0;
        for &(end, face) in runs {
            let run = start..end as usize;
            start = run.end;
            let back = face == RenderFace::Back;
            if back {
                let mut turned = Map::default();
                for at in run.clone() {
                    let vertex = self.indices[at];
                    let copy = *turned
                        .entry(vertex)
                        .or_insert_with(|| self.turned_copy(vertex as usize));
                    self.indices[at] = copy;
                }
            }
            if back != mirrored {
                let triangles = self.indices[run].chunks_exact_mut(3);
                triangles.for_each(|t| t.swap(1, 2));
            }
        }
    }

    fn turned_copy(&mut self, vertex: usize) -> u32 {
        self.positions.push(self.positions[vertex]);
        self.normals.push(-self.normals[vertex]);
        self.lightmap_uvs.push(self.lightmap_uvs[vertex]);
        if !self.uvs.is_empty() {
            self.uvs.push(self.uvs[vertex]);
        }
        if !self.colors.is_empty() {
            self.colors.push(self.colors[vertex]);
        }
        self.positions.len() as u32 - 1
    }
}
