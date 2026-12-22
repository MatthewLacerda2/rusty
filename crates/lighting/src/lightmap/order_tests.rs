//! A bake's charts are finished largest first, on either path, and the denoiser is told how many
//! are left; past `ASSEMBLE_ALONE` a second large chart waits while a smaller one can be taken.

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use glam::Vec3;

use super::bake::bake_on;
use super::bake::largest::finish_charts;
use super::tests::{floor, settings, sun, wall};
use super::*;

/// Each chart it is handed: its edge and the charts left.
#[derive(Default)]
struct Seen(Mutex<Vec<(u32, usize)>>);

impl LightmapDenoiser for Seen {
    fn denoise(&self, _: &mut [Vec3], size: u32, dirs: bool, left: usize) -> Result<(), String> {
        if !dirs {
            self.0.lock().unwrap().push((size, left));
        }
        Ok(())
    }
}

/// Three charts, smallest first in the scene.
fn scene() -> BakeScene {
    let scaled = |mut mesh: BakeMesh, scale: f32| {
        mesh.scale_in_lightmap = scale;
        mesh
    };
    BakeScene {
        shadowmask: Default::default(),
        meshes: vec![
            scaled(floor(), 0.5),
            scaled(wall(), 1.0),
            scaled(floor(), 2.0),
        ],
        lights: vec![sun(false)],
        sky: Vec3::splat(0.4).into(),
        diffuse: Default::default(),
    }
}

fn largest_first_then(bake: impl FnOnce(&BakeScene, &BakeSettings, &BakeProgress)) {
    let seen = Arc::new(Seen::default());
    let progress = BakeProgress::default().with_denoiser(seen.clone());
    let s = BakeSettings {
        denoiser: Denoiser::Oidn,
        ..settings()
    };
    bake(&scene(), &s, &progress);
    let seen = seen.0.lock().unwrap();
    let left: Vec<usize> = seen.iter().map(|c| c.1).collect();
    assert_eq!(left, [3, 2, 1], "{seen:?}");
    assert!(seen.windows(2).all(|w| w[0].0 > w[1].0), "{seen:?}");
}

#[test]
fn a_one_shot_bake_denoises_its_largest_chart_first() {
    largest_first_then(|scene, s, progress| {
        bake_on(scene, s, progress, 1).expect("not cancelled");
    });
}

#[test]
fn a_progressive_bake_denoises_its_largest_chart_first() {
    largest_first_then(|scene, s, progress| {
        let mut sink = |_: Pass, _: Vec<Lightmap>| {};
        let run = (None, 1);
        super::bake::progressive::progressive_on(scene, s, progress, run, &mut sink)
            .expect("not cancelled");
    });
}

#[test]
fn a_second_large_chart_waits_while_a_small_one_can_be_taken() {
    // Two large, two small; the first large one does not finish until a small one has.
    let sizes = [16, 1024, 16, 1024];
    let order = Mutex::new(Vec::new());
    let small = (Mutex::new(false), Condvar::new());
    let finish = |c: usize| {
        order.lock().unwrap().push(c);
        if c == 1 {
            let done = small.0.lock().unwrap();
            let wait = small
                .1
                .wait_timeout_while(done, Duration::from_secs(20), |d| !*d);
            assert!(!wait.unwrap().1.timed_out(), "no small chart beside it");
        } else if sizes[c] == 16 {
            *small.0.lock().unwrap() = true;
            small.1.notify_all();
        }
    };
    finish_charts(&sizes, 2, &BakeProgress::default(), finish).expect("not cancelled");
    let order = order.into_inner().unwrap();
    assert_eq!(order.len(), 4, "{order:?}");
    // Chart 3, the other large one, is not taken while 1 is held and a small one waits.
    let at = |c: usize| order.iter().position(|&o| o == c).unwrap();
    assert!(at(0).min(at(2)) < at(3), "{order:?}");
}

#[test]
fn a_cancel_between_charts_leaves_the_rest() {
    let progress = BakeProgress::default();
    let done = Mutex::new(Vec::new());
    let finish = |c: usize| {
        done.lock().unwrap().push(c);
        progress.cancel();
    };
    assert_eq!(finish_charts(&[8, 32, 16], 1, &progress, finish), None);
    assert_eq!(done.into_inner().unwrap(), [1]);
}
