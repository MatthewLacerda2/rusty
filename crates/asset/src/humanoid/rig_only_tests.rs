//! A rig-only source (an animated armature, no skinned mesh, as Mixamo's "Without
//! Skin" download) lends its clips, and a generic take is named after its file.

use std::path::{Path, PathBuf};

use super::tests::model;
use super::HumanoidSettings;
use crate::{import_file, sidecar};
use rusty_test_support::models::anim::{animated_buffer, ANIMATED_GLTF};

/// The animated fixture with its mesh and skin taken out: `Armature → Joint0 →
/// Joint1`, its one clip `clip` keying `Joint0`. `bones` maps `Hips` and `Spine`.
fn rig_only(dir: &Path, name: &str, clip: &str, bones: bool) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("anim.bin"), animated_buffer()).unwrap();
    let skinned = ANIMATED_GLTF.replace("\"name\": \"Wave\"", &format!("\"name\": \"{clip}\""));
    let start = skinned.find("  \"meshes\"").unwrap();
    let end = skinned.find("  \"animations\"").unwrap();
    let text = format!("{}{}", &skinned[..start], &skinned[end..])
        .replace(
            "{ \"name\": \"MeshNode\", \"mesh\": 0, \"skin\": 0 }",
            "{ \"name\": \"Armature\", \"children\": [ 1 ] }",
        )
        .replace("\"nodes\": [ 0, 1 ]", "\"nodes\": [ 0 ]");
    assert!(!text.contains("\"skin\""), "the source has no skin");
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    let mut humanoid = HumanoidSettings::default();
    if bones {
        humanoid.bones.insert("Hips".into(), "Joint0".into());
        humanoid.bones.insert("Spine".into(), "Joint1".into());
    }
    let settings = sidecar::ImportSettings {
        humanoid,
        ..Default::default()
    };
    sidecar::save(&path, &settings).unwrap();
    path
}

fn clips(path: &Path) -> Vec<String> {
    let asset = import_file(path).unwrap();
    asset.sub_meshes[0]
        .clips
        .iter()
        .map(|c| c.name.clone())
        .collect()
}

#[test]
fn a_rig_only_source_lends_its_clip() {
    let dir = rusty_test_support::temp::dir().join("rusty_humanoid_rig_only");
    let wave = rig_only(&dir, "wave.gltf", "Wave", true);
    let b = model(&dir, "b.gltf", "Idle", &[&wave]);
    let asset = import_file(&b).unwrap();
    let names: Vec<&str> = asset.sub_meshes[0]
        .clips
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(names, ["Idle", "Wave"]);
    let hips = &asset.sub_meshes[0].clips[1].tracks[0];
    assert_eq!(
        hips.translation.times,
        [0.0, 1.0],
        "the hips' keys came across"
    );
}

#[test]
fn two_sources_sharing_a_generic_take_both_lend_under_their_files_names() {
    let dir = rusty_test_support::temp::dir().join("rusty_humanoid_generic_takes");
    let run = rig_only(&dir, "Running.gltf", "mixamo.com", true);
    let jump = rig_only(&dir, "Jumping.gltf", "mixamo.com", true);
    let blender = model(&dir, "Crouch.gltf", "Animation", &[]);
    let take = model(&dir, "Roll.gltf", "Take 001", &[]);
    let b = model(&dir, "b.gltf", "Idle", &[&run, &jump, &blender, &take]);
    assert_eq!(clips(&b), ["Idle", "Running", "Jumping", "Crouch", "Roll"]);
}

#[test]
fn a_take_name_matches_only_exactly() {
    let dir = rusty_test_support::temp::dir().join("rusty_humanoid_take_case");
    let run = rig_only(&dir, "Running.gltf", "Mixamo.com", true);
    let b = model(&dir, "b.gltf", "Idle", &[&run]);
    assert_eq!(clips(&b), ["Idle", "Mixamo.com"]);
}

#[test]
fn a_rig_only_source_whose_bones_map_onto_nothing_lends_nothing_and_says_so() {
    rusty_test_support::logs::init();
    let dir = rusty_test_support::temp::dir().join("rusty_humanoid_rig_unmapped");
    let odd = rig_only(&dir, "odd.gltf", "Wave", false);
    let b = model(&dir, "b.gltf", "Idle", &[&odd]);
    rusty_test_support::logs::take();
    assert_eq!(clips(&b), ["Idle"]);
    let said = rusty_test_support::logs::take().join("\n");
    assert!(
        said.contains("no humanoid bone of") && said.contains("odd.gltf"),
        "{said}"
    );
}

#[test]
fn a_file_with_neither_skin_nor_clip_has_nothing_to_lend() {
    let dir = rusty_test_support::temp::dir().join("rusty_humanoid_rig_still");
    std::fs::create_dir_all(&dir).unwrap();
    let still = dir.join("still.gltf");
    let text = r#"{ "asset": { "version": "2.0" }, "scene": 0,
        "scenes": [ { "nodes": [ 0 ] } ], "nodes": [ { "name": "Hips" } ] }"#;
    std::fs::write(&still, text).unwrap();
    let b = model(&dir, "b.gltf", "Idle", &[&still]);
    assert_eq!(clips(&b), ["Idle"]);
}

#[test]
fn a_rig_only_fbx_with_a_mixamo_take_lends_it_named_after_the_file() {
    let dir = rusty_test_support::temp::dir().join("rusty_humanoid_rig_fbx");
    std::fs::create_dir_all(&dir).unwrap();
    let fbx = include_str!("../../../../tests/fixtures/models/skinned_cube.fbx");
    let cut = |s: &str, from: &str, to: &str| {
        let (a, b) = (s.find(from).unwrap(), s.find(to).unwrap());
        format!("{}{}", &s[..a], &s[b..])
    };
    // The bone and its take stay; the cube, its material and its skin go.
    let rig = cut(fbx, "\tGeometry: 1000", "\tModel: 3000");
    let rig = cut(&rig, "\tMaterial: 4000", "\tAnimationStack");
    let rig: String = (rig.lines())
        .filter(|l| {
            !["1000", "2000", "4000", "5000", "5100"]
                .iter()
                .any(|id| l.contains(id))
        })
        .map(|l| format!("{l}\n"))
        .collect();
    let climb = dir.join("climb.fbx");
    std::fs::write(
        &climb,
        rig.replace("AnimStack::Rise", "AnimStack::mixamo.com"),
    )
    .unwrap();
    let mut settings = sidecar::ImportSettings::default();
    settings.humanoid.bones.insert("Hips".into(), "Bone".into());
    sidecar::save(&climb, &settings).unwrap();
    let own = import_file(&climb).unwrap();
    assert!(own.sub_meshes.iter().all(|s| s.skin.is_none()), "no skin");
    let b = model(&dir, "b.gltf", "Idle", &[&climb]);
    assert_eq!(clips(&b), ["Idle", "climb"]);
}
