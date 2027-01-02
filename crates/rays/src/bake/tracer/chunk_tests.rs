use super::*;

/// The chunk after `steps` submissions, each whole, on a GPU that takes `ms(texels)`.
fn settled(from: usize, steps: usize, ms: impl Fn(usize) -> u64) -> usize {
    let mut chunk = Chunk::new(from);
    for _ in 0..steps {
        let sent = chunk.texels();
        chunk.took(sent, Duration::from_millis(ms(sent)));
    }
    chunk.texels()
}

#[test]
fn a_chunk_grows_out_of_a_ray_bound_that_overrates_its_texels() {
    // Under a full GPU's width a chunk lasts as long as its slowest texel, past the target even.
    let latency = |n: usize| 60 + (n / 1000) as u64;
    assert!(settled(192, 20, latency) >= FULL);
    assert_eq!(
        settled(192, 20, |_| 1),
        MAX_CHUNK,
        "a quick GPU's fill the buffers"
    );
}

#[test]
fn a_chunk_settles_where_it_lasts_the_target() {
    // 20,480 texels in 50 ms.
    let steady = |n: usize| (n as u64 * 50) / 20_480;
    for from in [MIN_CHUNK, MAX_CHUNK] {
        let n = settled(from, 20, steady);
        assert!((18_000..23_000).contains(&n), "from {from}: {n}");
    }
}

#[test]
fn a_chunk_shrinks_to_a_full_gpu_and_past_it_only_when_far_too_slow() {
    for steps in 4..8 {
        assert_eq!(settled(MAX_CHUNK, steps, |_| 100), FULL, "{steps}");
    }
    assert_eq!(settled(MAX_CHUNK, 20, |_| 2000), MIN_CHUNK);
}

#[test]
fn a_chunk_cut_short_grows_nothing() {
    let mut chunk = Chunk::new(8192);
    chunk.took(64, Duration::from_millis(1));
    assert_eq!(chunk.texels(), 8192);
    chunk.took(100, Duration::from_millis(400));
    assert_eq!(chunk.texels(), MIN_CHUNK, "a slow one still shrinks it");
}
