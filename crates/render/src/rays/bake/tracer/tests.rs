//! No GPU: the chunk's size, and the tolerance against two CPU seeds' noise.

use super::compare::gap;
use super::lamps::Lamp;
use super::packing::{chunk, CHUNK_RAYS, MAX_CHUNK, MIN_CHUNK};
use super::scenes::{grid, scene, settings, shapes};
use super::DIRECT_TOLERANCE;
use rusty_lighting::lightmap::direct_texels;

#[test]
fn a_chunk_casts_at_most_its_ray_budget() {
    let area = Lamp::of(&scene(shapes()[3].1).lights[0]);
    let point = Lamp::of(&scene(shapes()[1].1).lights[0]);
    assert_eq!(chunk(&[], 8), MAX_CHUNK, "validity alone is cheap");
    let n = chunk(&[area, point], 8);
    assert!(n as u64 * (32 + area.rays(8) + point.rays(8)) <= CHUNK_RAYS);
    assert_eq!(
        chunk(&vec![area; 4096], 32),
        MIN_CHUNK,
        "never fewer than a workgroup"
    );
}

#[test]
fn an_area_light_casts_twice_its_strata_at_most_and_a_mask_one_more() {
    let area = Lamp::of(&scene(shapes()[3].1).lights[0]);
    assert_eq!(area.rays(8), 2 * 64 + 1);
}

#[test]
fn two_cpu_seeds_differ_by_less_than_the_tolerance() {
    let s = scene(shapes()[3].1);
    let texels: Vec<_> = grid().into_iter().map(|(m, p)| (m as u64, p)).collect();
    let a = direct_texels(&s, &settings(1), &texels);
    let b = direct_texels(&s, &settings(2), &texels);
    let g = gap(&a, &b);
    eprintln!(
        "two CPU seeds, 64 direct samples, area light: mean {:.5}, worst {:.5}, dir {:.5}",
        g.mean, g.worst, g.dir
    );
    assert!(g.mean > 0.0, "an Area light is noisy");
    assert!(
        g.mean <= DIRECT_TOLERANCE.0 && g.worst <= DIRECT_TOLERANCE.1,
        "{g:?}"
    );
}
