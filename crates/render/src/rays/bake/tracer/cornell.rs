//! The indirect tests' primitive scene: a Cornell-style box (red and green side walls, an Area
//! light under the ceiling, an emissive panel on the back wall), open to the sky at the front.

use glam::{Vec2, Vec3};
use rusty_lighting::lightmap::TexelPoint;
use rusty_lighting::lightmap::{AreaShape, BakeLight, BakeMesh, BakeRun, BakeScene, LightShape};
use rusty_scene::lighting::settings::BakeSettings;
use rusty_scene::AmbientRadiance;

/// Texels a side of the floor's grid.
const SIDE: u32 = 16;
/// The box's half width and its height.
const HALF: f32 = 2.0;
const HEIGHT: f32 = 3.0;

/// One quad facing `right × up`, one run.
fn quad(center: Vec3, (right, up): (Vec3, Vec3), albedo: Vec3, emissive: Vec3) -> BakeMesh {
    let normal = right.cross(up).normalize();
    let corners = [-right - up, right - up, right + up, -right + up];
    BakeMesh {
        positions: corners.iter().map(|c| center + *c).collect(),
        normals: vec![normal; 4],
        lightmap_uvs: vec![Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
        indices: vec![0, 1, 2, 0, 2, 3],
        runs: vec![BakeRun {
            end: 6,
            albedo,
            emissive,
            occludes: true,
            two_sided: false,
            ..Default::default()
        }],
        ..Default::default()
    }
}

/// What lights the box: its Area light, its emissive panel, the sky through the opening.
#[derive(Clone, Copy)]
pub struct Lit {
    pub lamp: bool,
    pub panel: bool,
    pub sky: bool,
}

pub const ALL: Lit = Lit {
    lamp: true,
    panel: true,
    sky: true,
};

/// The box; its floor is mesh 0.
pub fn cornell(lit: Lit) -> BakeScene {
    let (x, y, z) = (Vec3::X * HALF, Vec3::Y * HEIGHT * 0.5, Vec3::Z * HALF);
    let white = Vec3::splat(0.7);
    let mid = Vec3::Y * HEIGHT * 0.5;
    let mut meshes = vec![
        quad(Vec3::ZERO, (z, x), white, Vec3::ZERO),
        quad(Vec3::Y * HEIGHT, (x, z), white, Vec3::ZERO),
        quad(mid - z, (x, y), white, Vec3::ZERO),
        quad(mid - x, (y, z), Vec3::new(0.7, 0.1, 0.1), Vec3::ZERO),
        quad(mid + x, (z, y), Vec3::new(0.1, 0.7, 0.1), Vec3::ZERO),
    ];
    if lit.panel {
        let at = mid - z * 0.99;
        let glow = Vec3::new(6.0, 4.5, 3.0);
        meshes.push(quad(at, (Vec3::X * 0.4, Vec3::Y * 0.3), white, glow));
    }
    let area = AreaShape {
        center: Vec3::Y * (HEIGHT - 0.05),
        right: Vec3::X * 1.2,
        up: Vec3::Z * 1.2,
        forward: Vec3::NEG_Y,
        range: 10.0,
    };
    let lights = match lit.lamp {
        true => vec![BakeLight {
            shape: LightShape::Area(area),
            radiance: Vec3::new(8.0, 7.2, 6.0),
            bakes_direct: true,
            mask_channel: Some(0),
        }],
        false => Vec::new(),
    };
    let sky = match lit.sky {
        true => AmbientRadiance::Hemisphere(Vec3::new(0.6, 0.7, 1.0)),
        false => AmbientRadiance::default(),
    };
    for (i, m) in meshes.iter_mut().enumerate() {
        m.entity = i as u32 + 1;
    }
    BakeScene {
        meshes,
        lights,
        sky,
        ..Default::default()
    }
}

/// The floor's texel grid, a little inside the walls.
pub fn floor() -> Vec<(u32, TexelPoint)> {
    let span = 2.0 * (HALF - 0.1);
    let step = span / SIDE as f32;
    let point = |i: u32| {
        let (u, v) = ((i % SIDE) as f32 + 0.5, (i / SIDE) as f32 + 0.5);
        let position = Vec3::new(-span * 0.5 + u * step, 0.0, -span * 0.5 + v * step);
        let p = TexelPoint {
            index: i,
            position,
            normal: Vec3::Y,
            first: 0,
        };
        (0, p)
    };
    (0..SIDE * SIDE).map(point).collect()
}

/// `samples` paths of `bounces`, 16 a pass, and 16 direct samples.
pub fn settings(seed: u64, samples: u32, bounces: u32) -> BakeSettings {
    BakeSettings {
        seed,
        samples,
        samples_per_pass: 16,
        bounces,
        direct_samples: 16,
        ..Default::default()
    }
}
