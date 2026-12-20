//! A shown preview takes the Gaussian filter, and only the last pass runs the lent denoiser; the
//! finished maps do not depend on whether a sink watched the passes.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use super::bake::progressive::progressive_on;
use super::denoise_tests::{scene, with, Lent, Mock};
use super::progressive_tests::bits;
use super::*;

#[test]
fn a_shown_preview_is_filtered_and_only_the_last_pass_is_denoised() {
    let s = BakeSettings {
        samples_per_pass: 8,
        ..with(Denoiser::Oidn, 2)
    };
    let lent = Arc::new(Lent(Mock::Flatten, AtomicUsize::new(0)));
    let progress = BakeProgress::default().with_denoiser(lent.clone());
    let mut shown = |_: Pass, _: Vec<Lightmap>| {};
    let watched = progressive_on(&scene(), &s, &progress, (None, 2), &mut shown);
    // Two charts, each a bounce and its directions, on the last pass alone.
    assert_eq!(
        lent.1.load(Ordering::Relaxed),
        4,
        "one denoise per chart, per output"
    );
    struct Silent;
    impl PassSink for Silent {
        fn wants(&self) -> bool {
            false
        }
        fn pass(&mut self, _: Pass, _: Vec<Lightmap>) {}
    }
    let quiet = Arc::new(Lent(Mock::Flatten, AtomicUsize::new(0)));
    let progress = BakeProgress::default().with_denoiser(quiet.clone());
    let unwatched = progressive_on(&scene(), &s, &progress, (None, 2), &mut Silent);
    assert_eq!(quiet.1.load(Ordering::Relaxed), 4);
    assert_eq!(
        bits(&watched.expect("not cancelled")),
        bits(&unwatched.expect("not cancelled")),
        "the finished maps do not depend on the preview"
    );
}
