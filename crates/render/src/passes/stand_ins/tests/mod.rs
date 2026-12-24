//! A world of 2 m boxes, each a piece of its own, opened as `Streaming.Open` leaves it once
//! its base is in.

mod fade;
mod held;
mod leaving;
mod life;
mod looks;
mod reads;
mod targets;

use std::path::PathBuf;

use glam::{Vec2, Vec3};

use crate::{readback, RenderCounters, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_asset::lightmap_page::bc6h_level;
use rusty_asset::texture_import::bc7_srgb_level;
use rusty_scene::streaming::stand_in::StandInVertex;
use rusty_scene::streaming::{Atlas, Piece, StandIn, Streaming, WorldManifest};
use rusty_scene::{Camera, Scene};

const RES: u32 = 48;
const RED: Vec3 = Vec3::new(0.8, 0.1, 0.1);
/// Where the eye looks, and the first piece stands.
const AHEAD: Vec3 = Vec3::new(0.0, 0.0, -6.0);

#[derive(Clone, Copy)]
struct Block {
    at: Vec3,
    base: Vec3,
    glow: Option<Vec3>,
}

const fn block(at: Vec3) -> Block {
    Block {
        at,
        base: RED,
        glow: None,
    }
}

fn stand_in(b: Block) -> StandIn {
    let (vertices, indices) = rusty_components::mesh::primitives::generate_box(2.0, 2.0, 2.0);
    let vertices = vertices.iter().map(|v| StandInVertex {
        position: b.at + Vec3::from(v.position),
        normal: v.normal.into(),
        uv: Vec2::splat(0.5),
    });
    let atlas = Atlas {
        edge: 4,
        base: vec![bc7_srgb_level(4, &[b.base; 16], 1)],
        emission: b.glow.map(|glow| vec![bc6h_level(4, &[glow; 16], 1)]),
    };
    StandIn::new(vertices.collect(), indices, atlas).expect("whole")
}

struct Town {
    scene: Scene,
    dir: PathBuf,
}

impl Town {
    /// `spoil` runs once the files are written and before the world opens.
    fn spoilt(mut scene: Scene, blocks: &[Block], spoil: impl FnOnce(&std::path::Path)) -> Self {
        let dir = rusty_test_support::temp::dir().join("town");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the world's folder");
        let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).expect("written");
        write("base.scene", "{}");
        let pieces = blocks.iter().enumerate().map(|(i, &b)| {
            let (scene, hlod) = (format!("{i}.scene"), format!("{i}.scene.hlod"));
            write(&scene, "{}");
            stand_in(b).save(&dir.join(&hlod)).expect("saved");
            Piece {
                scene,
                min: b.at - 1.0,
                max: b.at + 1.0,
                stand_in: Some(hlod),
            }
        });
        let manifest = WorldManifest {
            base: "base.scene".into(),
            cell: Vec3::splat(10.0),
            pieces: pieces.collect(),
        };
        write("a.world.json", &manifest.to_json().expect("json"));
        spoil(&dir);
        scene.set_playing(true);
        let mut town = Self { scene, dir };
        town.open();
        town
    }

    fn new(blocks: &[Block]) -> Self {
        Self::spoilt(dark(), blocks, |_| {})
    }

    fn open(&mut self) {
        Streaming::open(&mut self.scene, &self.dir, "a.world.json").expect("opened");
        let base = self.path("base.scene");
        Streaming::on_single_load(&mut self.scene, &base, &Default::default());
        self.scene.open_loaded(Some(base));
    }

    fn path(&self, file: &str) -> String {
        rusty_core::paths::stored(&rusty_core::paths::to_slash(&self.dir.join(file)))
    }

    /// The piece's scene joins the World, as its load leaves it.
    fn join(&mut self, piece: usize) -> u32 {
        let path = self.path(&format!("{piece}.scene"));
        let settings = self.scene.settings();
        (self.scene).join_loaded(None, path, settings, &[], Default::default())
    }
}

/// No light at all.
fn dark() -> Scene {
    let mut scene = Scene::new();
    crate::test_gpu::black_sky(&mut scene);
    scene.ambient_intensity = 0.0;
    scene
}

fn eye() -> Camera {
    Camera::new(Vec3::ZERO, -90.0, 0.0)
}

fn renderer() -> Option<Renderer> {
    crate::test_gpu::headless_or_skip(RES, RES)
}

fn shot(r: &mut Renderer, scene: &Scene, eye: &Camera) -> (Vec<u8>, RenderCounters) {
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let out = view.color_target_view().expect("a target");
    r.render(&mut view, scene, eye, &out, false);
    let target = view.color_target().expect("a target");
    let px = readback::read_texture_rgba8(&r.device, &r.queue, target, RES, RES);
    (px, r.frame_counters)
}

fn centre(px: &[u8]) -> [i32; 3] {
    let at = ((RES / 2 * RES + RES / 2) * 4) as usize;
    [0, 1, 2].map(|c| i32::from(px[at + c]))
}

fn drawn(r: &mut Renderer, scene: &Scene) -> u32 {
    shot(r, scene, &eye()).1.stand_ins
}
