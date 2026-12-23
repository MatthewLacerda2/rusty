//! A piece of a street as full as the full-size city's joining and leaving, with the load on a
//! worker as in a window.

use std::thread::JoinHandle;
use std::time::Duration;

use glam::Vec3;
use rusty::app::{prepare_in_background, Prepared, SceneLoader};
use rusty::navigation::test_support::add_box;
use rusty::scene::create::create_entity;
use rusty::scene::streaming::Streaming;
use rusty::scene::Scene;

use crate::streaming::City;
use crate::yardstick::spent;

/// 2 x 2 navmesh tiles.
const PIECE: f32 = 64.0;
/// Buildings a side: the city's pieces hold about 300 objects.
const SIDE: i32 = 17;
/// Ticks past a piece's tiles, all rebuilt by then.
const SETTLED: u32 = 40;

#[derive(Default)]
struct Worker(Option<(u32, JoinHandle<Result<Prepared, String>>)>);

impl SceneLoader for Worker {
    fn start(&mut self, op: u32, path: String) {
        let prepare = move || prepare_in_background(&path, &false.into());
        self.0 = Some((op, std::thread::spawn(prepare)));
    }
    fn finished(&mut self, op: u32) -> bool {
        let job = self.0.as_ref();
        job.is_some_and(|(at, job)| *at == op && job.is_finished())
    }
    fn take(&mut self, _: u32) -> Result<Prepared, String> {
        self.0.take().expect("finished").1.join().unwrap()
    }
    fn cancel(&mut self) {
        self.0 = None;
    }
}

fn street() -> City {
    let dir = crate::temp::dir().join("step_stream_change");
    std::fs::create_dir_all(&dir).unwrap();
    let mut scene = Scene::new();
    create_entity(&mut scene, "Walker", None);
    for corner in [0.0, PIECE].map(|x| Vec3::new(x, 0.0, 0.0)) {
        let edge = Vec3::new(0.5, 0.0, 0.5);
        let far = Vec3::new(PIECE - 0.5, 0.1, PIECE - 0.5);
        add_box(&mut scene, corner + edge, corner + far);
        for i in 0..SIDE * SIDE {
            let at = Vec3::new((i % SIDE) as f32, 0.0, (i / SIDE) as f32) * 3.6 + edge * 2.0;
            let min = corner + at;
            add_box(&mut scene, min, min + Vec3::new(1.5, 4.0, 1.5));
        }
    }
    let path = dir.join("city.scene").to_string_lossy().into_owned();
    rusty::edit::save_to_file(&scene, &path).unwrap();
    rusty::edit::split::split_scene(&path, Vec3::splat(PIECE)).unwrap();
    let mut city = City::closed(&dir, "step");
    city.start();
    city.set_loader(Worker::default());
    city
}

/// The longest tick from the source's move until the piece it brings or takes is settled.
fn longest(city: &City, x: f32, pieces: usize) -> Duration {
    city.walk_to(Vec3::new(x, 0.0, 0.5 * PIECE));
    let mut most = Duration::ZERO;
    let mut settling = 0;
    while settling < SETTLED {
        most = most.max(spent(|| city.step(1)));
        match city.with(|s| Streaming::loaded(s)).unwrap().len() == pieces {
            true => settling += 1,
            false => std::thread::sleep(Duration::from_millis(1)),
        }
    }
    most
}

/// `stream_change_max_ms`, less its drawing: a piece joins beside another, then leaves.
pub(super) fn change() -> Box<dyn FnMut() -> Duration> {
    let city = street();
    longest(&city, 0.5 * PIECE, 1);
    Box::new(move || {
        let join = longest(&city, PIECE - 3.0, 2);
        join.max(longest(&city, 0.5 * PIECE, 1))
    })
}
