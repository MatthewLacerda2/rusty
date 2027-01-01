use super::tests::{quick, scene, scene_path};
use glam::Vec3;
use rusty_asset::{sidecar::WrapMode, MapRef};
use rusty_lighting::lightmap::{Clip, MapEncoding};
use rusty_lighting::texture_reads::{texture_alpha, texture_average, texture_kept};
use std::path::Path;

use super::*;

fn png(name: &str, pixels: &[[u8; 4]], rows: usize) -> String {
    let path = Path::new(&scene_path(name)).with_file_name("albedo.png");
    let bytes = pixels.concat().repeat(rows);
    image::RgbaImage::from_raw(pixels.len() as u32, rows as u32, bytes)
        .unwrap()
        .save(&path)
        .unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn texture_average_is_the_linear_mean_of_its_texels() {
    // 188 lies past the sRGB toe (0.5029 linear), 10 inside it (10/255/12.92). Two rows, so
    // `w * h` texels are told from `w / h`.
    let path = png("albedo", &[[188, 10, 0, 255], [188, 10, 255, 255]], 2);
    let average =
        texture_average(&path.as_str().into(), MapEncoding::Colour).expect("a readable PNG");
    assert!((average.x - 0.502_886).abs() < 1e-4, "{average}");
    assert!((average.y - 0.003_035_3).abs() < 1e-6, "{average}");
    assert!((average.z - 0.5).abs() < 1e-6, "{average}");
}

#[test]
fn a_data_map_averages_its_raw_bytes() {
    let path = png("occlusion", &[[188, 10, 0, 255], [64, 10, 255, 255]], 2);
    let average = texture_average(&path.as_str().into(), MapEncoding::Data).expect("a PNG");
    assert!((average.x - 126.0 / 255.0).abs() < 1e-6, "{average}");
    assert!((average.y - 10.0 / 255.0).abs() < 1e-6, "{average}");
    assert!((average.z - 0.5).abs() < 1e-6, "{average}");
}

#[test]
fn a_maps_alpha_is_read_raw_texel_by_texel_under_its_import_wrap() {
    let path = png("cutout", &[[9, 9, 9, 0], [9, 9, 9, 200]], 2);
    let map: MapRef = path.as_str().into();
    let average = texture_average(&map, MapEncoding::Alpha).expect("a PNG");
    assert!((average.x - 100.0 / 255.0).abs() < 1e-6, "{average}");
    let settings = rusty_asset::sidecar::TextureSettings {
        wrap_mode: WrapMode::Clamp,
        ..Default::default()
    };
    rusty_asset::sidecar::set_texture(Path::new(&path), settings).unwrap();
    let alpha = texture_alpha(&map).expect("a PNG");
    assert_eq!((alpha.width, alpha.height), (2, 2));
    assert_eq!(alpha.texels, [0, 200, 0, 200]);
    assert_eq!(alpha.wrap, WrapMode::Clamp);
    assert!(texture_alpha(&"/nonexistent/rusty/fence.png".into()).is_none());
}

#[test]
fn a_float_maps_average_keeps_its_light_above_one_and_it_is_opaque() {
    let path = Path::new(&scene_path("radiance")).with_file_name("lamp.exr");
    let texel = |x, _| image::Rgb([x as f32 * 30.0, 0.5, 0.0]);
    (image::Rgb32FImage::from_fn(2, 2, texel).save(&path)).unwrap();
    let map: MapRef = path.to_string_lossy().as_ref().into();
    let read = |encoding| texture_average(&map, encoding);
    for encoding in [MapEncoding::Colour, MapEncoding::Data] {
        assert_eq!(read(encoding), Some(Vec3::new(15.0, 0.5, 0.0)));
    }
    assert_eq!(read(MapEncoding::Alpha), Some(Vec3::ONE));
    assert_eq!(texture_alpha(&map).expect("an EXR").texels, [255; 4]);
}

/// The emissive map is twice the base map's width: texels match by place, not by index.
#[test]
fn a_cutouts_maps_average_only_the_texels_it_keeps() {
    let base = png("kept_base", &[[9, 9, 9, 0], [9, 9, 9, 200]], 2);
    let clip = |cutoff| Clip {
        map: texture_alpha(&base.as_str().into()).expect("a PNG"),
        cutoff,
    };
    let [black, white] = [[0, 0, 0, 255], [255; 4]];
    let sign = png("kept_sign", &[white, black, black, white], 2);
    let read = |cutoff| texture_kept(&sign.as_str().into(), MapEncoding::Colour, &clip(cutoff));
    assert_eq!(read(0.5), Some(Vec3::splat(0.5)));
    let lit = png("kept_lit", &[black, black, white, white], 2);
    let read = |cutoff| texture_kept(&lit.as_str().into(), MapEncoding::Colour, &clip(cutoff));
    assert_eq!(read(0.5), Some(Vec3::ONE), "black under the holes only");
    assert_eq!(read(0.0), Some(Vec3::splat(0.5)), "nothing clipped");
    assert_eq!(read(1.0), None, "nothing left");
}

#[test]
fn an_unreadable_texture_has_no_average() {
    assert_eq!(
        texture_average(&"/nonexistent/rusty/albedo.png".into(), MapEncoding::Data),
        None
    );
}

#[test]
fn the_content_tag_is_the_content_hash_folded_to_32_bits() {
    // XXH3 of the empty input is 0x2d06_8005_38d3_94c2; this is its two halves xored.
    assert_eq!(content_tag(b""), 0x15d5_14c7);
    let fold = |h: u64| (h ^ (h >> 32)) as u32;
    assert_eq!(
        content_tag(b"rusty"),
        fold(rusty_core::hash::content(b"rusty"))
    );
}

#[test]
fn a_page_whose_texels_change_changes_its_path() {
    let (mut scene, _, _) = scene();
    let path = scene_path("tag");
    let page = |scene: &mut Scene, seed| {
        let settings = BakeSettings { seed, ..quick() };
        bake_scene_lightmaps(scene, Some(&path), &settings).unwrap();
        scene.lightmaps.pages[0].clone()
    };
    let first = page(&mut scene, 1);
    let other = page(&mut scene, 2);
    assert_ne!(
        first, other,
        "new texels, new name: the by-path cache reloads"
    );
    assert_eq!(page(&mut scene, 1), first, "the same texels, the same name");
}

#[test]
fn a_rebake_spares_files_it_did_not_write() {
    let (mut scene, _, _) = scene();
    let path = scene_path("spare");
    bake_scene_lightmaps(&mut scene, Some(&path), &quick()).unwrap();
    let old = scene.lightmaps.pages[0].clone();
    let dir = lightmap_dir(&path);
    let keep = [dir.join("notes.png"), dir.join("lightmap_readme.txt")];
    for file in &keep {
        std::fs::write(file, b"not a page").unwrap();
    }
    let reseeded = BakeSettings { seed: 2, ..quick() };
    bake_scene_lightmaps(&mut scene, Some(&path), &reseeded).unwrap();
    assert_ne!(scene.lightmaps.pages[0], old);
    assert!(!Path::new(&old).exists(), "the old page is removed");
    for file in &keep {
        assert!(file.exists(), "{} survives", file.display());
    }
}
