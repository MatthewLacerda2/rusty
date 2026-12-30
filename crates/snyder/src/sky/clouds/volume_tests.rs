use super::*;

/// The far ends of a deck are read under 0, across the texel at -1 too.
#[test]
fn a_noise_reads_the_same_a_tile_under_zero() {
    let (billows, hills) = (Billows::new(), Hills::new());
    for i in 0..200 {
        // Exact in an `f32`, a tile away too: from just under 0 to most of a tile.
        let back = Vec3::new(1.0, 3.0, 5.0) * (i as f32 + 0.5) / 1024.0;
        let at = Vec3::splat(1.0) - back;
        assert_eq!(billows.read(-back), billows.read(at), "{back}");
        let (back, at) = (back.truncate(), at.truncate());
        assert_eq!(hills.read(-back), hills.read(at), "{back}");
    }
}
