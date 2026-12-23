use glam::Vec3;

use super::*;

/// Smooth HDR light, up past RGBM's old cap of 8.
fn light(edge: u32) -> Vec<Vec3> {
    (0..edge * edge)
        .map(|i| {
            let (x, y) = (
                (i % edge) as f32 / edge as f32,
                (i / edge) as f32 / edge as f32,
            );
            Vec3::new(9.0 + x * x * 3.0, 0.5 + y, 0.1 + x * y * 3.0)
        })
        .collect()
}

fn bc6h(edge: u32, levels: &[Vec<Vec3>], threads: usize) -> Page {
    encode_bc6h(edge, levels, threads, &|| false).expect("never stopped")
}

#[test]
fn a_stopped_encode_makes_no_page() {
    let asked = std::cell::Cell::new(0);
    let stop_second = || {
        asked.set(asked.get() + 1);
        asked.get() > 1
    };
    assert_eq!(encode_bc6h(8, &[light(8), light(4)], 1, &stop_second), None);
    assert_eq!(asked.get(), 2, "asked before each level");
}

#[test]
fn bc6h_holds_hdr_light_within_a_few_percent() {
    let texels = light(64);
    let page = bc6h(64, std::slice::from_ref(&texels), 3);
    assert_eq!(page.levels[0].len(), PageFormat::Bc6h.level_len(64));
    let back = decode_bc6h(&page, 0);
    for (a, b) in texels.iter().zip(&back) {
        let err = (*a - *b).abs().max_element();
        assert!(err <= a.max_element() * 0.05 + 1e-3, "{a} -> {b}");
    }
}

#[test]
fn bc6h_clamps_what_it_cannot_hold_and_black_stays_black() {
    let mut texels = vec![Vec3::ZERO; 16];
    texels[1] = Vec3::new(f32::NAN, -3.0, 1e9);
    let back = decode_bc6h(&bc6h(4, &[texels], 1), 0);
    assert_eq!(back[0], Vec3::ZERO);
    assert!(
        back[1].x == 0.0 && back[1].y == 0.0 && back[1].z > 6.0e4,
        "{}",
        back[1]
    );
}

#[test]
fn the_same_page_encodes_the_same_on_any_thread_count() {
    let texels = light(32);
    let one = bc6h(32, std::slice::from_ref(&texels), 1);
    assert_eq!(one, bc6h(32, &[texels], 5));
}

#[test]
fn a_ktx2_page_round_trips_in_the_specs_layout() {
    let page = bc6h(8, &[light(8), light(4)], 2);
    let file = write(&page);
    let offset = |l: usize| {
        let at = 80 + l * 24;
        u64::from_le_bytes(file[at..at + 8].try_into().unwrap())
    };
    assert!(offset(1) < offset(0), "the 4² level is stored first");
    assert!(offset(0) % 16 == 0 && offset(1) % 16 == 0, "block aligned");
    assert_eq!(read(&file), Ok(page));
}

#[test]
fn a_malformed_file_is_refused_naming_why() {
    let page = bc6h(8, &[light(8), light(4)], 1);
    let file = write(&page);
    assert_eq!(read(&file).as_ref(), Ok(&page));
    assert!(read(&file[..file.len() - 1]).is_err(), "truncated");
    assert!(read(&file[..40]).is_err(), "header only");
    assert!(read(b"not a ktx2").is_err());
    let mut other = file.clone();
    other[12..16].copy_from_slice(&145u32.to_le_bytes()); // BC7_UNORM
    assert!(read(&other).unwrap_err().contains("format"));
    let mut wide = file;
    wide[20..24].copy_from_slice(&16u32.to_le_bytes());
    assert!(read(&wide).is_err(), "not square, levels the wrong length");
}

/// A level's entry in the index: its offset, then its length.
fn entry(level: usize) -> usize {
    crate::ktx2::HEADER_LEN + level * crate::ktx2::LEVEL_ENTRY_LEN
}

#[test]
fn a_level_index_that_leaves_the_file_is_refused() {
    let file = write(&bc6h(8, &[light(8), light(4)], 1));
    let refused = |at: usize, value: u64| {
        let mut bad = file.clone();
        bad[at..at + 8].copy_from_slice(&value.to_le_bytes());
        read(&bad).unwrap_err()
    };
    for level in [0, 1] {
        for (at, value) in [
            (entry(level) + 8, 1_000_000), // a length past the end
            (entry(level) + 8, u64::MAX),  // offset plus length overflows
            (entry(level), u64::MAX - 8),
            (entry(level), file.len() as u64),
        ] {
            let why = refused(at, value);
            assert!(why.contains("past the file's end"), "{at} {value}: {why}");
        }
    }
}

#[test]
fn a_huge_or_empty_edge_is_refused_before_a_length_is_worked_out() {
    for format in PageFormat::ALL {
        let file = write(&Page {
            format,
            edge: 4,
            levels: vec![vec![0; format.level_len(4)]],
        });
        for edge in [0, crate::ktx2::MAX_EDGE + 4, u32::MAX - 3, u32::MAX] {
            let mut bad = file.clone();
            bad[20..24].copy_from_slice(&edge.to_le_bytes());
            bad[24..28].copy_from_slice(&edge.to_le_bytes());
            let why = read(&bad).unwrap_err();
            assert!(why.contains("edge"), "{format:?} {edge}: {why}");
        }
    }
}

#[test]
fn no_prefix_or_flipped_byte_panics() {
    let file = write(&bc6h(8, &[light(8), light(4)], 1));
    for end in 0..file.len() {
        assert!(read(&file[..end]).is_err(), "{end}");
    }
    for at in 0..entry(2) {
        let mut flipped = file.clone();
        flipped[at] ^= 0xFF;
        let _ = read(&flipped);
    }
}

#[test]
fn an_rgba8_page_round_trips_and_its_lengths_are_checked() {
    let level = |edge: u32| (0..edge * edge * 4).map(|i| (i * 7) as u8).collect();
    let page = Page {
        format: PageFormat::Rgba8,
        edge: 8,
        levels: vec![level(8), level(4)],
    };
    assert_eq!(page.gpu_bytes(), 8 * 8 * 4 + 4 * 4 * 4);
    let file = write(&page);
    assert_eq!(read(&file), Ok(page.clone()));
    let short = Page {
        levels: vec![level(8), vec![0; 15]],
        ..page
    };
    assert!(read(&write(&short)).unwrap_err().contains("level 1"));
}

#[test]
fn levels_stop_at_whole_blocks() {
    assert_eq!(max_levels(2048), 10);
    assert_eq!(max_levels(32), 4);
    assert_eq!(max_levels(4), 1);
    assert_eq!(max_levels(6), 0);
}

/// A level under a block (a cube's 2×2 and 1×1 mips) is one padded block.
#[test]
fn a_level_under_a_block_is_one_padded_block() {
    for edge in [1u32, 2] {
        let texels: Vec<Vec3> = (0..edge * edge)
            .map(|i| Vec3::new(1.0 + i as f32, 0.5, 4.0))
            .collect();
        let blocks = super::bc6h_level(edge, &texels, 3);
        assert_eq!(blocks.len(), 16);
        let back = super::bc6h_texels(edge, &blocks);
        assert_eq!(back.len(), texels.len());
        for (got, want) in back.iter().zip(&texels) {
            assert!(
                (*got - *want).abs().max_element() < 0.05 * want.max_element(),
                "{got} {want}"
            );
        }
    }
}
