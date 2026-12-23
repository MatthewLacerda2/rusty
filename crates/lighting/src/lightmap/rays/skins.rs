use glam::{Vec3, Vec4};

use super::super::input::{BakeMesh, BakeScene};
use super::super::skin::{crossing, CutTri, Skin};
use super::{Hit, Rays, Tri, NO_LAMP, NO_SKIN};

pub(in crate::lightmap) enum TriSkin {
    Pane {
        albedo: Vec3,
        opacity: f32,
        multiplies: bool,
        /// Per corner, scaling the colour and the opacity.
        colors: [Vec4; 3],
    },
    Cut(CutTri),
}

impl TriSkin {
    fn of(mesh: &BakeMesh, first: u32) -> Option<Self> {
        let run = mesh.run_at(first);
        match run.skin {
            Skin::Cut(_) if run.occludes => CutTri::of(mesh, first).map(Self::Cut),
            Skin::Pane {
                opacity,
                multiplies,
            } if run.tints() => Some(Self::Pane {
                albedo: run.albedo,
                opacity,
                multiplies,
                colors: [0, 1, 2].map(|k| {
                    let at = mesh.indices[(first + k) as usize] as usize;
                    Vec4::from(mesh.color_at(at).map(f32::from)) / 255.0
                }),
            }),
            Skin::Solid | Skin::Pane { .. } | Skin::Cut(_) => None,
        }
    }
}

/// What a bake's rays trace: every run that stops, tints or emits.
pub fn triangles(scene: &BakeScene) -> Vec<Tri> {
    soup(scene).0
}

fn soup(scene: &BakeScene) -> (Vec<Tri>, Vec<TriSkin>) {
    let (mut tris, mut skins) = (Vec::new(), Vec::new());
    for (m, mesh) in scene.meshes.iter().enumerate() {
        let (seen, blocks) = (mesh.cast_shadows.is_visible(), mesh.cast_shadows.casts());
        for (k, t) in mesh.indices.chunks_exact(3).enumerate() {
            let first = (k * 3) as u32;
            let run = mesh.run_at(first);
            let (solid, tints) = (run.occludes, run.tints());
            let glows = !solid && seen && run.emits();
            if !solid && !glows && !tints {
                continue;
            }
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.positions[i as usize]);
            let skin = TriSkin::of(mesh, first).map_or(NO_SKIN, |s| {
                skins.push(s);
                skins.len() as u32 - 1
            });
            tris.push(Tri {
                glows,
                filters: tints && seen,
                dims: tints && blocks,
                skin,
                lamp: mesh.lamp.unwrap_or(NO_LAMP),
                ..Tri::new(a, b, c, m as u32, first).with(seen && solid, blocks && solid)
            });
        }
    }
    (tris, skins)
}

impl Rays {
    pub(crate) fn of(scene: &BakeScene) -> Self {
        let (tris, skins) = soup(scene);
        Self::with_skins(tris, skins)
    }

    fn skin(&self, tri: usize) -> Option<&TriSkin> {
        let skin = self.tris[tri].skin;
        (skin != NO_SKIN).then(|| self.skins.get(skin as usize))?
    }

    /// Whether a ray stops where it meets triangle `i`, or passes a Cutout's hole.
    pub(super) fn is_solid(&self, i: u32, weights: &Vec3) -> bool {
        match self.skin(i as usize) {
            Some(TriSkin::Cut(cut)) => !cut.open(weights.y, weights.z),
            Some(TriSkin::Pane { .. }) | None => true,
        }
    }

    pub(super) fn crossing(&self, hit: &Hit) -> Vec3 {
        let Some(TriSkin::Pane {
            albedo,
            opacity,
            multiplies,
            colors: [a, b, c],
        }) = self.skin(hit.tri)
        else {
            return Vec3::ONE;
        };
        let color = *a * (1.0 - hit.u - hit.v) + *b * hit.u + *c * hit.v;
        crossing(albedo * color.truncate(), opacity * color.w, *multiplies)
    }
}
