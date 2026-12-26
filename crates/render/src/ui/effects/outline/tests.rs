use glam::{Vec2, Vec4};

use super::{plan, MAX_SIDE};
use crate::ui::effects::gpu_fixture::{canvas, element, SIZE};
use crate::ui::mesh::{build_canvas_meshes, CanvasMesh, UiSource};
use crate::ui::vertex::{MODE_GLOW, MODE_HARD_SHADOW, MODE_IMAGE, MODE_SOFT_SHADOW};
use rusty_components::{ImageComponent, ShapeGlow, ShapeShadow};
use rusty_ui::{UiLayout, UiView};

fn glow(size: f32) -> ShapeGlow {
    ShapeGlow {
        size,
        intensity: 2.0,
        color: Vec4::new(0.0, 1.0, 0.0, 0.5),
    }
}

fn shadow(blur: f32) -> ShapeShadow {
    ShapeShadow {
        offset: Vec2::new(8.0, -4.0),
        blur,
        color: Vec4::new(0.0, 0.0, 0.0, 1.0),
    }
}

fn mesh(images: &[ImageComponent]) -> CanvasMesh {
    let (mut scene, root) = canvas();
    for (i, image) in images.iter().enumerate() {
        let id = element(&mut scene, root, [i as f32 * 20.0, 10.0, 16.0, 16.0]);
        scene.world.set_image(id, Some(image.clone()));
    }
    let screen = Vec2::splat(SIZE as f32);
    let layout = UiLayout::compute_in(&scene.world, &UiView::screen(screen, Default::default()));
    let size = |_: &str| Some(Vec2::splat(4.0));
    build_canvas_meshes(
        &scene.world,
        &layout,
        screen,
        &size,
        &mut Default::default(),
    )
    .remove(0)
}

fn image(texture: &str) -> ImageComponent {
    ImageComponent {
        texture: Some(texture.into()),
        ..Default::default()
    }
}

#[test]
fn an_effect_that_is_off_leaves_the_mesh_as_it_was() {
    let clear = ShapeGlow {
        color: Vec4::ZERO,
        ..glow(8.0)
    };
    let off = ImageComponent {
        glow: clear,
        ..image("a.png")
    };
    let none = ImageComponent {
        glow: glow(0.0),
        ..image("a.png")
    };
    let plain = mesh(&[image("a.png")]);
    assert_eq!(mesh(&[off]), plain, "alpha 0");
    assert_eq!(mesh(&[none]), plain, "size 0");
}

#[test]
fn the_shadow_then_the_glow_draw_under_the_picture() {
    let lit = ImageComponent {
        shadow: shadow(4.0),
        glow: glow(8.0),
        ..image("a.png")
    };
    let m = mesh(std::slice::from_ref(&lit));
    let modes: Vec<f32> = m.vertices.iter().step_by(6).map(|v| v.sdf[0]).collect();
    assert_eq!(modes, [MODE_SOFT_SHADOW, MODE_GLOW, MODE_IMAGE]);
    assert_eq!(m.vertices[6].color, [0.0, 2.0, 0.0, 0.5], "intensity");
    let left = |i: usize| m.vertices[i].pos[0];
    assert!(left(6) < left(12), "the glow's quad reaches past the rect");

    let hard = ImageComponent {
        shadow: shadow(0.0),
        ..image("a.png")
    };
    let m = mesh(&[hard]);
    assert_eq!(m.vertices[0].sdf[0], MODE_HARD_SHADOW);
    assert_eq!(m.batches[0].source, UiSource::Texture("a.png".into()));
    let moved = m.vertices[0].pos[0] - m.vertices[6].pos[0];
    assert!((moved - 0.25).abs() < 1e-6, "8 of 64 units: {moved}");

    let unseen = ImageComponent {
        color: Vec4::ZERO,
        ..lit
    };
    assert_eq!(mesh(&[unseen]).vertices.len(), 12, "a clear picture's glow");
}

#[test]
fn equal_pictures_share_an_outline_and_a_live_texture_is_its_rectangle() {
    let lit = |t: &str, size: f32| ImageComponent {
        glow: glow(size),
        ..image(t)
    };
    let outlines = |images: &[ImageComponent]| -> Vec<UiSource> {
        let batches = mesh(images).batches.into_iter().map(|b| b.source);
        batches
            .filter(|s| matches!(s, UiSource::Outline(_)))
            .collect()
    };
    let o = outlines(&[lit("a.png", 8.0), lit("a.png", 8.0), lit("b.png", 8.0)]);
    assert_eq!(o[0], o[1], "wherever each stands");
    assert_ne!(o[0], o[2], "another picture");
    assert_ne!(outlines(&[lit("a.png", 9.0)])[0], o[0], "another size");
    let bare = ImageComponent {
        texture: None,
        ..lit("", 8.0)
    };
    let live = outlines(&[lit("rt:map", 8.0), bare]);
    assert_eq!(live[0], live[1]);
}

#[test]
fn a_plan_spreads_its_reach_within_the_largest_side() {
    for (size, reach) in [(1.0, 0.01), (64.0, 1.0), (64.0, 9.0), (3840.0, 1.0)] {
        let size = Vec2::new(size, size * 0.5);
        let p = plan(size, reach).expect("a plan");
        let texels = p.size.0 as f32 / (size.x + 2.0 * p.margin);
        assert!(p.size.0.max(p.size.1) <= MAX_SIDE, "{p:?}");
        assert!((1..=3).contains(&p.levels), "{p:?}");
        assert!(p.margin >= 1.5 * reach.min(size.x), "{p:?}: its tail fits");
        assert_eq!(p.size.0 % (1 << p.levels), 0, "{p:?}: halves evenly");
        assert!(texels * p.margin >= 5.0, "{p:?}: the tail in texels");
    }
    assert_eq!(plan(Vec2::ZERO, 8.0), None, "an empty rect");
    assert_eq!(plan(Vec2::splat(f32::NAN), 8.0), None);
    assert_eq!(plan(Vec2::ONE, f32::INFINITY), None);
}
