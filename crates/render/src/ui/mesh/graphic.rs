use glam::{Vec2, Vec4};

use super::{close_batch, to_ndc, visible_clip, CanvasMesh, Frame, Inherited, UiSource};
use crate::ui::custom::shaded::shade;
use crate::ui::effects::outline::push_effects;
use crate::ui::geometry::{image_triangles, UnitVertex};
use crate::ui::shape::push_shape_body;
use crate::ui::vertex::{Fill, UiVertex, MODE_IMAGE};
use rusty_components::ImageComponent;
use rusty_ui::UiRect;

pub(super) fn push_image(
    mesh: &mut CanvasMesh,
    frame: &Frame,
    id: u32,
    rect: &UiRect,
    state: Inherited,
) {
    let Some(image) = frame.world.image(id) else {
        return;
    };
    let tint = image.state_tint * Vec4::new(1.0, 1.0, 1.0, state.alpha);
    let flat = image.gradient.is_none().then_some(image.color);
    let fill = Fill::new(image.gradient.as_ref(), flat.unwrap_or(Vec4::ONE) * tint);
    let shade = shade(&image.shader, rect, frame.screen);
    if let Some(clip) = visible_clip(state, state.alpha, frame.screen) {
        push_effects(mesh, frame, rect, &image, (tint, clip, &shade));
    }
    let Some(clip) = visible_clip(state, fill.max_alpha(), frame.screen) else {
        return;
    };
    let start = mesh.vertices.len() as u32;
    let source = push_image_tris(mesh, frame, rect, &image, fill);
    close_batch(mesh, (source, image.blend, &shade), clip, start);
}

fn push_image_tris(
    mesh: &mut CanvasMesh,
    frame: &Frame,
    rect: &UiRect,
    image: &ImageComponent,
    fill: Fill,
) -> UiSource {
    let tris = drawn_triangles(frame, image, rect.rect.1);
    let place = |&at: &UnitVertex| unit_vertex(frame, rect, &fill, at, MODE_IMAGE);
    mesh.vertices.extend(tris.iter().map(place));
    image
        .shown_texture()
        .map_or(UiSource::Solid, |t| UiSource::Texture(t.to_string()))
}

pub(in crate::ui) fn drawn_triangles(
    frame: &Frame,
    image: &ImageComponent,
    size: Vec2,
) -> Vec<UnitVertex> {
    let shown = image.shown_texture();
    let tex = shown.and_then(|t| (frame.tex_size)(t.as_str()));
    image_triangles(image, size, tex)
}

pub(in crate::ui) fn unit_vertex(
    frame: &Frame,
    rect: &UiRect,
    fill: &Fill,
    (p, uv): UnitVertex,
    mode: f32,
) -> UiVertex {
    let size = rect.rect.1;
    let half = size * 0.5;
    let [bl, tl, _, br] = rect.corners;
    let pos = to_ndc(bl + (br - bl) * p.x + (tl - bl) * p.y, rect, frame.screen);
    let local = ((p - 0.5) * size).extend(half.x).extend(half.y);
    let mut v = fill.vertex(pos, [uv.x, 1.0 - uv.y], local.to_array());
    v.sdf[0] = mode;
    v
}

#[derive(Clone, Copy)]
pub(in crate::ui) enum Coverage {
    /// What a Mask clips by: the graphic's texture, gradient-stop and edge alpha, with the flat
    /// colour's alpha (and the group's) dropped.
    Shape,
    Flat(f32),
}

pub(in crate::ui) fn push_graphic(
    mesh: &mut CanvasMesh,
    frame: &Frame,
    id: u32,
    rect: &UiRect,
    coverage: Coverage,
) -> UiSource {
    let paint = |gradient| match coverage {
        Coverage::Shape => Fill::new(gradient, Vec4::ONE),
        Coverage::Flat(a) => Fill::new(None, Vec4::new(1.0, 1.0, 1.0, a)),
    };
    if let Some(image) = frame.world.image(id) {
        let fill = paint(image.gradient.as_ref());
        return push_image_tris(mesh, frame, rect, &image, fill);
    }
    if let Some(shape) = frame.world.shape(id) {
        push_shape_body(mesh, frame, rect, &shape, paint(shape.gradient.as_ref()));
        return UiSource::Solid;
    }
    let fill = paint(None);
    push_image_tris(mesh, frame, rect, &ImageComponent::default(), fill)
}
