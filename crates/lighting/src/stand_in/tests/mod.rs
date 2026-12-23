mod atlas;
mod boxed;
mod counted;
mod shape;

use rusty_scene::test_levels::block;
use rusty_scene::Scene;

use super::*;
use crate::lightmap::{BakeProgress, MapReads, UnreadScene};

fn read(scene: &Scene) -> BakeScene {
    let reads = MapReads::averages(&|_, _| None);
    let piece = UnreadScene::for_probes(scene).read(reads, &BakeProgress::default());
    piece.expect("nothing cancels it")
}

fn made(scene: &Scene) -> Option<Geometry> {
    geometry(&read(scene), &StandInSettings::default())
}

fn triangles(g: &Geometry) -> usize {
    g.indices.len() / 3
}

fn bounds(g: &Geometry) -> (Vec3, Vec3) {
    let empty = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    let corners = g.indices.iter().map(|&i| g.vertices[i as usize].position);
    corners.fold(empty, |(min, max), p| (min.min(p), max.max(p)))
}

/// Two rows of towers across a street, on a pavement, with a lamp by each tower.
fn street(towers: u32) -> Scene {
    let mut scene = Scene::new();
    let length = towers as f32 * 5.0;
    block(
        &mut scene,
        "Ground",
        Vec3::new(0.0, -0.1, 0.0),
        Vec3::new(length, 0.0, 40.0),
    );
    for i in 0..towers {
        let x = i as f32 * 5.0;
        for z in [0.0, 28.0] {
            let height = 10.0 + (i * 7 % 5) as f32;
            block(
                &mut scene,
                "Tower",
                Vec3::new(x, 0.0, z),
                Vec3::new(x + 5.0, height, z + 12.0),
            );
        }
        block(
            &mut scene,
            "Lamp",
            Vec3::new(x, 0.0, 14.0),
            Vec3::new(x + 0.1, 5.0, 14.1),
        );
    }
    scene
}

/// The height of the topmost surface over `(x, z)`.
fn height_at(g: &Geometry, x: f32, z: f32) -> f32 {
    let heights = g.indices.chunks_exact(3).filter_map(|t| {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| g.vertices[i as usize].position);
        let n = (b - a).cross(c - a);
        let at = Vec3::new(x, a.y - ((x - a.x) * n.x + (z - a.z) * n.z) / n.y, z);
        let inside = [(a, b), (b, c), (c, a)].map(|(p, q)| (q - p).cross(at - p).dot(n) >= -1e-3);
        (n.y.abs() > 1e-6 && inside == [true; 3]).then_some(at.y)
    });
    heights.fold(f32::NEG_INFINITY, f32::max)
}
