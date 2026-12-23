use super::*;

/// A quad whose every float differs, over an 8² atlas of two levels whose every block differs.
fn parts() -> (Vec<StandInVertex>, Vec<u32>, Page) {
    let vertices = (0..4u8).map(|i| {
        let f = f32::from(i);
        StandInVertex {
            position: Vec3::new(f, 10.0 + f, -20.0 - f),
            normal: Vec3::new(0.1 * f, 1.0 - 0.1 * f, 0.5),
            uv: Vec2::new(f / 3.0, 1.0 - f / 3.0),
        }
    });
    let atlas = Page {
        format: PageFormat::Bc6h,
        edge: 8,
        levels: vec![(0..64).collect(), (100..116).collect()],
    };
    (vertices.collect(), vec![0, 1, 2, 2, 1, 3], atlas)
}

fn quad() -> StandIn {
    let (vertices, indices, atlas) = parts();
    StandIn::new(vertices, indices, atlas).expect("a good quad")
}

/// `change` made to the good quad's parts is refused with a message holding `why`.
fn refused(why: &str, change: impl Fn(&mut Vec<StandInVertex>, &mut Vec<u32>, &mut Page)) {
    let (mut vertices, mut indices, mut atlas) = parts();
    change(&mut vertices, &mut indices, &mut atlas);
    let said = StandIn::new(vertices, indices, atlas).expect_err(why);
    assert!(said.contains(why), "{said:?} does not say {why:?}");
}

/// The good file with the `u32` at `at` set to `word`.
fn patched(at: usize, word: u32) -> String {
    let mut bytes = quad().encode();
    bytes[at..at + 4].copy_from_slice(&word.to_le_bytes());
    StandIn::decode(&bytes).expect_err("refused")
}

#[test]
fn a_stand_in_round_trips_through_its_bytes() {
    assert_eq!(StandIn::decode(&quad().encode()), Ok(quad()));
}

#[test]
fn the_file_is_laid_out_as_its_header_says() {
    let bytes = quad().encode();
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    assert_eq!(&bytes[..4], b"RHLO");
    assert_eq!([4, 8, 12, 16, 20].map(word), [VERSION, 4, 6, 8, 2]);
    assert_eq!(f32::from_bits(word(24 + 32 + 4)), 11.0, "vertex 1's y");
    assert_eq!(word(24 + 4 * 32 + 5 * 4), 3, "the last index");
    assert_eq!(bytes[24 + 4 * 32 + 6 * 4..][..64], quad().atlas().levels[0]);
    assert_eq!(bytes.len(), 24 + 4 * 32 + 6 * 4 + 64 + 16);
}

#[test]
fn a_file_cut_at_any_length_is_truncated_and_a_longer_one_refused() {
    let mut bytes = quad().encode();
    for len in 0..bytes.len() {
        let said = StandIn::decode(&bytes[..len]).expect_err("cut");
        assert_eq!(said, "truncated", "cut at {len}");
    }
    bytes.push(0);
    assert_eq!(StandIn::decode(&bytes).unwrap_err(), "1 trailing bytes");
}

#[test]
fn a_bad_header_is_refused_saying_which_part() {
    assert_eq!(patched(0, 0), "not a stand-in file");
    let said = patched(4, VERSION + 1);
    assert!(said.contains("version 2, this engine reads 1"), "{said}");
    for (at, limit) in [(8, MAX_VERTICES), (12, MAX_INDICES)] {
        let over = patched(at, limit as u32 + 1);
        assert!(over.contains("a GPU buffer holds"), "{over}");
        assert!(patched(at, u32::MAX).contains("a GPU buffer holds"));
    }
    assert_eq!(patched(8, MAX_VERTICES as u32), "truncated");
    assert!(patched(16, u32::MAX - 3).contains("texels wide"));
    assert!(patched(20, u32::MAX).contains("levels for a 8² atlas"));
}

/// What a file holds is checked as what a bake makes is.
#[test]
fn a_file_holding_a_nan_or_a_wild_index_is_refused() {
    assert!(patched(24, f32::NAN.to_bits()).contains("vertex 0 has a position"));
    assert_eq!(patched(24 + 4 * 32, 4), "index 4 is past 4 vertices");
}

#[test]
fn triangles_that_are_not_whole_or_not_there_are_refused() {
    refused("5 indices are not whole", |_, i, _| i.truncate(5));
    refused("0 indices are not whole", |v, i, _| {
        v.clear();
        i.clear();
    });
    refused("index 4 is past 4 vertices", |_, i, _| i[5] = 4);
}

#[test]
fn a_vertex_not_finite_or_off_the_atlas_is_refused_naming_it() {
    for bad in [f32::NAN, f32::INFINITY] {
        refused("vertex 2 has a position or normal", |v, _, _| {
            v[2].position.z = bad
        });
        refused("vertex 1 has a position or normal", |v, _, _| {
            v[1].normal.x = bad
        });
    }
    for bad in [-0.01, 1.01, f32::NAN] {
        refused("vertex 3 has its uv", |v, _, _| v[3].uv.x = bad);
        refused("vertex 3 has its uv", |v, _, _| v[3].uv.y = bad);
    }
}

#[test]
fn an_atlas_the_gpu_cannot_hold_is_refused() {
    refused("a Rgba8 atlas", |_, _, a| a.format = PageFormat::Rgba8);
    for edge in [0, 6, MAX_EDGE + 4] {
        refused("texels wide", |_, _, a| a.edge = edge);
    }
    refused("0 levels", |_, _, a| a.levels.clear());
    refused("3 levels", |_, _, a| a.levels.push(vec![0; 16]));
    refused("atlas level 1 holds 15 bytes, not 16", |_, _, a| {
        a.levels[1].truncate(15)
    });
    let level = PageFormat::Bc6h.level_len(MAX_EDGE);
    let (vertices, indices, mut atlas) = parts();
    (atlas.edge, atlas.levels) = (MAX_EDGE, vec![vec![0; level]]);
    assert!(StandIn::new(vertices, indices, atlas).is_ok(), "the widest");
}

#[test]
fn a_stand_in_lies_beside_its_piece() {
    let path = stand_in_path("world/a_0_0_0.scene");
    assert_eq!(path, PathBuf::from("world/a_0_0_0.scene.hlod"));
}
