pub(crate) mod gpu;
mod silhouette;

use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use glam::{Vec2, Vec4};

use crate::render_texture::is_render_texture;
use crate::ui::custom::shaded::UiShade;
use crate::ui::geometry::UnitVertex;
use crate::ui::mesh::{close_batch, drawn_triangles, unit_vertex};
use crate::ui::mesh::{CanvasMesh, Frame, UiClip, UiSource};
use crate::ui::vertex::{Fill, MODE_GLOW, MODE_HARD_SHADOW, MODE_SOFT_SHADOW};
use rusty_components::ImageComponent;
use rusty_ui::UiRect;

const MAX_SIDE: u32 = 2048;
const MAX_LEVELS: u32 = 3;
const MAX_TAPS: u32 = 16;
/// The blur's tail runs this many reaches out.
const TAIL: f32 = 1.5;

/// What a kept blur is made from: Images with equal ones share it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Silhouette {
    digest: u64,
    texture: Option<String>,
    size: (u32, u32),
    levels: u32,
    taps: u32,
    /// Position in the blur's NDC and uv, as bits.
    corners: Vec<[u32; 4]>,
}

impl Hash for Silhouette {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.digest.hash(state);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Plan {
    levels: u32,
    size: (u32, u32),
    /// Reference units added on every side of the rect.
    margin: f32,
    /// Per reference unit.
    texels: f32,
}

/// `levels` halvings spread an edge about `2 << levels` texels, so the texels are sized to
/// make that `reach` reference units.
fn plan(size: Vec2, reach: f32) -> Option<Plan> {
    if !(size.is_finite() && size.min_element() > 0.0 && reach.is_finite()) {
        return None;
    }
    let reach = reach.max(1.0);
    let levels = ((reach * 0.5).log2() as u32).clamp(1, MAX_LEVELS);
    let spread = (2 << levels) as f32;
    let room = MAX_SIDE as f32 - 2.0 * TAIL * spread;
    let texels = (spread / reach).min(room / size.max_element());
    let margin = TAIL * spread / texels;
    let side = |s: f32| (((s + 2.0 * margin) * texels).ceil() as u32).next_multiple_of(1 << levels);
    let size = (side(size.x).min(MAX_SIDE), side(size.y).min(MAX_SIDE));
    Some(Plan {
        levels,
        size,
        margin,
        texels,
    })
}

/// A side: enough that one falls in any part a unit thick, or as thin as the whole picture.
fn taps(tris: &[UnitVertex], size: Vec2, texels: f32) -> u32 {
    let ends = |(lo, hi): (Vec2, Vec2), &(p, _): &UnitVertex| (lo.min(p), hi.max(p));
    let (lo, hi) = tris.iter().fold((Vec2::MAX, Vec2::MIN), ends);
    let thinnest = ((hi - lo) * size).min_element().clamp(1e-3, 1.0);
    let wanted = (1.5 / (texels * thinnest)).ceil() as u32;
    wanted.clamp(1, MAX_TAPS).next_power_of_two()
}

fn silhouette(
    tris: &[UnitVertex],
    texture: Option<String>,
    size: Vec2,
    plan: &Plan,
) -> Rc<Silhouette> {
    let grown = size + 2.0 * plan.margin;
    let corner = |&(p, uv): &UnitVertex| {
        let ndc = (p * size + plan.margin) / grown * 2.0 - 1.0;
        [ndc.x, ndc.y, uv.x, 1.0 - uv.y].map(f32::to_bits)
    };
    let corners: Vec<_> = tris.iter().map(corner).collect();
    let mut hasher = DefaultHasher::new();
    (&texture, plan.size, plan.levels, &corners).hash(&mut hasher);
    Rc::new(Silhouette {
        digest: hasher.finish(),
        texture,
        size: plan.size,
        levels: plan.levels,
        taps: taps(tris, size, plan.texels),
        corners,
    })
}

pub(in crate::ui) fn push_effects(
    mesh: &mut CanvasMesh,
    frame: &Frame,
    rect: &UiRect,
    image: &ImageComponent,
    (tint, clip, shade): (Vec4, UiClip, &Option<UiShade>),
) {
    let (shadow, glow) = (image.shadow, image.glow);
    if !shadow.is_on() && !glow.is_on() {
        return;
    }
    let size = rect.rect.1;
    let tris = drawn_triangles(frame, image, size);
    if tris.is_empty() {
        return;
    }
    // A live texture counts as opaque: nothing is blurred again as it plays.
    let still = image.shown_texture().map(|t| t.as_str());
    let still = still.filter(|t| !is_render_texture(t)).map(str::to_owned);
    let mut push = |verts: &[UnitVertex], source, color: Vec4, offset: Vec2, mode| {
        let start = mesh.vertices.len() as u32;
        let (fill, by) = (Fill::new(None, color * tint), offset / size);
        let place = |&(p, uv): &UnitVertex| unit_vertex(frame, rect, &fill, (p + by, uv), mode);
        mesh.vertices.extend(verts.iter().map(place));
        close_batch(mesh, (source, image.blend, shade), clip, start);
    };
    let soft = |reach: f32| {
        let plan = plan(size, reach)?;
        let outline = silhouette(&tris, still.clone(), size, &plan);
        Some((grown_quad(plan.margin / size), UiSource::Outline(outline)))
    };
    if shadow.is_on() && shadow.blur > 0.0 {
        if let Some((quad, source)) = soft(shadow.blur) {
            push(&quad, source, shadow.color, shadow.offset, MODE_SOFT_SHADOW);
        }
    } else if shadow.is_on() {
        let source = still.clone().map_or(UiSource::Solid, UiSource::Texture);
        push(&tris, source, shadow.color, shadow.offset, MODE_HARD_SHADOW);
    }
    if let Some((quad, source)) = glow.is_on().then(|| soft(glow.size)).flatten() {
        let color = (glow.color.truncate() * glow.intensity).extend(glow.color.w);
        push(&quad, source, color, Vec2::ZERO, MODE_GLOW);
    }
}

fn grown_quad(by: Vec2) -> [UnitVertex; 6] {
    let corner = |x: f32, y: f32| {
        let uv = Vec2::new(x, y);
        (uv * (1.0 + 2.0 * by) - by, uv)
    };
    let [bl, tl, tr, br] = [
        corner(0.0, 0.0),
        corner(0.0, 1.0),
        corner(1.0, 1.0),
        corner(1.0, 0.0),
    ];
    [bl, tl, tr, bl, tr, br]
}

#[cfg(test)]
mod gpu_fixture;
#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod kept_gpu_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod thin_and_glass_tests;
