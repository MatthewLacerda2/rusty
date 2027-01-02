use super::cubemap_tests::{build_cubemap_ktx2, BC6H_UFLOAT};
use super::*;
use rusty_asset::ktx2::LEVEL_ENTRY_LEN;

fn mipped_cube() -> Vec<u8> {
    let mut bytes = build_cubemap_ktx2(4, BC6H_UFLOAT, 6);
    let index = HEADER_LEN + 3 * LEVEL_ENTRY_LEN;
    let base_at = u64_at(&bytes, HEADER_LEN) as usize;
    bytes.splice(
        index - 2 * LEVEL_ENTRY_LEN..index - 2 * LEVEL_ENTRY_LEN,
        [0; 48],
    );
    put_u32(&mut bytes, 40, 3);
    let dfd_at = u32_at(&bytes, 48);
    put_u32(&mut bytes, 48, dfd_at + 48);
    put_u64(&mut bytes, HEADER_LEN, base_at as u64 + 48);
    for level in [1, 2] {
        let len = 16 * 6;
        let entry = HEADER_LEN + level * LEVEL_ENTRY_LEN;
        let at = bytes.len() as u64;
        put_u64(&mut bytes, entry, at);
        put_u64(&mut bytes, entry + 8, len);
        put_u64(&mut bytes, entry + 16, len);
        bytes.resize(bytes.len() + len as usize, 0);
    }
    bytes
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}
fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}
fn put_u32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}
fn put_u64(b: &mut [u8], at: usize, v: u64) {
    b[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

type Corruption = fn(&mut Vec<u8>);

fn judged(bytes: &[u8]) -> (Result<CubeShape, Refusal>, Option<CubeShape>) {
    let path = rusty_test_support::temp::dir().join("cube.ktx2");
    std::fs::write(&path, bytes).unwrap();
    let header = read_cube_shape(&path.to_string_lossy());
    (
        header,
        parse_ktx2_cubemap_mips(bytes).ok().map(|c| c.shape()),
    )
}

#[test]
fn a_mipped_cube_is_read_whole_by_both() {
    let shape = CubeShape { size: 4, mips: 3 };
    assert_eq!(judged(&mipped_cube()), (Ok(shape), Some(shape)));
}

#[test]
fn every_corrupt_or_unsupported_cube_is_refused_by_both() {
    const LAST: usize = HEADER_LEN + 2 * LEVEL_ENTRY_LEN;
    let corrupt: [(&str, Corruption); 14] = [
        ("truncated", |b| b.truncate(b.len() - 1)),
        ("truncated in the header", |b| b.truncate(60)),
        ("truncated in the index", |b| b.truncate(HEADER_LEN + 30)),
        ("levelCount past log2(size)+1", |b| put_u32(b, 40, 4)),
        ("levelCount huge", |b| put_u32(b, 40, u32::MAX)),
        ("faces huge", |b| {
            put_u32(b, 20, 1 << 30);
            put_u32(b, 24, 1 << 30);
        }),
        ("faces past the largest a probe bakes", |b| {
            put_u32(b, 20, 2 * MAX_FACE);
            put_u32(b, 24, 2 * MAX_FACE);
        }),
        ("faces not whole blocks", |b| {
            put_u32(b, 20, 6);
            put_u32(b, 24, 6);
        }),
        ("zstd-supercompressed", |b| put_u32(b, 44, 2)),
        ("a 3D cube", |b| put_u32(b, 28, 4)),
        ("faces of the largest edge a header can state", |b| {
            put_u32(b, 20, u32::MAX);
            put_u32(b, 24, u32::MAX);
        }),
        ("a length past the end, not the last level's", |b| {
            put_u64(b, HEADER_LEN + 8, 1_000_000)
        }),
        ("short last level", |b| put_u64(b, LAST + 8, 23)),
        ("a level index past the end", |b| {
            put_u64(b, LAST, u64::MAX - 8)
        }),
    ];
    for (what, corrupt) in corrupt {
        let mut bytes = mipped_cube();
        corrupt(&mut bytes);
        let (header, parse) = judged(&bytes);
        assert!(header.is_err(), "{what}: the header read refuses it");
        assert_eq!(parse, None, "{what}: the parse refuses it");
    }
}

#[test]
fn no_prefix_or_flipped_byte_panics() {
    let bytes = mipped_cube();
    for end in 0..bytes.len() {
        assert!(parse_ktx2_cubemap_mips(&bytes[..end]).is_err());
    }
    for at in 0..HEADER_LEN + 3 * LEVEL_ENTRY_LEN {
        let mut flipped = bytes.clone();
        flipped[at] ^= 0xFF;
        let _ = parse_ktx2_cubemap_mips(&flipped);
    }
}
