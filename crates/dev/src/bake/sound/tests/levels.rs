use super::walk;
use crate::bake::sound::SoundInput;
use rusty_acoustics::{encode, Settings};

#[test]
// lint: allow(skip) a timing measurement in a release build, run by hand, never a gate
#[ignore = "a release-build measurement, run by hand"]
fn cost_at_dust2_scale() {
    let scene = rusty_scene::test_levels::rooms::rooms(20);
    let nav = walk(&scene);
    let start = std::time::Instant::now();
    let input = SoundInput::gather(&scene, Some(&nav), Settings::default());
    println!("gathered in {:.1?}", start.elapsed());
    let (paths, found) = input.bake().expect("rooms");
    println!(
        "{} zones, {} openings, {} points, {} links, {} KiB, {found:?} in {:.1?}",
        paths.zones.len(),
        paths.openings.len(),
        paths.points(),
        paths.links(),
        encode(&paths).len() / 1024,
        start.elapsed()
    );
}
