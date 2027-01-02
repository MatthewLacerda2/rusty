//! The tracer tests' primitive scenes: a floor and a floating crate under one light.

use glam::{Vec2, Vec3};
use rusty_lighting::lightmap::{
    AreaShape, BakeLight, BakeMesh, BakeRun, BakeScene, LightShape, TexelPoint,
};
use rusty_scene::lighting::settings::BakeSettings;

/// Texels a side of the floor's grid.
pub const SIDE: u32 = 24;
/// The floor's half width.
const HALF: f32 = 4.0;

fn run(end: u32) -> BakeRun {
    BakeRun {
        end,
        albedo: Vec3::splat(0.5),
        emissive: Vec3::ZERO,
        occludes: true,
        two_sided: false,
        ..Default::default()
    }
}

fn floor() -> BakeMesh {
    let corners = [(-HALF, HALF), (HALF, HALF), (HALF, -HALF), (-HALF, -HALF)];
    BakeMesh {
        entity: 1,
        positions: corners.map(|(x, z)| Vec3::new(x, 0.0, z)).to_vec(),
        normals: vec![Vec3::Y; 4],
        lightmap_uvs: vec![Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
        indices: vec![0, 1, 2, 0, 2, 3],
        runs: vec![run(6)],
        ..Default::default()
    }
}

/// A closed box, faces outward.
pub fn crate_box(min: Vec3, max: Vec3) -> BakeMesh {
    let corner = |i: u32| Vec3::select(glam::BVec3::new(i & 1 > 0, i & 2 > 0, i & 4 > 0), max, min);
    #[rustfmt::skip]
    let quads = [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]];
    BakeMesh {
        entity: 2,
        positions: (0..8).map(corner).collect(),
        normals: vec![Vec3::Y; 8],
        lightmap_uvs: vec![Vec2::ZERO; 8],
        indices: (quads.iter())
            .flat_map(|q| [q[0], q[1], q[2], q[0], q[2], q[3]])
            .collect(),
        runs: vec![run(36)],
        ..Default::default()
    }
}

/// One light of each shape, all above the floor's centre, baking direct light into channel 0.
pub fn shapes() -> [(&'static str, LightShape); 4] {
    let (position, down) = (Vec3::new(0.3, 4.0, -0.2), Vec3::NEG_Y);
    let spot = LightShape::Spot {
        position,
        direction: down,
        range: 12.0,
        cos_inner: 30f32.to_radians().cos(),
        cos_outer: 50f32.to_radians().cos(),
    };
    let area = AreaShape {
        center: position,
        right: Vec3::X * 1.5,
        up: Vec3::Z * 1.5,
        forward: down,
        range: 12.0,
    };
    [
        (
            "directional",
            LightShape::Directional {
                direction: Vec3::new(0.4, -1.0, 0.25).normalize(),
            },
        ),
        (
            "point",
            LightShape::Point {
                position,
                range: 12.0,
            },
        ),
        ("spot", spot),
        ("area", LightShape::Area(area)),
    ]
}

pub fn scene(shape: LightShape) -> BakeScene {
    let radiance = match shape {
        LightShape::Directional { .. } => Vec3::new(3.0, 2.8, 2.5),
        _ => Vec3::new(40.0, 36.0, 30.0),
    };
    BakeScene {
        meshes: vec![
            floor(),
            crate_box(Vec3::new(-1.0, 1.0, -1.0), Vec3::new(1.0, 2.0, 1.0)),
        ],
        lights: vec![BakeLight {
            shape,
            radiance,
            bakes_direct: true,
            mask_channel: Some(0),
        }],
        ..Default::default()
    }
}

/// The floor's texel grid: the whole map of mesh 0.
pub fn grid() -> Vec<(u32, TexelPoint)> {
    let step = 2.0 * HALF / SIDE as f32;
    let point = |i: u32| {
        let (x, z) = ((i % SIDE) as f32 + 0.5, (i / SIDE) as f32 + 0.5);
        let position = Vec3::new(-HALF + x * step, 0.0, -HALF + z * step);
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

/// 64 direct samples: an 8 × 8 strata set, so an Area light runs its probe and checks.
pub fn settings(seed: u64) -> BakeSettings {
    BakeSettings {
        seed,
        direct_samples: 64,
        ..Default::default()
    }
}
