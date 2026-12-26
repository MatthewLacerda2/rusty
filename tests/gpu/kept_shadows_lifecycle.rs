//! Static trees kept in the sun's layers, on the lifecycle matrix: one view, drawn through every
//! event, shows the World it comes out in as it first did.

use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;
use rusty::render::{readback, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty::scene::Camera;

use crate::lifecycle::{self, Matrix};

const RES: u32 = 64;

const WOOD: &str = "\
local ground = Scene.CreateEntity('ground', 'Box')
Transform.SetPosition(ground, 0, -0.1, 0)
Transform.SetLocalScale(ground, 60, 0.2, 60)
Scene.SetStatic(ground, true)
for i = 1, 6 do
    local tree = Scene.CreateEntity('tree' .. i)
    Transform.SetPosition(tree, i * 2 - 7, 0, -i * 2)
    Scene.SetStatic(tree, true)
    Scene.AddComponent(tree, 'LODGroup')
    for level, kind in ipairs({ 'Sphere', 'Box' }) do
        local part = Scene.CreateEntity('level' .. level .. ' of ' .. i, kind)
        Scene.SetParent(part, tree)
        Transform.SetLocalPosition(part, 0, 1.5, 0)
        Scene.SetStatic(part, true)
        Component.Set(part, 'Mesh', { min_screen_size = 0.001 })
        LODGroup.SetRenderers(tree, level - 1, { part })
    end
    LODGroup.SetSize(tree, 2)
    LODGroup.SetLevelHeight(tree, 0, 0.2)
end
local sun = Scene.CreateEntity('Sun', 'DirectionalLight')
Transform.SetRotation(sun, -50, 30, 0)";

fn drawn(r: &mut Renderer, view: &mut RenderView, cell: &lifecycle::Cell, z: f32) -> Vec<u8> {
    let scene = cell.scene().borrow();
    let eye = Camera::new(Vec3::new(0.0, 4.0, z), -90.0, -25.0);
    let out = view.color_target_view().expect("a target");
    r.render(view, &scene, &eye, &out, false);
    let target = view.color_target().expect("a target");
    readback::read_texture_rgba8(&r.device, &r.queue, target, RES, RES)
}

/// Every Play moves a tree and walks, so the trees change level in it.
#[test]
fn a_wood_drawn_through_every_event_casts_as_it_first_did() {
    let Some(r) = rusty::render::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let kept = Rc::new(RefCell::new((view, r)));
    let played = kept.clone();
    let first = RefCell::new(None::<Vec<u8>>);
    Matrix::new(|cell| drop(cell.run(WOOD).expect("the wood")))
        .during_play(move |cell| {
            cell.run("Transform.SetPosition(Scene.FindEntityByName('tree3'), 4, 0, 0)")?;
            cell.run("Time.Step(1)")?;
            let (view, r) = &mut *played.borrow_mut();
            for z in [8.0, 14.0] {
                drawn(r, view, cell, z);
            }
            Ok(())
        })
        .check("the wood is drawn as at first", move |cell| {
            let (view, r) = &mut *kept.borrow_mut();
            let now = drawn(r, view, cell, 8.0);
            if r.frame_counters.lod_hidden_entities != 6 {
                return Err(format!("{:?}", r.frame_counters));
            }
            // Every event ends in the World it began in.
            match now == *first.borrow_mut().get_or_insert_with(|| now.clone()) {
                true => Ok(()),
                false => Err("another picture".to_string()),
            }
        })
        .holds();
}
