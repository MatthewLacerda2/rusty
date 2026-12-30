//! That no mark in a tile gives its repeat away.

use rusty::snyder::Image;

/// Why one mark gives the repeat away, if it does: the base colour blurred over a sixteenth of the
/// tile (0.25 m on 4 m) peaks both far outside its own spread and visibly off the mean. A field of
/// noise reaches 3 to 4 σ by chance over so many patches.
pub fn unique_mark(base: &Image) -> Option<String> {
    let blurred = blur(base, base.width() as i64 / 16);
    let n = blurred.len() as f32;
    let mean = blurred.iter().sum::<f32>() / n;
    let sigma = (blurred.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / n).sqrt();
    let peak = blurred.iter().map(|x| (x - mean).abs()).fold(0.0, f32::max);
    (peak > 4.5 * sigma && peak > 0.08 * mean).then(|| {
        format!(
            "one mark stands out: {:.1} σ, {:.0} % off the mean (want ≤ 4.5 σ or ≤ 8 %)",
            peak / sigma,
            100.0 * peak / mean
        )
    })
}

/// Luminance under three wrapped box passes of `width` in all, about a Gaussian that wide.
fn blur(img: &Image, width: i64) -> Vec<f32> {
    let (w, h) = (i64::from(img.width()), i64::from(img.height()));
    let luma = |p: &[f32; 4]| 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
    let mut v: Vec<f32> = img.pixels().iter().map(luma).collect();
    let r = (width / 2).max(1);
    for (dx, dy) in [(1, 0), (0, 1)].repeat(3) {
        let at = |x: i64, y: i64| v[(y.rem_euclid(h) * w + x.rem_euclid(w)) as usize];
        let mean = |x, y| (-r..=r).map(|d| at(x + d * dx, y + d * dy)).sum::<f32>();
        let next = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
        v = next.map(|(x, y)| mean(x, y) / (2 * r + 1) as f32).collect();
    }
    v
}

#[test]
fn the_unique_mark_check_flags_a_lone_blot_and_passes_a_field_of_them() {
    let blots = |n: f32| {
        Image::fill_uv(128, |u, v| {
            let d = ((u * n).fract() - 0.5).hypot((v * n).fract() - 0.5) / n;
            let c = if d < 0.03 { 0.1 } else { 0.5 };
            [c, c, c, 1.0]
        })
    };
    assert!(unique_mark(&blots(1.0)).is_some(), "one blot repeats");
    assert!(unique_mark(&blots(6.0)).is_none(), "thirty-six are texture");
}
