use glam::Vec3;

use super::super::cache::StaticTiles;
use super::super::persist_tests::light;
use super::super::plan::{AtlasPlan, MIN_TILE};
use super::super::slots::{tests::lcg, ShadowSlots};
use super::super::view::{Frame, Reach};
use super::super::{AtlasFit, AtlasSize, Tile, Want};
use super::{Around, CaptureTiles, Held};
use crate::clusters::LocalLight;
use crate::ibl::cubemap_capture::{face_camera, CubemapFace};
use rusty_core::settings::quality::{LampAtlas, ShadowQuality};
use rusty_scene::{Camera, LightType, Scene, SceneId};

type Lamp = (u32, LocalLight);

/// A player and a probe at `PROBE` over one atlas of 16 of the smallest tiles.
struct Rig {
    scene: SceneId,
    quality: ShadowQuality,
    slots: ShadowSlots,
    capture: CaptureTiles,
    probe: Vec3,
}

/// Behind the player, who looks down -Z from the origin.
const PROBE: Vec3 = Vec3::new(0.0, 0.0, 20.0);

fn point(id: u32, at: Vec3) -> Lamp {
    (id, light(LightType::Point, at, 1.0))
}

/// Every face sees it.
fn by_probe(id: u32) -> Lamp {
    point(id, PROBE + Vec3::Y * 0.5)
}

fn by_player(id: u32) -> Lamp {
    point(id, Vec3::new(0.0, 0.0, -5.0))
}

impl Rig {
    fn new() -> Self {
        let quality = ShadowQuality {
            lamp_atlas_resolution: LampAtlas::Side(512),
            ..ShadowQuality::default()
        };
        let mut capture = CaptureTiles::default();
        capture.begin(quality, AtlasSize::of_side(512));
        Self {
            scene: Scene::new().id(),
            quality,
            slots: ShadowSlots::default(),
            capture,
            probe: PROBE,
        }
    }

    fn player(&mut self, lamps: &[Lamp], eye: Vec3) -> AtlasPlan {
        let (ids, lights) = split(lamps);
        let camera = Camera::new(eye, -90.0, 0.0);
        let frame = self.frame((&ids, &lights), &camera);
        let alive = |id| ids.contains(&id);
        self.slots.plan(Some(self.scene), &frame, alive)
    }

    fn face(&mut self, lamps: &[Lamp], face: CubemapFace) -> AtlasPlan {
        let (ids, lights) = split(lamps);
        let frame = self.frame((&ids, &lights), &face_camera(self.probe, face));
        let around = Around {
            lights: &lights,
            far: 100.0,
        };
        let held = held(&self.slots, self.scene, frame.size);
        let alive = |id| ids.contains(&id);
        self.capture.plan(held, &frame, around, alive)
    }

    fn size(&self) -> AtlasSize {
        AtlasFit::fixed(self.quality.lamp_atlas_resolution, None).unwrap()
    }

    fn tore(&mut self, lamps: &[Lamp]) -> bool {
        let held = held(&self.slots, self.scene, self.size());
        let alive = |id| lamps.iter().any(|l| l.0 == id);
        self.capture.tore(held, self.quality, alive)
    }

    fn frame<'a>(
        &self,
        (ids, lights): (&'a [u32], &'a [(LocalLight, bool)]),
        camera: &Camera,
    ) -> Frame<'a> {
        Frame {
            lights,
            ids,
            view_proj: camera.build_view_projection(1.0),
            eye: camera.position,
            size: self.size(),
            reach: Reach::ENDLESS,
        }
    }
}

fn held(slots: &ShadowSlots, scene: SceneId, size: AtlasSize) -> Held<'_> {
    Held { slots, scene, size }
}

fn split(lamps: &[Lamp]) -> (Vec<u32>, Vec<(LocalLight, bool)>) {
    lamps.iter().map(|&(id, l)| (id, (l, true))).unzip()
}

/// The lamps `plan` shadows, by id.
fn shadowed(plan: &AtlasPlan, lamps: &[Lamp]) -> Vec<u32> {
    let mut ids: Vec<u32> = plan.shadows.iter().map(|s| lamps[s.0].0).collect();
    ids.sort();
    ids
}

fn overlap(a: &Tile, b: &Tile) -> bool {
    (0..2).all(|i| a.origin[i] < b.origin[i] + b.size && b.origin[i] < a.origin[i] + a.size)
}

#[path = "cases_tests.rs"]
mod cases;
#[path = "kept_tests.rs"]
mod kept;
#[path = "size_tests.rs"]
mod size;

#[test]
fn captures_between_a_moving_players_frames_forget_none_of_its_tiles() {
    let mut seed = 11;
    let mut pick = |n: u32| lcg(&mut seed) % n;
    let mut rig = Rig::new();
    let mut cache = StaticTiles::default();
    let key = (rig.scene, 0, 0);
    let mut own = 0;
    for frame in 0..600 {
        let spread = |i: u32| Vec3::new(0.0, 0.0, 24.0 - 3.0 * i as f32);
        let lamps: Vec<Lamp> = (0..12)
            .filter(|_| pick(4) > 0)
            .map(|i| match i % 3 {
                0 => point(i, spread(i)),
                _ => (i, light(LightType::Spotlight, spread(i), 1.0)),
            })
            .collect();
        let player = rig.player(&lamps, Vec3::Z * pick(20) as f32);
        cache.commit(key, player.tiles.iter().copied());
        rig.tore(&lamps);
        let plan = rig.face(&lamps, CubemapFace::ALL[frame % 6]);
        for tile in plan.tiles.iter().filter(|t| !player.tiles.contains(t)) {
            own += 1;
            let hit = player.tiles.iter().any(|t| overlap(t, tile));
            assert!(!hit, "frame {frame}: {tile:?} over the player's");
            assert!(tile.size >= MIN_TILE && tile.origin.iter().all(|o| o + tile.size <= 512));
        }
        cache.commit(key, plan.tiles.iter().copied());
        assert!(cache.stale(key, &player.tiles).is_empty(), "frame {frame}");
    }
    assert!(own > 100, "control: the capture found room of its own");
}
