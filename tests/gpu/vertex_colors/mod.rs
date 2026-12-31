//! A cube made in code with vertex colours (its front one, its side another) draws as its
//! material's base colour times the vertex colour where the material asks, lit and unlit; else, as
//! without one, as the material alone.

mod bake;

use glam::Vec3;
use rusty::components::mesh::primitives::generate_box;
use rusty::components::{MaterialAsset, MaterialComponent, MeshComponent};
use rusty::dev::capture::CaptureHost;
use rusty::dev::screenshot::capture_into;
use rusty::scene::{Camera, Scene};

const FRONT: [u8; 4] = [255, 102, 26, 255];
/// Its alpha 0, which an Opaque material ignores.
const SIDE: [u8; 4] = [51, 153, 255, 0];
const TINT: [f32; 3] = [0.9, 0.6, 0.8];
const SIZE: (u32, u32) = (96, 64);

/// Places a unit cube, faces +Z and +X coloured when `coloured`. It has no lightmap UVs.
fn cube(scene: &mut Scene, coloured: bool) -> u32 {
    let (vertices, indices) = generate_box(1.0, 1.0, 1.0);
    let vertices: Vec<_> = (vertices.into_iter())
        .map(|v| v.with_lightmap_uv([0.0; 2]))
        .map(|v| match v.normal {
            _ if !coloured => v,
            [_, _, z] if z > 0.5 => v.with_color(FRONT),
            [x, _, _] if x > 0.5 => v.with_color(SIDE),
            _ => v,
        })
        .collect();
    let id = scene.add_entity("Cube".to_string());
    let mesh = MeshComponent::new(format!("Cube {coloured}"), vertices, indices);
    scene.world.set_mesh(id, Some(mesh));
    let paint = MaterialComponent::new("Paint");
    scene.world.set_material(id, Some(paint));
    id
}

/// The front's and the side's middle pixels, or `None` without an adapter.
fn faces([coloured, asks]: [bool; 2], base_color: Vec3, is_lit: bool) -> Option<[[i32; 3]; 2]> {
    let mut scene = Scene::new();
    let id = cube(&mut scene, coloured);
    let material = MaterialAsset {
        base_color: base_color.to_array(),
        vertex_colors: asks,
        ..MaterialAsset::default()
    };
    scene.materials.insert("Paint".into(), material);
    // A light's own mesh draws unlit.
    let dark = rusty::components::LightComponent {
        intensity: 0.0,
        ..rusty::scene::create::default_light()
    };
    scene.world.set_light(id, (!is_lit).then_some(dark));
    let cam = Camera::new(Vec3::new(1.5, 0.0, 1.5), -135.0, 0.0);
    let out = crate::temp::file("vertex_colors.png");
    let mut host = CaptureHost::new();
    if !capture_into(&mut host, &scene, &cam, &out, SIZE.0, SIZE.1).expect("capture") {
        return None;
    }
    let img = image::open(&out).unwrap().to_rgb8();
    let at = |x: u32| img.get_pixel(x, SIZE.1 / 2).0.map(i32::from);
    Some([at(SIZE.0 / 2 - 10), at(SIZE.0 / 2 + 10)])
}

fn times(color: [u8; 4]) -> Vec3 {
    let [r, g, b, _] = color.map(f32::from);
    Vec3::from(TINT) * Vec3::new(r, g, b) / 255.0
}

#[test]
fn a_cubes_vertex_colours_multiply_its_base_colour_only_where_the_material_asks() {
    let tint = Vec3::from(TINT);
    for is_lit in [true, false] {
        let Some(got) = faces([true; 2], tint, is_lit) else {
            eprintln!("[vertex colours] no GPU/software adapter, skipping");
            return;
        };
        let plain = |base| faces([false, true], base, is_lit).expect("an adapter");
        let want = [plain(times(FRONT))[0], plain(times(SIDE))[1]];
        let white = plain(tint);
        eprintln!("[vertex colours] lit {is_lit}: {got:?}, want {want:?}, plain {white:?}");
        for (got, want) in got.iter().zip(&want) {
            let near = got.iter().zip(want).all(|(a, b)| (a - b).abs() <= 1);
            assert!(near, "lit {is_lit}: {got:?} against {want:?}");
        }
        assert_ne!(
            got, white,
            "the plain cube draws its material's colour alone"
        );
        assert_ne!(got[0], got[1], "two colours on one material");
        let ignored = faces([true, false], tint, is_lit).expect("an adapter");
        assert_eq!(ignored, white, "lit {is_lit}: not asked for");
    }
}
