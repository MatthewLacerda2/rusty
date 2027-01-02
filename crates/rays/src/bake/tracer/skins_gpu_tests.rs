//! The GPU tracer tints what comes through a pane and passes a Cutout's holes as the CPU's does,
//! and each of them changes the light.

use std::sync::Arc;

use glam::{Vec2, Vec3};

use super::glow_gpu_tests::{alike, sheet, with};
use rusty_asset::sidecar::WrapMode;
use rusty_components::MaterialAsset;
use rusty_lighting::lightmap::{AlphaMap, BakeMesh, Cutout, Paint, Skin};

/// Under the lamp and the ceiling, over a floor the panel lights from aside.
fn pane(opacity: f32, multiplies: bool) -> BakeMesh {
    let mut m = sheet(false);
    m.runs[0].albedo = Vec3::new(0.9, 0.2, 0.05);
    m.runs[0].occludes = false;
    m.runs[0].skin = Skin::Pane {
        opacity,
        multiplies,
    };
    m
}

#[test]
fn gpu_a_pane_tints_the_light_as_the_cpus() {
    let clear = with(pane(0.0, false));
    alike("pane", &clear, &with(pane(0.6, false)), (true, true));
    alike("multiply", &clear, &with(pane(0.8, true)), (false, true));
    let mut faded = pane(0.9, false);
    let [solid, gone] = [[255; 4], [128, 255, 128, 0]];
    faded.runs[0].vertex_colors = true;
    faded.colors = vec![solid, gone, gone, solid];
    alike("faded", &clear, &with(faded), (false, true));
}

/// Half a millimetre thick, and a sheet backed by its own reverse.
#[test]
fn gpu_a_closed_pane_tints_on_both_its_faces_as_the_cpus() {
    let one = with(pane(0.6, false));
    let mut closed = one.clone();
    let mut other = pane(0.6, false);
    other.indices.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
    let mut backed = one.clone();
    backed.meshes.push(other.clone());
    other.positions.iter_mut().for_each(|p| p.y += 5e-4);
    closed.meshes.push(other);
    alike("closed", &one, &closed, (false, true));
    alike("backed", &closed, &backed, (false, true));
}

#[test]
fn gpu_a_pane_before_a_glowing_one_tints_it_as_the_cpus() {
    let mut lit = with(pane(0.0, false));
    let mut glow = pane(0.0, false);
    glow.positions.iter_mut().for_each(|p| p.y = 1.5);
    glow.runs[0].emissive = Vec3::new(4.0, 4.0, 1.0);
    lit.meshes.push(glow.clone());
    let mut tinted = with(pane(0.6, false));
    tinted.meshes.push(glow);
    alike("glow past a pane", &lit, &tinted, (true, true));
}

/// Stripes of 5 texels, so a row ends inside a word, under each wrap past the map's edge.
#[test]
fn gpu_a_cutout_lets_light_through_its_holes_as_the_cpus() {
    let solid = with(sheet(false));
    for wrap in WrapMode::ALL {
        for glow in [0.0, 3.0] {
            let row = [255, 0, 0, 255, 0];
            let map = AlphaMap::new(
                (5, 3),
                wrap,
                |x, y| if y == 1 { 255 } else { row[x as usize] },
            );
            let mut cut = sheet(false);
            cut.uvs = vec![Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
            let material = MaterialAsset {
                tiling: [1.7, 2.3],
                offset: [-0.6, 0.2],
                ..MaterialAsset::default()
            };
            cut.runs[0].skin = Skin::Cut(Cutout::of(&material, Some(Arc::new(map))));
            cut.runs[0].emissive = Vec3::splat(glow);
            let mut faded = cut.clone();
            faded.runs[0].vertex_colors = true;
            faded.colors = vec![[255; 4], [255, 255, 255, 0], [255; 4], [255; 4]];
            for (what, m) in [("cut", cut), ("faded cut", faded)] {
                let name = format!("{what}, {}, glow {glow}", wrap.name());
                alike(&name, &solid, &with(m), (false, true));
            }
        }
    }
}

/// Four samples along each edge, every one its own colour and glow; the vertices' colours are in
/// them already.
fn painted(mut m: BakeMesh, glow: f32) -> BakeMesh {
    let sample = |n: u32| {
        let part = |k: u32| (n * k % 7) as f32 / 6.0;
        let c = Vec3::new(part(1), part(2), part(3));
        [c, c * glow]
    };
    m.runs[0].vertex_colors = true;
    m.colors = vec![[10, 200, 90, 255]; 4];
    let samples: Vec<_> = (0..20).map(sample).collect();
    m.runs[0].paint = Some(Arc::new(Paint::of(&[4, 4], &samples)));
    m.runs[0].emissive = Vec3::splat(0.5 * glow);
    m
}

#[test]
fn gpu_a_painted_surface_bounces_glows_and_tints_as_the_cpus() {
    let plain = with(sheet(false));
    for glow in [0.0, 6.0] {
        let name = format!("painted sheet, glow {glow}");
        alike(
            &name,
            &plain,
            &with(painted(sheet(false), glow)),
            (glow > 0.0, false),
        );
        let name = format!("painted pane, glow {glow}");
        let clear = with(pane(0.0, false));
        alike(
            &name,
            &clear,
            &with(painted(pane(0.9, false), glow)),
            (true, true),
        );
    }
}
