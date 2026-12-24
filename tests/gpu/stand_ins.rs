//! A walk through a streamed street, drawn at each place once any cross-fade is over: at each
//! box's place either the box or its stand-in is seen, never both and never neither.

use glam::Vec3;
use rusty::render::{readback, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty::scene::{Camera, Scene};

use crate::streaming::{bake, cut, City, BOXES};

const W: u32 = 160;
const H: u32 = 40;
/// Past the half second a switch cross-fades over.
const SETTLE: u32 = 40;

fn draw(r: &mut Renderer, scene: &Scene, eye: &Camera) -> (Vec<u8>, u32, u32) {
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, W, H);
    let out = view.color_target_view().unwrap();
    r.render(&mut view, scene, eye, &out, false);
    let px = readback::read_texture_rgba8(&r.device, &r.queue, view.color_target().unwrap(), W, H);
    let c = r.frame_counters;
    (px, c.stand_ins, c.visible_entities)
}

fn at(px: &[u8], eye: &Camera, p: Vec3) -> [i32; 3] {
    let ndc = eye
        .build_view_projection(W as f32 / H as f32)
        .project_point3(p);
    let x = ((ndc.x * 0.5 + 0.5) * W as f32) as u32;
    let y = ((0.5 - ndc.y * 0.5) * H as f32) as u32;
    let i = ((y * W + x) * 4) as usize;
    [0, 1, 2].map(|c| i32::from(px[i + c]))
}

#[test]
fn a_walk_in_and_out_draws_each_piece_or_its_stand_in_at_every_place() {
    let Some(mut r) = rusty::render::test_gpu::headless_or_skip(W, H) else {
        return;
    };
    let dir = crate::temp::dir().join("stand_ins_drawn");
    cut(&dir);
    bake(&dir);
    let mut city = City::closed(&dir, "stand_ins_drawn");
    city.start();
    city.with(|s| s.skybox_path = String::new());
    // Before the street's middle: every box in view, and not the deck above.
    let eye = Camera::new(Vec3::new(25.0, 0.0, 30.0), -90.0, 0.0);
    let path = (-15..=65).step_by(2).chain((-15..65).rev().step_by(2));
    let (mut most, mut least) = (0, u32::MAX);
    for x in path {
        city.walk_to(Vec3::new(x as f32, 0.0, 5.0));
        city.step(SETTLE);
        let (px, stand_ins, entities) = city.with(|s| draw(&mut r, s, &eye));
        assert_eq!(stand_ins + entities, BOXES.len() as u32, "at {x}");
        (most, least) = (most.max(stand_ins), least.min(stand_ins));
        for (i, x) in BOXES.into_iter().enumerate() {
            let [red, green, blue] = at(&px, &eye, Vec3::new(x, 0.0, 5.5));
            let boxed = city.has(&format!("Box{i}"));
            // A box is grey; tone mapping washes the glow out a little.
            let glows = green > red.max(blue) + 60;
            assert_eq!(glows, !boxed, "Box{i}: {:?}", [red, green, blue]);
        }
    }
    assert_eq!(most, BOXES.len() as u32);
    assert!(least < most - 1, "{least}");
}
