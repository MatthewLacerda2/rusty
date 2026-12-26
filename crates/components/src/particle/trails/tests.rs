use glam::Vec3;

use super::*;
use crate::particle::Particle;

fn config(ratio: f32) -> ParticleTrails {
    ParticleTrails {
        ratio,
        time: 100.0,
        min_vertex_distance: 0.0,
        ..Default::default()
    }
}

fn particles(n: usize) -> Vec<Particle> {
    vec![Particle::at(Vec3::ZERO, 1.0, [1.0; 4], 100.0); n]
}

fn tick(store: &mut TrailStore, c: &ParticleTrails, ps: &mut [Particle]) {
    store.advance(1.0);
    store.record(c, ps, 8);
}

#[test]
fn a_ratio_of_the_particles_gets_a_trail() {
    let (mut store, mut ps) = (TrailStore::default(), particles(8));
    tick(&mut store, &config(0.25), &mut ps);
    let with = ps.iter().filter(|p| matches!(p.trail, TrailRef::At(_)));
    assert_eq!((with.count(), store.len()), (2, 2));
}

#[test]
fn a_full_trail_thins_its_oldest_points_and_keeps_its_tail() {
    let (mut store, mut ps) = (TrailStore::default(), particles(1));
    for i in 0..40 {
        ps[0].position = Vec3::X * i as f32;
        tick(&mut store, &config(1.0), &mut ps);
    }
    let x: Vec<f32> = store.points(ps[0].trail).map(|p| p.x).collect();
    assert_eq!(x.len(), TRAIL_POINTS);
    assert_eq!((x[0], x[x.len() - 1]), (0.0, 39.0), "both ends stay");
    assert_eq!(x[1] - x[0], 2.0, "old ones are sparse");
    assert_eq!(x[x.len() - 1] - x[x.len() - 2], 1.0, "new ones are not");
}

#[test]
fn an_orphaned_trail_fades_and_at_most_cap_of_them_wait() {
    let (mut store, mut ps) = (TrailStore::default(), particles(20));
    let mut c = config(1.0);
    c.time = 3.0;
    for i in 0..2 {
        ps.iter_mut().for_each(|p| p.position = Vec3::X * i as f32);
        tick(&mut store, &c, &mut ps);
    }
    tick(&mut store, &c, &mut []);
    assert_eq!(store.len(), 8, "capped");
    for _ in 0..4 {
        tick(&mut store, &c, &mut []);
    }
    assert!(store.is_empty(), "faded");
}

#[test]
fn a_particle_listed_twice_gets_two_trails() {
    let (mut store, mut ps) = (TrailStore::default(), particles(1));
    tick(&mut store, &config(1.0), &mut ps);
    let mut twice = vec![ps[0], ps[0]];
    tick(&mut store, &config(1.0), &mut twice);
    assert_ne!(twice[0].trail, twice[1].trail);
    assert_eq!(store.len(), 2);
}

#[test]
fn trails_turned_off_and_on_never_join_a_newborn_to_an_older_particle() {
    let (mut store, mut ps) = (TrailStore::default(), particles(1));
    tick(&mut store, &config(1.0), &mut ps);
    tick(&mut store, &config(0.0), &mut ps);
    ps.extend(particles(1));
    ps[0].position = Vec3::X;
    store.adopt(&config(1.0), &mut ps[1..]);
    ps[1].position = Vec3::Y;
    tick(&mut store, &config(1.0), &mut ps);
    let points = |p: &Particle| store.points(p.trail).collect::<Vec<_>>();
    assert_eq!(points(&ps[1]), [Vec3::ZERO, Vec3::Y], "from its birth");
    assert_eq!(points(&ps[0]), [Vec3::X]);
}
