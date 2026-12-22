//! What no freed video memory helps: a buffer past the GPU's, a bake past the machine's RAM.

use super::tests::{card, needs, GB, IGNORE};
use super::{choose, BakeSettings, Choice, Lightmapper, Needs};

/// `needs` on a card with nearly nothing free, so only a check before the free memory's answers.
fn full(l: Lightmapper, needs: Needs) -> Result<Choice, String> {
    let settings = BakeSettings {
        lightmapper: l,
        ..Default::default()
    };
    choose(&settings, Some(&card(Some(1))), needs, IGNORE)
}

#[test]
fn a_buffer_past_what_the_gpu_takes_bakes_on_the_cpu_under_auto_and_is_refused_under_gpu() {
    let at = |bytes| {
        let mut needs = needs(2);
        needs.vram.largest = ("triangles", bytes);
        needs
    };
    let auto = full(Lightmapper::Auto, at(4 * GB + 1)).unwrap();
    assert_eq!(auto.ran.gpu, None);
    let part = "the scene's triangles take 4.0 GB, past the 4.0 GB Card holds in one buffer";
    assert!(auto.ran.why.contains(part), "{auto:?}");
    let why = full(Lightmapper::Gpu, at(4 * GB + 1)).unwrap_err();
    assert!(why.contains(part) && why.contains("\"CPU\""), "{why}");
    let fits = full(Lightmapper::Auto, at(4 * GB)).unwrap();
    assert!(fits.ran.gpu.is_some(), "a buffer at the limit fits");
}

#[test]
fn a_gpu_bake_past_the_machines_ram_goes_to_the_cpu_under_auto_alone() {
    let at = |ram, machine| Needs {
        ram,
        machine,
        ..needs(2)
    };
    let auto = full(Lightmapper::Auto, at(17 * GB, Some(16 * GB))).unwrap();
    assert_eq!(auto.ran.gpu, None);
    assert!(auto.ran.why.contains("17.0 GB of RAM"), "{auto:?}");
    // The RAM check itself refuses this one, with what to lower.
    let gpu = full(Lightmapper::Gpu, at(17 * GB, Some(16 * GB))).unwrap();
    assert!(gpu.ran.gpu.is_some());
    for machine in [Some(16 * GB), None] {
        let fits = full(Lightmapper::Auto, at(16 * GB, machine)).unwrap();
        assert!(fits.ran.gpu.is_some(), "{machine:?}");
    }
}
