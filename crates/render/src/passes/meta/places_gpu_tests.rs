//! Each sample is the shader's colour at its own place on its triangle.

use glam::Vec3;

use super::gpu_tests::{bake, close, named, renderer, sheet, Params};
use rusty_components::MaterialAsset;
use rusty_lighting::lightmap::{sample_count, Sheet};
use rusty_scene::Scene;

/// `height_fog` glows by world height: 1 at the ground, 0 a metre up.
#[test]
fn gpu_a_sample_lies_a_third_into_its_part_of_the_triangle() {
    let Some((mut r, dir)) = renderer("places") else {
        return;
    };
    let fog: Params = &[("color", &[1.0; 3]), ("top", &[1.0]), ("bottom", &[0.0])];
    bake(&dir, "foggy", &[("height_fog", fog)]);
    let mut scene = Scene::new();
    let black = MaterialAsset {
        base_color: [0.0; 3],
        emissive: [0.0; 3],
        ..named("foggy")
    };
    let sheet = sheet(&mut scene, black, &[3, 7, 1], [255; 4]);
    let drawn = &r.draw_meta(&scene, std::slice::from_ref(&sheet))[0];
    let mut at = 0;
    for side in sheet.sides {
        for j in 0..side {
            for _ in 0..side - j {
                let height = (j as f32 + 1.0 / 3.0) / side as f32;
                close(drawn[at], [Vec3::ZERO, Vec3::splat(1.0 - height)], "height");
                at += 1;
            }
        }
    }
}

/// Sixteen of the largest fill a page.
#[test]
fn gpu_every_sheet_is_whole_over_several_pages() {
    let Some((mut r, _)) = renderer("pages") else {
        return;
    };
    let mut scene = Scene::new();
    let colour = |n: u8| [n * 25, 255 - n * 25, 128, 255];
    let sheets: Vec<Sheet> = (0..9)
        .map(|n| {
            sheet(
                &mut scene,
                MaterialAsset {
                    vertex_colors: true,
                    ..MaterialAsset::default()
                },
                &[1, 256, 20, 256],
                colour(n),
            )
        })
        .collect();
    let drawn = r.draw_meta(&scene, &sheets);
    for (n, got) in (0..9).zip(drawn) {
        let [red, green, blue, _] = colour(n).map(|c| f32::from(c) / 255.0);
        let whole = 1 + sample_count(20) + 2 * sample_count(256);
        assert_eq!(got.len(), whole as usize);
        let want = [Vec3::new(red, green, blue), Vec3::ZERO];
        got.into_iter().for_each(|d| close(d, want, "page"));
    }
}

/// White left, black right, tiled twice: the maps are read where the material puts them.
#[test]
fn gpu_maps_are_drawn_by_texel() {
    let Some((mut r, _)) = renderer("maps") else {
        return;
    };
    let path = rusty_test_support::temp::dir().join("rusty_meta_halves.png");
    let halves = |x: u32, _| image::Luma([if x < 32 { 255u8 } else { 0 }]);
    image::GrayImage::from_fn(64, 64, halves)
        .save(&path)
        .unwrap();
    let map = Some(rusty_asset::MapRef::from(path.to_str().unwrap()));
    let material = MaterialAsset {
        base_color_map: map.clone(),
        emissive_map: map,
        emissive: [2.0; 3],
        tiling: [2.0, 1.0],
        ..MaterialAsset::default()
    };
    let mut scene = Scene::new();
    let sheet = sheet(&mut scene, material, &[16], [255; 4]);
    let drawn = &r.draw_meta(&scene, &[sheet])[0];
    for (i, white) in [(1, true), (5, false), (9, true), (13, false)] {
        let on = Vec3::splat(f32::from(u8::from(white)));
        close(drawn[i], [on, on * 2.0], "column");
    }
}

#[test]
fn gpu_a_sheet_shows_its_vertices_colours_only_where_its_material_asks() {
    let Some((mut r, _)) = renderer("asks") else {
        return;
    };
    let mut scene = Scene::new();
    let sheets = [true, false].map(|vertex_colors| {
        let material = MaterialAsset {
            vertex_colors,
            ..MaterialAsset::default()
        };
        sheet(&mut scene, material, &[1], [51, 102, 255, 255])
    });
    let drawn = r.draw_meta(&scene, &sheets);
    for (got, want) in drawn.iter().zip([Vec3::new(0.2, 0.4, 1.0), Vec3::ONE]) {
        close(got[0], [want, Vec3::ZERO], "asks, then does not");
    }
}
