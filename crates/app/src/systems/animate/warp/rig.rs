//! Test hooks for motion warping: a guard whose `Lunge` clip travels 2 m along +X over 1 s, with
//! the window `Strike` from 0.25 s to 0.75 s (1 m of it), on the montage `Jab` and the graph node
//! `Lunge`; `Hit` and `HitNode` play the in-place `Strike` clip with the same window, `Flinch`
//! with none.

use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;

use crate::animation::test_rig::{mesh, slide, HIPS, LEG};
use crate::game::game_tests::{world_with, DT};
use crate::game::GameWorld;
use rusty_asset::animation_graph::{self, AnimationGraph};
use rusty_components::{ActiveMontage, AnimatorComponent, WarpTarget};
use rusty_scene::Scene;

thread_local! {
    static RIGS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub const START: f32 = 0.25;
pub const END: f32 = 0.75;
pub const TICKS: usize = 70;

pub fn graph(entry: &str, warps: bool, looping: bool) -> AnimationGraph {
    let w = match warps {
        true => serde_json::json!([{ "name": "Strike", "start": START, "end": END }]),
        false => serde_json::json!([]),
    };
    let montage = |name: &str, clip: &str| serde_json::json!({ "name": name, "clip": clip, "blend_in": 0, "blend_out": 0, "warps": w });
    serde_json::from_value(serde_json::json!({
        "nodes": [
            { "name": "Idle", "clip": "Idle", "is_loop": true },
            { "name": "Lunge", "clip": "Lunge", "is_loop": looping, "warps": w },
            { "name": "HitNode", "clip": "Strike", "is_loop": looping, "warps": w }
        ],
        "edges": [],
        "entry": entry,
        "montages": [montage("Jab", "Lunge"), montage("Hit", "Strike"),
            { "name": "Flinch", "clip": "Strike", "blend_in": 0, "blend_out": 0 }]
    }))
    .expect("a graph")
}

pub struct Rig {
    pub scene: Rc<RefCell<Scene>>,
    pub gw: GameWorld,
    pub id: u32,
    graph: AnimationGraph,
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    /// The montage's playhead, else the base layer's.
    pub time: f32,
    pub position: Vec3,
    pub yaw: f32,
}

impl Rig {
    pub fn new(graph: AnimationGraph) -> Self {
        let n = RIGS.with(|n| n.replace(n.get() + 1));
        let path = rusty_test_support::temp::dir().join(format!("warp{n}.animgraph"));
        animation_graph::save(&path, &graph).expect("saved");
        let mut scene = Scene::new();
        let id = scene.add_entity("Guard".to_string());
        let clips = vec![
            slide("Idle", &[LEG], 0.0, 0.0, 1.0),
            slide("Lunge", &[HIPS], 0.0, 2.0, 1.0),
            slide("Strike", &[HIPS], 0.0, 0.0, 1.0),
        ];
        scene.world.set_mesh(id, Some(mesh(clips)));
        scene.sync_skeletons();
        let anim = AnimatorComponent {
            graph: Some(path.to_string_lossy().into_owned()),
            is_playing: true,
            apply_root_motion: true,
            ..AnimatorComponent::default()
        };
        scene.world.set_animator(id, Some(anim));
        let scene = Rc::new(RefCell::new(scene));
        let mut gw = world_with(Rc::clone(&scene));
        gw.set_playing(true);
        Self {
            scene,
            gw,
            id,
            graph,
        }
    }

    pub fn with_anim<R>(&self, f: impl FnOnce(&mut AnimatorComponent) -> R) -> R {
        let mut scene = self.scene.borrow_mut();
        let mut anim = scene.world.animator_mut(self.id).expect("an animator");
        let out = f(&mut anim);
        drop(anim);
        out
    }

    pub fn play(&mut self, montage: &str) {
        let clips = self
            .scene
            .borrow()
            .world
            .mesh(self.id)
            .expect("a mesh")
            .clips
            .clone();
        let m = ActiveMontage::resolve(Some(&self.graph), &clips, montage, (None, None, 1.0));
        self.with_anim(|a| a.montages.play(m.expect("a montage")));
    }

    pub fn target(&mut self, name: &str, position: Vec3, yaw: Option<f32>) {
        let (name, yaw) = (name.to_string(), yaw.map(f32::to_radians));
        self.with_anim(|a| {
            a.warp_targets.set(WarpTarget {
                name,
                position,
                yaw,
            })
        });
    }

    pub fn tick(&mut self) -> Sample {
        self.gw.tick(DT);
        let s = self.scene.borrow();
        let anim = s.world.animator(self.id).expect("an animator");
        let time = anim
            .montages
            .playing
            .first()
            .map_or(anim.base.time, |m| m.time);
        let rotation = s.world.world_rotation(self.id);
        Sample {
            time,
            position: s.world.world_position(self.id),
            yaw: crate::animation::root_motion::yaw_of(rotation).to_degrees(),
        }
    }

    pub fn run(&mut self, ticks: usize) -> Vec<Sample> {
        (0..ticks).map(|_| self.tick()).collect()
    }
}

/// The first sample at or past clip time `at`.
pub fn at(trace: &[Sample], at: f32) -> Sample {
    *trace
        .iter()
        .find(|s| s.time >= at - 1e-4)
        .expect("the playhead reaches it")
}

pub fn bits(trace: &[Sample]) -> Vec<u32> {
    let flat = trace.iter().flat_map(|s| s.position.to_array());
    flat.chain(trace.iter().map(|s| s.yaw))
        .map(f32::to_bits)
        .collect()
}

/// Where the window ended: the sample that crossed its end, less the `Lunge`'s authored 2 m/s
/// along +X past it.
pub fn landed(trace: &[Sample]) -> Vec3 {
    let s = at(trace, END);
    s.position - Vec3::X * (2.0 * (s.time - END).max(0.0))
}
