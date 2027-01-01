use std::cell::Cell;
use std::rc::Rc;

use super::*;
use crate::OcclusionSettings;

/// The occlusion rays cast too, which `rays` does not count.
fn counted(level: &mut Level) -> Rc<Cell<usize>> {
    let casts = Rc::new(Cell::new(0));
    let count = Rc::clone(&casts);
    level.maestro.set_occluder(Box::new(move |a, b, _, _| {
        count.set(count.get() + 1);
        let part = (10.0 - a.x) / (b.x - a.x);
        let hit = (part > 0.0 && part < 1.0).then(|| sheet(part * a.distance(b)));
        hit.into_iter().collect()
    }));
    casts
}

/// Searches finished and routes heard.
fn held(level: &mut Level) -> (u64, usize) {
    let heard = level.maestro.live_routes().len();
    let routes = level.maestro.routes_mut();
    (routes.ear.searches(), heard)
}

#[test]
fn off_casts_no_ray_and_no_wall_does_anything() {
    let mut level = Level::new(&[2.0]);
    let casts = counted(&mut level);
    level.maestro.set_propagation(Propagation::Off);
    level.maestro.set_occlusion_settings(OcclusionSettings {
        strength: 1.0,
        ..OcclusionSettings::default()
    });
    level.play();
    let mix = level.ticks(20)[19];
    assert_eq!((casts.get(), level.rays.get()), (0, 0));
    assert_eq!(level.maestro.source_occlusion(1), 0.0);
    assert_eq!(held(&mut level), (0, 0));
    assert!(level.maestro.routes_mut().net.is_empty());
    assert!(mix.low_pass >= 22_000.0, "{mix:?}");
}

#[test]
fn simple_muffles_and_keeps_no_search() {
    let mut level = Level::new(&[2.0]);
    level.maestro.set_propagation(Propagation::Simple);
    level.play();
    level.ticks(5);
    assert!(level.maestro.source_occlusion(1) > 0.9);
    assert_eq!(held(&mut level), (0, 0));
    assert_eq!(level.rays.get(), 0);
    assert!(level.maestro.routes_mut().net.is_empty());
}

#[test]
fn leaving_paths_glides_and_frees_and_coming_back_finds_the_route_again() {
    let mut level = Level::new(&[2.0]);
    level.play();
    let paths_mix = level.ticks(30)[29];
    for mode in [Propagation::Simple, Propagation::Off] {
        level.maestro.set_propagation(mode);
        let gliding = level.ticks(40);
        let step = (gliding[0].gain - paths_mix.gain).abs();
        assert!(step < 0.06, "{mode}: a step of {step}");
        assert_ne!(gliding[39], paths_mix, "{mode}");
        assert_eq!(held(&mut level).1, 0, "{mode}");
        let routes = level.maestro.routes_mut();
        assert!(routes.net.is_empty() && routes.ear.searches() == 0);

        level.maestro.set_propagation(Propagation::Paths);
        let (here, net) = (paths(0.0, &[2.0]), level.maestro.routes_mut().net_mut());
        net.follow(&[&here]);
        let back = level.ticks(40)[39];
        assert!((back.gain - paths_mix.gain).abs() < 1e-4, "{mode} {back:?}");
        assert_eq!(held(&mut level).1, 1, "{mode}");
    }
}
