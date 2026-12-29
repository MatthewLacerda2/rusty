//! A Transparent run tints, a Cutout one has holes.

use std::sync::Arc;

use glam::{Vec2, Vec3};
use rusty_components::{BlendMode, MaterialAsset, RenderFace, UvMapping};
use rusty_scene::rules::material::{uv_st, world_scale};

use super::input::BakeMesh;
use super::maps::{AlphaMap, Clip};

#[derive(Clone, Debug, Default)]
pub enum Skin {
    #[default]
    Solid,
    /// `opacity`: the share of the light behind it that it takes, its tint aside; one that
    /// `multiplies` only tints.
    Pane {
        opacity: f32,
        multiplies: bool,
    },
    Cut(Cutout),
}

impl Skin {
    /// `alpha`: the base map's average.
    pub(super) fn pane(m: &MaterialAsset, alpha: f32) -> Self {
        let opacity = match m.blend_mode {
            BlendMode::Additive => 0.0,
            _ => (m.alpha * alpha).clamp(0.0, 1.0),
        };
        Self::Pane {
            opacity,
            multiplies: m.blend_mode == BlendMode::Multiply,
        }
    }

    pub(crate) fn opacity(&self) -> f32 {
        match self {
            Self::Pane { opacity, .. } => *opacity,
            Self::Solid | Self::Cut(_) => 0.0,
        }
    }

    /// The share its map leaves.
    pub(super) fn left(&self) -> f32 {
        match self {
            Self::Cut(cut) => cut.clip().map_or(1.0, |c| c.share()),
            Self::Solid | Self::Pane { .. } => 1.0,
        }
    }
}

/// The light one crossing leaves: tinted by the surface's colour as far as it covers.
pub(super) fn crossing(colour: Vec3, opacity: f32, multiplies: bool) -> Vec3 {
    let through = if multiplies { 1.0 } else { 1.0 - opacity };
    Vec3::ONE.lerp(colour, opacity) * through
}

#[derive(Clone, Debug)]
pub struct Cutout {
    pub cutoff: f32,
    pub map: Option<Arc<AlphaMap>>,
    mapping: UvMapping,
    st: [f32; 4],
    scale: f32,
    /// `Back`: normals turned.
    turned: bool,
}

impl Cutout {
    pub fn of(m: &MaterialAsset, map: Option<Arc<AlphaMap>>) -> Self {
        Self {
            cutoff: m.alpha_cutoff,
            map,
            mapping: m.uv_mapping,
            st: uv_st(m),
            scale: world_scale(m),
            turned: m.render_face == RenderFace::Back,
        }
    }

    pub(super) fn clip(&self) -> Option<Clip> {
        let map = self.map.clone()?;
        let cutoff = self.cutoff;
        Some(Clip { map, cutoff })
    }

    pub(super) fn opens(&self, mesh: &BakeMesh, faded: bool) -> bool {
        let least = |a: Option<u8>| f32::from(a.unwrap_or(u8::MAX)) / 255.0;
        let texel = least(
            self.map
                .as_ref()
                .and_then(|m| m.texels.iter().min().copied()),
        );
        texel * least(mesh.colors.iter().filter(|_| faded).map(|c| c[3]).min()) < self.cutoff
    }

    /// Triplanar takes the heaviest projection, where the renderer blends.
    fn uv(&self, uv0: Vec2, at: Vec3, face: Vec3, normal: Vec3) -> Vec2 {
        let (p, n) = (at * self.scale, face.abs());
        let [sx, sy, ox, oy] = self.st;
        let tiled = |u, v| Vec2::new(u, v) * Vec2::new(sx, sy) + Vec2::new(ox, oy);
        let side = |a: f32| if a < 0.0 { -1.0 } else { 1.0 };
        let out = if self.turned { -normal } else { normal };
        // `forward::mapping::turned`.
        let turned = |t: f32, side: f32| if side < 0.0 { 1.0 - t } else { t };
        let wall = |u, side_u| {
            let t = tiled(u, p.y);
            Vec2::new(turned(t.x, side_u), 1.0 - t.y)
        };
        let uv = match self.mapping {
            UvMapping::Uv0 => tiled(uv0.x, uv0.y),
            UvMapping::Planar => tiled(p.x, p.z),
            UvMapping::Triplanar if n.x > n.y && n.x >= n.z => wall(p.z, -side(out.x)),
            UvMapping::Triplanar if n.z > n.y => wall(p.x, side(out.z)),
            UvMapping::Triplanar => {
                let t = tiled(p.x, p.z);
                Vec2::new(t.x, turned(t.y, side(out.y)))
            }
        };
        if uv.is_finite() {
            uv
        } else {
            Vec2::ZERO
        }
    }
}

/// A Cutout run's triangle: at each corner, its map's UV and the vertex alpha.
#[derive(Clone, Debug)]
pub struct CutTri {
    pub corners: [Vec3; 3],
    cutoff: f32,
    map: Option<Arc<AlphaMap>>,
}

impl CutTri {
    /// `first`: its place in `mesh.indices`.
    pub fn of(mesh: &BakeMesh, first: u32) -> Option<Self> {
        let Skin::Cut(cut) = &mesh.run_at(first).skin else {
            return None;
        };
        let v = [0, 1, 2].map(|k| mesh.indices[(first + k) as usize] as usize);
        let [a, b, c] = v.map(|i| mesh.positions[i]);
        let face = (b - a).cross(c - a);
        let corner = |k: usize| {
            let i = v[k];
            let uv0 = mesh.uvs.get(i).copied().unwrap_or_default();
            let normal = v.iter().filter_map(|&i| mesh.normals.get(i)).sum();
            let uv = cut.uv(uv0, mesh.positions[i], face, normal);
            uv.extend(f32::from(mesh.corner_color(first, k as u32)[3]) / 255.0)
        };
        Some(Self {
            corners: [0, 1, 2].map(corner),
            cutoff: cut.cutoff,
            map: cut.map.clone(),
        })
    }

    /// Whether the point `u` along its first edge, `v` along its second is a hole.
    pub(super) fn open(&self, u: f32, v: f32) -> bool {
        let [a, b, c] = self.corners;
        let at = a * (1.0 - u - v) + b * u + c * v;
        let texel = self.map.as_ref().map_or(1.0, |m| m.at(at.truncate()));
        texel * at.z < self.cutoff
    }
}
