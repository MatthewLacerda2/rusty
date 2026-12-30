//! What a surface shader draws is what a bake's rays bounce, see glow and are tinted by.

use std::sync::Arc;

use glam::Vec3;

use super::pane_tests::{ceiling, lamp, lit, near, pane, scene, THROUGH};
use super::*;

/// The two triangles of a quad, one sample each.
fn two(first: Drawn, second: Drawn) -> Option<Arc<Paint>> {
    Some(Arc::new(Paint {
        tris: vec![[0, 1], [1, 1]],
        ..Paint::of(&[1, 1], &[first, second])
    }))
}

fn painted(mut mesh: BakeMesh, first: Drawn, second: Drawn) -> BakeMesh {
    mesh.runs[0].paint = two(first, second);
    mesh.settle_paints();
    mesh
}

/// Each triangle a run of its own colours, as the paint has it.
fn split(mesh: &BakeMesh, colours: [Drawn; 2]) -> BakeMesh {
    let mut out = mesh.clone();
    let run = |(k, [albedo, emissive]): (u32, Drawn)| BakeRun {
        end: 3 * k + 3,
        albedo,
        emissive,
        ..mesh.runs[0].clone()
    };
    out.runs = (0..).zip(colours).map(run).collect();
    out
}

#[test]
fn a_painted_surface_glows_and_bounces_as_its_samples_do() {
    let [red, blue] = [Vec3::new(1.0, 0.2, 0.0), Vec3::new(0.0, 0.2, 1.0)];
    let glow = [[Vec3::ZERO, red * 4.0], [Vec3::ZERO, Vec3::ZERO]];
    let bounce = [[red, Vec3::ZERO], [blue, Vec3::ZERO]];
    let sun = lamp(LightShape::Directional {
        direction: Vec3::new(0.0, 1.0, 0.0),
    });
    for (colours, lights) in [(glow, vec![]), (bounce, vec![sun])] {
        let mut plain = ceiling(2.0, 1.5, Vec3::ZERO);
        // In the samples already.
        plain.runs[0].vertex_colors = true;
        plain.colors = vec![[255; 4]; 4];
        let want = lit(&scene(vec![split(&plain, colours)], lights.clone(), 0.0));
        plain.colors = vec![[9, 9, 9, 255]; 4];
        let mesh = painted(plain, colours[0], colours[1]);
        let got = lit(&scene(vec![mesh], lights, 0.0));
        assert!(want.0.indirect.max_element() > 0.1, "{:?}", want.0);
        near(got.0.indirect, want.0.indirect, "texel");
        near(got.1, want.1, "probe");
    }
}

#[test]
fn a_painted_pane_tints_by_its_samples_and_its_material_s_opacity() {
    let red = Vec3::new(1.0, 0.25, 0.0);
    let mut plain = pane(2.0, 0.4, false);
    plain.runs[0].albedo = Vec3::ZERO;
    let mesh = painted(plain, [red, Vec3::ZERO], [red, Vec3::ZERO]);
    let open = lit(&scene(Vec::new(), Vec::new(), 1.0));
    let got = lit(&scene(vec![mesh], Vec::new(), 1.0));
    near(got.0.indirect, open.0.indirect * THROUGH, "sky");
}
