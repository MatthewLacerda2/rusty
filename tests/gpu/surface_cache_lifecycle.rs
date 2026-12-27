//! The surface cache on the lifecycle matrix: one view, drawn through every event, lights the World
//! it comes out in as it first did.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use glam::Vec3;
use rusty::core::settings::quality::EffectQuality;
use rusty::render::{readback, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty::scene::Camera;

use crate::lifecycle::{self, Matrix};

const RES: u32 = 40;
/// For each patch to be asked for and trusted.
const FRAMES: u32 = 24;

const ROOM: &str = "\
local function wall(name, x, y, z, sx, sy, sz, color)
    local id = Scene.CreateEntity(name, 'Box')
    Transform.SetPosition(id, x, y, z)
    Transform.SetLocalScale(id, sx, sy, sz)
    Material.DefineAsset(name, { base_color = color, roughness = 1.0 })
    Material.Set(id, name)
    Scene.SetStatic(id, true)
end
wall('ground', 0, -0.1, 0, 8, 0.2, 8, { 0.8, 0.8, 0.8 })
wall('lit', 3, 1.5, 0, 0.2, 3, 8, { 0.9, 0.1, 0.1 })
wall('shaded', -3, 1.5, 0, 0.2, 3, 8, { 0.8, 0.8, 0.8 })
Scene.SetStatic(Scene.FindEntityByName('lit'), false)
local sun = Scene.CreateEntity('Sun', 'DirectionalLight')
Transform.SetRotation(sun, -20, -90, 0)
local cam = Scene.CreateEntity('Eye')
Scene.AddComponent(cam, 'Camera')
Scene.AddComponent(cam, 'PostProcessing')";

fn room(cell: &mut lifecycle::Cell) {
    cell.run(ROOM).expect("the room");
    let mut scene = cell.scene().borrow_mut();
    let eye = scene.find_entity_by_name("Eye").expect("the camera");
    let mut volume = scene.world.post_processing_mut(eye).expect("a volume");
    let cache = &mut volume.surface_cache;
    (cache.active, cache.quality) = (true, EffectQuality::Medium);
    (volume.ssao.active, volume.bloom.active, volume.ssr.active) = (false, false, false);
}

/// The shaded wall's mean colour, of 255.
fn drawn(r: &mut Renderer, view: &mut RenderView, cell: &lifecycle::Cell) -> Vec3 {
    let scene = cell.scene().borrow();
    let eye = Camera::new(Vec3::new(1.5, 1.5, 0.0), 180.0, 0.0);
    let out = view.color_target_view().expect("a target");
    for _ in 0..FRAMES {
        r.render(view, &scene, &eye, &out, false);
    }
    let target = view.color_target().expect("a target");
    let px = readback::read_texture_rgba8(&r.device, &r.queue, target, RES, RES);
    let lit = px
        .chunks_exact(4)
        .map(|p| Vec3::new(p[0].into(), p[1].into(), p[2].into()));
    lit.sum::<Vec3>() / (RES * RES) as f32
}

/// Every Play draws a while with the sun gone.
#[test]
fn a_view_drawn_through_every_event_lights_the_world_as_it_first_did() {
    let Some(r) = rusty::render::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let kept = Rc::new(RefCell::new((view, r)));
    let played = kept.clone();
    // Every event ends in the World it began in.
    let first = Cell::new(None);
    Matrix::new(room)
        .during_play(move |cell| {
            cell.run("Scene.DestroyEntity(Scene.FindEntityByName('Sun'))")?;
            cell.run("Time.Step(1)")?;
            let (view, r) = &mut *played.borrow_mut();
            drawn(r, view, cell);
            Ok(())
        })
        .check("the wall is lit as at first", move |cell| {
            let (view, r) = &mut *kept.borrow_mut();
            let now = drawn(r, view, cell);
            let was = first.get().unwrap_or(now);
            first.set(Some(was));
            if r.frame_counters.surface_cache_patches == 0 {
                return Err("no patch is held".to_string());
            }
            match (was - now).abs().max_element() < 0.01 * was.max_element() {
                true => Ok(()),
                false => Err(format!("{now}, not {was}")),
            }
        })
        .holds();
}
