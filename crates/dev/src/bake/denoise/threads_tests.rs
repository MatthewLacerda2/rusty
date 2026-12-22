//! How many threads a chart's denoise takes, and that the count never changes its bytes.

use super::{ffi, library, Oidn};

const LARGE: usize = ffi::KEEP_TEXELS + 1;

#[test]
fn a_large_chart_takes_the_idle_workers_cores_once_charts_run_short() {
    let oidn = Oidn::with_devices(8);
    let threads = |texels, left| oidn.threads(texels, left);
    assert_eq!(threads(LARGE, 815), Some(1), "every worker has a chart");
    assert_eq!(threads(LARGE, 8), Some(1));
    assert_eq!(threads(LARGE, 5), Some(4), "three idle, and its own");
    assert_eq!(threads(LARGE, 1), Some(8), "the last chart");
    assert_eq!(threads(LARGE, 0), Some(8));
    assert_eq!(threads(ffi::KEEP_TEXELS, 1), Some(1), "a small chart");
    assert_eq!(Oidn::with_devices(1).threads(LARGE, 9), None);
}

#[test]
fn oidn_gives_the_same_bytes_at_one_thread_and_at_many() {
    let Ok(api) = library() else { return };
    let size = 256u32;
    let mut state = 0x2545_f491_u32;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state as f32 / u32::MAX as f32
    };
    let noisy: Vec<[f32; 3]> = (0..size * size).map(|_| [next(), next(), next()]).collect();
    for directional in [false, true] {
        let cleaned = |threads| {
            let mut device = api.device(Some(threads)).expect("a device");
            let (mut color, mut out) = (noisy.clone(), vec![[0.0f32; 3]; noisy.len()]);
            let ran = device.lightmap(&mut color, &mut out, size, directional);
            ran.expect("denoised");
            out.iter()
                .flatten()
                .map(|v| v.to_bits())
                .collect::<Vec<u32>>()
        };
        let one = cleaned(1);
        for threads in [2, 4, 7] {
            assert!(
                cleaned(threads) == one,
                "{threads} threads, directional {directional}"
            );
        }
    }
}
