use super::super::make::Source;
use super::super::plant::Part;
use super::*;
use rusty_components::mesh::primitives::generate_box;

fn leaves() -> Source {
    let (vertices, indices) = generate_box(2.0, 3.0, 2.0);
    Source {
        runs: vec![(Part::Leaf, 0..indices.len() as u32)],
        vertices: vertices.into(),
        indices: indices.into(),
        keep: true,
    }
}

fn files(folder: &Path) -> Vec<std::path::PathBuf> {
    let held = std::fs::read_dir(folder).unwrap();
    held.map(|e| e.unwrap().path()).collect()
}

fn folder(tag: &str) -> std::path::PathBuf {
    let name = format!("plants_{tag}_{}", std::process::id());
    let folder = rusty_test_support::temp::dir().join(name);
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

#[test]
fn a_second_start_reads_the_shape_and_makes_a_spoilt_or_edited_one_again() {
    let folder = folder("shape");
    let source = leaves();
    let made = shape(Some(&folder), &source);
    assert_eq!(made, Grown::of(&source));
    let [file] = &files(&folder)[..] else {
        panic!("one file a shape");
    };
    // Another's in its place shows that it is the file that is read.
    let name = file.file_name().unwrap().to_str().unwrap();
    write(&folder, name, &packed(&Grown::default()));
    assert_eq!(shape(Some(&folder), &source), Grown::default());
    let whole = {
        write(&folder, name, &packed(&made));
        std::fs::read(file).unwrap()
    };
    assert_eq!(shape(Some(&folder), &source), made);
    let mut flipped = whole.clone();
    flipped[20] ^= 1;
    for spoilt in [&whole[..whole.len() - 5], &flipped, &[]] {
        std::fs::write(file, spoilt).unwrap();
        assert_eq!(shape(Some(&folder), &source), made);
        assert_eq!(std::fs::read(file).unwrap(), whole, "written again");
    }
    let mut edited = leaves();
    let mut vertices = edited.vertices.to_vec();
    vertices[0].position[1] += 1.0;
    edited.vertices = vertices.into();
    assert_ne!(shape(Some(&folder), &edited), made);
    assert_eq!(files(&folder).len(), 2);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_map_s_mean_is_kept_by_what_the_file_holds() {
    let folder = folder("mean");
    let map = rusty_test_support::temp::dir().join(format!("leaf_{}.png", std::process::id()));
    let paint = |rgb: [u8; 3]| image::RgbImage::from_pixel(2, 2, image::Rgb(rgb)).save(&map);
    let tint = Tint {
        map: map.to_string_lossy().as_ref().into(),
        cutoff: Some(0.5),
    };
    assert_eq!(mean(Some(&folder), &tint), None, "no such file");
    assert!(!folder.exists());
    paint([255, 0, 0]).unwrap();
    assert_eq!(mean(Some(&folder), &tint), Some(Vec3::X));
    let name = files(&folder)[0].file_name().unwrap().to_owned();
    write(&folder, name.to_str().unwrap(), &[0; 3]);
    assert_eq!(mean(Some(&folder), &tint), Some(Vec3::ZERO), "read back");
    paint([0, 0, 255]).unwrap();
    assert_eq!(mean(Some(&folder), &tint), Some(Vec3::Z), "painted anew");
    let _ = std::fs::remove_file(&map);
    let _ = std::fs::remove_dir_all(&folder);
}
