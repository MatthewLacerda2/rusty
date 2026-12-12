//! The pass seam moves no CPU bit: a primitive progressive bake hashes to what it hashed before the
//! loop called its tracer through `PassTracer`.

use glam::Vec3;

use super::progressive_tests::{bits, camera, lit, progressive};
use super::tests::settings;
use super::*;

/// FNV-1a over the texels' bits: order and every bit count.
fn hash(bits: &[u32]) -> u64 {
    let step = |h: u64, b: &u8| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
    let bytes = bits.iter().flat_map(|w| w.to_le_bytes());
    bytes
        .collect::<Vec<_>>()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325, step)
}

#[test]
fn a_progressive_bake_hashes_as_before_the_seam() {
    // Shown passes, a view split and the last pass all run through the seam.
    let s = BakeSettings {
        samples: 10,
        samples_per_pass: 4,
        filter_radius: 2,
        ..settings()
    };
    let view = camera(Vec3::new(-1.0, 3.0, 4.0), Vec3::ZERO, 1.0);
    let (maps, passes) = progressive(&lit(), &s, Some(view), 3);
    assert_eq!(passes.len(), 2, "the view split shows two passes");
    // Taken on `main` before the seam; f32 in scalar order on one target, so it holds anywhere
    // the bake's own "any thread count, same bits" holds.
    assert_eq!(hash(&bits(&maps)), 14_293_804_817_168_457_376);
}

/// A tracer from outside the CPU's: every texel lit by one flat colour, every ask recorded.
#[derive(Default)]
struct Flat {
    charts: Vec<Vec<TexelPoint>>,
    asks: Vec<PassAsk>,
}

const GREY: Vec3 = Vec3::splat(0.25);

impl PassTracer for Flat {
    fn begin(&mut self, texels: BakeTexels) {
        assert_eq!(texels.charts.len(), texels.meshes.len());
        self.charts = texels.charts;
    }

    fn pass(&mut self, ask: PassAsk, progress: &BakeProgress, out: &ChartLight) -> Option<()> {
        self.asks.push(ask);
        for (c, points) in self.charts.iter().enumerate() {
            progress.advance(points.len() as u64);
            let lit = TexelLight {
                direct: GREY,
                valid: true,
                ..TexelLight::INSIDE
            };
            if ask.wants_light() {
                out(c, points.clone(), vec![lit; points.len()]);
            }
        }
        Some(())
    }
}

#[test]
fn a_handed_tracer_bakes_what_it_traces() {
    let s = BakeSettings {
        samples: 10,
        samples_per_pass: 4,
        ..settings()
    };
    let (mut flat, mut shown) = (Flat::default(), 0);
    let mut sink = |_: Pass, maps: Vec<Lightmap>| shown += maps.len();
    let progress = BakeProgress::default();
    let maps = bake_progressive_with(&lit(), &s, &progress, (None, &mut sink), &mut flat);
    let maps = maps.expect("not cancelled");
    assert_eq!(
        (maps.len(), shown),
        (2, 4),
        "both meshes, at the last pass and two shown"
    );
    for map in &maps {
        let lit: Vec<Vec3> = map
            .texels()
            .into_iter()
            .filter(|t| *t != Vec3::ZERO)
            .collect();
        assert!(
            !lit.is_empty() && lit.iter().all(|t| t.abs_diff_eq(GREY, 1e-5)),
            "{lit:?}"
        );
    }
    let asked: Vec<(u32, u32, bool, bool)> = (flat.asks.iter())
        .map(|a| (a.done.rest, a.step.rest, a.show, a.last))
        .collect();
    let (pass, show, last) = ((false, false), (true, false), (false, true));
    let rows = [
        (0, 4, pass),
        (4, 0, show),
        (4, 4, pass),
        (8, 0, show),
        (8, 2, last),
    ];
    let expect: Vec<_> = rows.iter().map(|&(d, s, (sh, l))| (d, s, sh, l)).collect();
    assert_eq!(
        asked, expect,
        "a pass, then a shown resolve, until the last"
    );
}
