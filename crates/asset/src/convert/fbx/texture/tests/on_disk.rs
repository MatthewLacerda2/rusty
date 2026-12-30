use super::fixture;
use crate::convert::fbx::convert;
use crate::convert::{Skip, Staging};
use crate::{gltf, MapRef, MaterialData};
use std::path::PathBuf;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0];

/// `{dir}` in a `(from, to)` rewrite is the folder.
fn convert_in(
    name: &str,
    rewrites: &[(&str, &str)],
    files: &[(&str, &[u8])],
) -> (Vec<Skip>, Vec<MaterialData>, PathBuf) {
    let dir = rusty_test_support::temp::dir();
    let mut text = std::fs::read_to_string(fixture(name)).unwrap();
    for (from, to) in rewrites {
        text = text.replace(from, &to.replace("{dir}", &dir.to_string_lossy()));
    }
    std::fs::write(dir.join(name), text).unwrap();
    for (file, bytes) in files {
        std::fs::write(dir.join(file), bytes).unwrap();
    }
    let out = dir.join("out.glb");
    let staging = Staging {
        glb: out.clone(),
        textures: dir.join("out.glb.textures"),
        out: out.clone(),
    };
    let skipped = convert(&dir.join(name), &staging)
        .expect("converts")
        .skipped;
    let materials = gltf::import::import(&out).expect("imports").materials;
    (skipped, materials, dir)
}

fn gone_skipped_beside(file: &str, bytes: &[u8]) -> String {
    let (skips, materials, _) = convert_in(
        "missing_texture.fbx",
        &[("gone.png", file)],
        &[(file, bytes)],
    );
    assert_eq!(
        materials[0].base_color,
        [0.2, 0.4, 0.6, 1.0],
        "the colour stays"
    );
    assert_eq!(materials[0].base_color_map, None);
    let [skip] = skips.try_into().expect("one skip");
    assert_eq!(skip.what, "FBX texture `Gone`");
    skip.why
}

#[test]
fn a_format_the_importer_cannot_read_is_skipped_whatever_its_bytes() {
    // The renderer decodes by extension: PNG bytes under `.psd` render flat white.
    for bytes in [b"8BPS".as_slice(), PNG] {
        let why = gone_skipped_beside("gone.psd", bytes);
        assert!(why.ends_with("gone.psd is not an image format the importer reads"));
    }
    let why = gone_skipped_beside("gone", PNG);
    assert!(why.ends_with("gone is not an image format the importer reads"));
}

#[test]
fn bytes_that_disagree_with_the_name_are_skipped() {
    let why = gone_skipped_beside("gone.png", JPEG);
    assert!(
        why.ends_with("holds `.jpg` bytes under a `.png` name"),
        "{why}"
    );
}

#[test]
fn an_empty_file_is_skipped() {
    assert!(gone_skipped_beside("gone.png", b"").ends_with("gone.png is empty"));
}

#[test]
fn a_jpeg_named_jpeg_is_referenced() {
    let (skips, materials, dir) = convert_in(
        "missing_texture.fbx",
        &[("gone.png", "gone.jpeg")],
        &[("gone.jpeg", JPEG)],
    );
    assert_eq!(skips, []);
    assert_eq!(map(&materials[0]), dir.join("gone.jpeg"));
}

#[test]
fn a_usable_second_file_stands_in_for_an_unusable_first() {
    // The relative name finds a `.psd`; the absolute one, a PNG.
    let rewrites = [
        ("\"/missing/gone.png\"", "\"{dir}/real.png\""),
        ("gone.png", "gone.psd"),
    ];
    let files: [(&str, &[u8]); 2] = [("gone.psd", b"8BPS"), ("real.png", PNG)];
    let (skips, materials, dir) = convert_in("missing_texture.fbx", &rewrites, &files);
    assert_eq!(skips, []);
    assert_eq!(map(&materials[0]), dir.join("real.png"));
}

#[test]
fn an_embedded_copy_stands_in_for_an_unusable_file_on_disk() {
    let (skips, materials, dir) = convert_in(
        "embedded_textures.fbx",
        &[("skin.png", "skin.psd")],
        &[("skin.psd", b"8BPS")],
    );
    assert!(
        !skips.iter().any(|s| s.what == "FBX texture `Red`"),
        "{skips:?}"
    );
    let red = materials.iter().find(|m| m.name == "Red").unwrap();
    assert!(map(red).starts_with(dir.join("out.glb.textures")));
}

/// Radiance's signature is the longest there is.
#[test]
fn an_embedded_copy_stands_in_for_a_radiance_file_under_another_name() {
    let radiance = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 1 +X 1\n\x80\x80\x80\x81";
    for (name, embedded) in [("sky.exr", true), ("sky.hdr", false)] {
        let rewrites = [("skin.png", name)];
        let (_, materials, dir) =
            convert_in("embedded_textures.fbx", &rewrites, &[(name, radiance)]);
        let red = materials.iter().find(|m| m.name == "Red").unwrap();
        let extracted = map(red).starts_with(dir.join("out.glb.textures"));
        assert_eq!(extracted, embedded, "{name}: {:?}", map(red));
    }
}

fn map(material: &MaterialData) -> PathBuf {
    let map = material.base_color_map.as_ref().and_then(MapRef::file);
    map.expect("a base colour map")
}
