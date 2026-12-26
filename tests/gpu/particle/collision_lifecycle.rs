//! GPU depth collision on the lifecycle matrix: in every Play any event enters, a dropped
//! particle lands on the floor the view drew, whatever depth was kept before the event.

use std::cell::RefCell;
use std::rc::Rc;

use rusty::render::{readback, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty::scene::Camera;

use super::scene::{is_red, white_sprite};
use crate::lifecycle::{self, Matrix};

const RES: u32 = 64;

const DROP: &str = "\
local floor = Scene.CreateEntity('Floor', 'Box')
Transform.SetPosition(floor, 0, -0.5, 0)
Transform.SetLocalScale(floor, 8, 1, 8)
local drop = Scene.CreateEntity('Drop')
Transform.SetPosition(drop, 0, 2, 0)
Scene.AddComponent(drop, 'Particles')
Component.Set(drop, 'Particles', { simulation = 'Gpu', collision = 'Bounce', bounciness = 0.3,
    rate = 0, speed = { min = 3, max = 3 }, direction = { 0, -1, 0 }, spread = 0,
    gravity = { 0, -9.8, 0 }, size = { min = 0.9, max = 0.9 }, lifetime = { min = 9, max = 9 },
    color = { min = { 1, 0.05, 0.05, 1 }, max = { 1, 0.05, 0.05, 1 } },
    depth_collision = { thickness = 0.4 } })";

fn setup(cell: &mut lifecycle::Cell) {
    cell.run(DROP).expect("the drop");
    let sprite = white_sprite();
    let set = format!("Particles.SetTexture(Scene.FindEntityByName('Drop'), {sprite:?})");
    cell.run(&set).expect("a solid sprite");
}

fn draw(r: &mut Renderer, view: &mut RenderView, cell: &lifecycle::Cell) -> usize {
    let scene = cell.scene().borrow();
    let eye = Camera::new(glam::Vec3::new(0.0, 3.0, 6.0), -90.0, -20.0);
    let out = view.color_target_view().expect("a target");
    r.render(view, &scene, &eye, &out, false);
    let target = view.color_target().expect("a target");
    let px = readback::read_texture_rgba8(&r.device, &r.queue, target, RES, RES);
    px.chunks_exact(4)
        .filter(|p| is_red([p[0], p[1], p[2]]))
        .count()
}

#[test]
fn a_gpu_drop_lands_in_every_play_of_every_lifecycle_event() {
    let Some(r) = rusty::render::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let kept = Rc::new(RefCell::new((view, r)));
    Matrix::new(setup)
        .during_play(move |cell| {
            let (view, r) = &mut *kept.borrow_mut();
            cell.run("Time.Step(1)")?;
            draw(r, view, cell);
            cell.run("Particles.Emit(Scene.FindEntityByName('Drop'), 1)")?;
            let mut red = 0;
            for _ in 0..60 {
                cell.run("Time.Step(1)")?;
                red = draw(r, view, cell);
            }
            // Fallen through, it is under the floor and nothing red is drawn.
            match red > 0 {
                true => Ok(()),
                false => Err("the drop fell through the floor".to_string()),
            }
        })
        .check("the thickness is held", |cell| {
            let scene = cell.scene().borrow();
            let id = scene.find_entity_by_name("Drop").ok_or("no Drop")?;
            let e = scene.world.particles(id).ok_or("no Particles")?;
            match e.depth_collision.thickness {
                0.4 => Ok(()),
                other => Err(format!("it is {other}")),
            }
        })
        .holds();
}
