use rusty_test_support::temp;

use super::*;
use crate::lighting::settings::MAX_PAGE;

fn atlas(edge: u32, levels: u32, glows: bool) -> Atlas {
    let level = |l: u32, page: u32| {
        let len = Atlas::level_len(edge >> l);
        (0..len)
            .map(|i| (i as u32 * 7 + l + page * 3) as u8)
            .collect()
    };
    let page = |p| (0..levels).map(|l| level(l, p)).collect();
    Atlas {
        edge,
        base: page(0),
        emission: glows.then(|| page(1)),
    }
}

/// Four corners of a box, so its bounds are known.
fn corners() -> Vec<StandInVertex> {
    let at = [
        (-3.0, 0.0, 5.0),
        (7.0, 0.0, 5.0),
        (7.0, 20.0, 5.0),
        (-3.0, 20.0, 9.0),
    ];
    at.iter()
        .enumerate()
        .map(|(i, &(x, y, z))| StandInVertex {
            position: Vec3::new(x, y, z),
            normal: Vec3::new(0.0, 0.6, -0.8),
            uv: Vec2::new(i as f32 / 3.0, 1.0 - i as f32 / 4.0),
        })
        .collect()
}

fn with(atlas: Atlas) -> StandIn {
    StandIn::new(corners(), vec![0, 1, 2, 2, 3, 0], atlas).expect("whole")
}

fn stand_in() -> StandIn {
    with(atlas(16, 3, true))
}

fn put(bytes: &mut [u8], word: usize, value: u32) {
    bytes[word * 4..word * 4 + 4].copy_from_slice(&value.to_le_bytes());
}

fn refused(bytes: &[u8]) -> String {
    file::decode(bytes).expect_err("refused")
}

#[test]
fn a_stand_in_round_trips_through_the_file_beside_its_piece() {
    let piece = temp::dir().join("city_0_0_0.scene");
    let path = stand_in_path(&piece.to_string_lossy());
    let path = Path::new(&path);
    assert_eq!(path.file_name().unwrap(), "city_0_0_0.scene.hlod");
    stand_in().save(path).expect("saved");
    let back = StandIn::load(path).expect("loaded");
    assert_eq!(back, stand_in());
    assert_eq!(back.triangles(), 2);
    let (min, max) = back.bounds();
    assert_eq!(min, Vec3::new(-3.0, 0.0, 5.0));
    assert_eq!(max, Vec3::new(7.0, 20.0, 9.0));
}

#[test]
fn a_file_cut_anywhere_or_with_bytes_after_it_is_refused() {
    let whole = file::encode(&stand_in());
    for len in 0..whole.len() {
        assert!(file::decode(&whole[..len]).is_err(), "cut at {len}");
    }
    let longer = [whole.as_slice(), &[0]].concat();
    assert!(refused(&longer).contains("bytes after the header"));
}

#[test]
fn another_file_or_another_version_is_refused_as_that() {
    let mut bytes = file::encode(&stand_in());
    put(&mut bytes, 1, 2);
    let why = refused(&bytes);
    assert!(
        why.contains("version 2") && why.contains("bake the stand-ins again"),
        "{why}"
    );
    bytes[0] = b'X';
    assert_eq!(refused(&bytes), "not a stand-in file");
}

/// Each header word at its largest is a refusal, never a huge reservation or an overflow.
#[test]
fn a_header_count_out_of_range_is_refused() {
    for word in 2..7 {
        for value in [0, u32::MAX, u32::MAX - 3] {
            let mut bytes = file::encode(&stand_in());
            put(&mut bytes, word, value);
            assert!(file::decode(&bytes).is_err(), "word {word} = {value}");
        }
    }
}

#[test]
fn a_mesh_that_could_not_be_drawn_is_refused_naming_why() {
    let mesh =
        |v: Vec<StandInVertex>, i: Vec<u32>| StandIn::new(v, i, atlas(4, 1, false)).unwrap_err();
    assert!(mesh(vec![], vec![]).contains("whole triangles"));
    assert!(mesh(corners(), vec![0, 1]).contains("whole triangles"));
    assert!(mesh(corners(), vec![0, 1, 4]).contains("index 4 names one of 4"));
    let with = |edit: fn(&mut StandInVertex)| {
        let mut v = corners();
        edit(&mut v[1]);
        mesh(v, vec![0, 1, 2])
    };
    assert!(with(|v| v.position.y = f32::NAN).contains("vertex 1 has a NaN"));
    assert!(with(|v| v.normal.z = f32::INFINITY).contains("vertex 1 has a NaN"));
    assert!(with(|v| v.uv.x = 1.01).contains("vertex 1's uv"));
    assert!(with(|v| v.uv.y = f32::NAN).contains("vertex 1's uv"));
}

#[test]
fn a_stand_in_that_glows_nowhere_stores_one_page() {
    let dark = with(atlas(16, 3, false));
    let bytes = file::encode(&dark);
    assert_eq!(file::decode(&bytes).expect("whole"), dark);
    let page = dark.atlas().gpu_bytes();
    assert_eq!(page, 256 + 64 + 16);
    assert_eq!(file::encode(&stand_in()).len(), bytes.len() + page);
}

#[test]
fn an_atlas_that_could_not_be_uploaded_is_refused_naming_why() {
    let refused = |a: Atlas| StandIn::new(corners(), vec![0, 1, 2], a).unwrap_err();
    assert!(refused(atlas(16, 0, false)).contains("0 levels"));
    assert!(refused(atlas(16, 4, false)).contains("4 levels"));
    assert!(refused(atlas(6, 1, false)).contains("6² atlas"));
    let empty_huge = Atlas {
        edge: MAX_PAGE * 2,
        ..atlas(4, 1, false)
    };
    assert!(refused(empty_huge).contains("up to"));
    let mut short = atlas(16, 2, true);
    short.base[1].pop();
    assert!(refused(short).contains("base colour level 1"));
    let edit = |edit: fn(&mut Vec<Vec<u8>>)| {
        let mut a = atlas(16, 2, true);
        edit(a.emission.as_mut().expect("glows"));
        refused(a)
    };
    assert!(edit(|e| e[0].truncate(9)).contains("emission level 0"));
    assert!(edit(|e| e.truncate(1)).contains("1 emission levels beside 2"));
}
