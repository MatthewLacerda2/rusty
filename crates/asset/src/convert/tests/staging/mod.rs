//! A failure leaves the old cache; a swap clears what a crash left.

use super::super::stage::hook::{self, Step};
use super::super::Converted;
use super::super::{lock, refresh, Converter, Staging};
use super::COPY;
use crate::ImportError;
use std::path::Path;

const FAILING: Converter = Converter {
    convert: failing,
    ..COPY
};

fn failing(_: &Path, to: &Staging) -> Result<Converted, ImportError> {
    std::fs::write(&to.glb, "half").unwrap();
    Err(ImportError::Parse("broken".into()))
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_failing_converter_leaves_the_old_cache_intact() {
    let dir = rusty_test_support::temp::dir();
    let (source, out) = (dir.join("a.src"), dir.join("a.src.glb"));
    std::fs::write(&source, "one").unwrap();
    refresh(&COPY, &source, &out).unwrap();
    let before = names(&dir);

    std::fs::write(&source, "two").unwrap();
    assert!(refresh(&FAILING, &source, &out).is_err());
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "one");
    assert_eq!(names(&dir), before, "the staging folder is removed");
}

#[test]
fn a_reconversion_clears_what_a_crash_left() {
    let dir = rusty_test_support::temp::dir();
    let (source, out) = (dir.join("a.src"), dir.join("a.src.glb"));
    std::fs::write(&source, "one").unwrap();
    std::fs::create_dir_all(dir.join(".a.src.glb.999.0.staging/junk")).unwrap();
    // A stamp write a crash cut short.
    std::fs::write(dir.join("a.src.glb.source.999.3.tmp"), "half").unwrap();

    refresh(&COPY, &source, &out).unwrap();
    assert_eq!(names(&dir), ["a.src", "a.src.glb", "a.src.glb.source"]);
}

#[test]
fn the_old_stamp_goes_before_the_new_glb_is_stamped() {
    let dir = rusty_test_support::temp::dir();
    let (source, out) = (dir.join("a.src"), dir.join("a.src.glb"));
    std::fs::write(&source, "one").unwrap();
    refresh(&COPY, &source, &out).unwrap();
    std::fs::write(&source, "two").unwrap();
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let (log, at) = (seen.clone(), out.clone());
    hook::set(move |step| {
        if step != Step::Staged {
            let stamped = at.with_file_name("a.src.glb.source").is_file();
            let held = std::fs::read_to_string(&at).unwrap();
            log.borrow_mut().push((step, held, stamped));
        }
    });
    let result = refresh(&COPY, &source, &out);
    hook::unset();
    result.unwrap();
    assert_eq!(
        *seen.borrow(),
        [
            // A crash here re-converts.
            (Step::GlbIn, "two".into(), false),
            (Step::Stamped, "two".into(), true),
        ]
    );
}

#[test]
fn without_the_lock_an_interleaved_conversion_wins_over_the_one_it_cleared() {
    let dir = rusty_test_support::temp::dir();
    let (source, out) = (dir.join("a.src"), dir.join("a.src.glb"));
    let (b_source, b_out) = (dir.join("b-copy.src"), out.clone());
    std::fs::write(&source, "three").unwrap();
    std::fs::write(&b_source, "two").unwrap();
    hook::set(move |at| {
        if at == Step::Staged {
            lock::unavailable(|| refresh(&COPY, &b_source, &b_out)).unwrap();
        }
    });
    let a = refresh(&COPY, &source, &out);
    hook::unset();
    // B cleared A's staging folder.
    assert!(a.is_err(), "{a:?}");
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "two");
}
