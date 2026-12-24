use std::collections::VecDeque;
use std::io::Cursor;

use glam::{Vec2, Vec3};

use rusty_components::Projection;
use rusty_core::color::{gamma_to_linear, linear_to_srgb};
use rusty_scene::{Camera, ClearFlags};

use super::card::axes;
use super::{COLUMNS, ROWS};

/// Pixels a side.
const MAX_SHOT: f32 = 2048.0;
/// Pixels a texel.
const SAMPLES: f32 = 2.0;

/// The upright cylinder about the origin that holds the object, in metres, and the empty margin
/// that keeps a cell's mips off its neighbours'.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    pub radius: f32,
    pub bottom: f32,
    pub top: f32,
}

fn cell(edge: u32) -> (u32, u32) {
    (edge / COLUMNS, edge / ROWS)
}

impl Frame {
    pub(super) fn around(radius: f32, bottom: f32, top: f32, edge: u32) -> Self {
        // A flat or thin object still has a picture.
        let size = (2.0 * radius).max(top - bottom);
        let radius = radius.max(size * 1e-3);
        let height = (top - bottom).max(size * 1e-3);
        let (wide, tall) = cell(edge);
        let margin = (edge / 128) as f32;
        let grown = |side: u32| side as f32 / (side as f32 - 2.0 * margin);
        let middle = (top + bottom) * 0.5;
        let half = height * 0.5 * grown(tall);
        Self {
            radius: radius * grown(wide),
            bottom: middle - half,
            top: middle + half,
        }
    }

    pub(super) fn shot_size(&self, edge: u32) -> (u32, u32) {
        let (wide, tall) = cell(edge);
        let size = Vec2::new(2.0 * self.radius, self.top - self.bottom);
        let texels = Vec2::new(wide as f32, tall as f32) / size;
        let per_metre = (texels.max_element() * SAMPLES).min(MAX_SHOT / size.max_element());
        let pixels = (size * per_metre).round().max(Vec2::ONE);
        (pixels.x as u32, pixels.y as u32)
    }

    pub(super) fn camera(&self, view: u32) -> Camera {
        let (toward, _) = axes(view);
        let middle = (self.top + self.bottom) * 0.5;
        let far = self.radius * 4.0;
        let at = toward * far * 0.5 + Vec3::Y * middle;
        let yaw = (-toward.z).atan2(-toward.x).to_degrees();
        let mut camera = Camera::new(at, yaw, 0.0);
        (camera.near, camera.far) = (far * 0.1, far);
        camera.projection = Projection::Orthographic {
            size: (self.top - self.bottom) * 0.5,
        };
        camera.clear_flags = ClearFlags::SolidColor;
        camera.background_color = [0.0; 3];
        camera
    }
}

/// RGBA8 frames, a mask in red. A normal, `n * 0.5 + 0.5`, is black only where nothing is drawn.
pub(super) struct Shot<'a> {
    pub size: (u32, u32),
    pub colour: &'a [u8],
    pub normal: &'a [u8],
    pub metallic: &'a [u8],
    pub roughness: &'a [u8],
}

fn is_drawn(normal: &[u8]) -> bool {
    normal[..3] != [0; 3]
}

pub(super) struct Atlas {
    edge: u32,
    /// sRGB, the coverage in alpha.
    pub colour: Vec<u8>,
    /// Right, down the image (as `Texture.Bake`'s and the import's tangents run), and out of it.
    pub normal: Vec<u8>,
    /// Metallic's and roughness's bytes summed, and the pixels drawn.
    masks: ([u64; 2], u64),
}

impl Atlas {
    pub(super) fn new(edge: u32) -> Self {
        let page = vec![0; (edge * edge * 4) as usize];
        Self {
            edge,
            colour: page.clone(),
            normal: page,
            masks: ([0; 2], 0),
        }
    }

    pub(super) fn covered(&self) -> bool {
        self.colour.chunks_exact(4).any(|t| t[3] >= 128)
    }

    pub(super) fn masks(&self) -> (f32, f32) {
        let ([metallic, roughness], drawn) = self.masks;
        let mean = |sum: u64| (sum as f64 / (drawn.max(1) * 255) as f64) as f32;
        (mean(metallic), mean(roughness))
    }

    pub(super) fn take(&mut self, view: u32, shot: &Shot) {
        for (i, normal) in shot.normal.chunks_exact(4).enumerate() {
            if is_drawn(normal) {
                let ([metallic, roughness], drawn) = &mut self.masks;
                *metallic += u64::from(shot.metallic[i * 4]);
                *roughness += u64::from(shot.roughness[i * 4]);
                *drawn += 1;
            }
        }
        let (wide, tall) = cell(self.edge);
        let texels = (0..tall).flat_map(|y| (0..wide).map(move |x| (x, y)));
        let mut texels: Vec<Texel> = texels
            .map(|at| Texel::averaged(shot, at, (wide, tall), axes(view)))
            .collect();
        spread(&mut texels, wide as usize);
        let corner = ((view % COLUMNS) * wide, (view / COLUMNS) * tall);
        for (i, texel) in (0..).zip(&texels) {
            let (x, y) = (corner.0 + i % wide, corner.1 + i / wide);
            let at = ((y * self.edge + x) * 4) as usize;
            let [r, g, b] = texel.colour.to_array().map(|c| byte(linear_to_srgb(c)));
            let alpha = byte(texel.coverage);
            self.colour[at..at + 4].copy_from_slice(&[r, g, b, alpha]);
            let [x, y, z] = texel.normal.to_array().map(|n| byte(n * 0.5 + 0.5));
            self.normal[at..at + 4].copy_from_slice(&[x, y, z, u8::MAX]);
        }
    }

    pub(super) fn png(&self, page: &[u8]) -> Result<Vec<u8>, String> {
        let image = image::RgbaImage::from_raw(self.edge, self.edge, page.to_vec());
        let image = image.ok_or("the page is not its edge's size")?;
        let mut bytes = Cursor::new(Vec::new());
        let png = image::ImageFormat::Png;
        image.write_to(&mut bytes, png).map_err(|e| e.to_string())?;
        Ok(bytes.into_inner())
    }
}

#[derive(Clone, Copy)]
struct Texel {
    colour: Vec3,
    normal: Vec3,
    coverage: f32,
}

impl Texel {
    fn averaged(
        shot: &Shot,
        (x, y): (u32, u32),
        (wide, tall): (u32, u32),
        (toward, right): (Vec3, Vec3),
    ) -> Self {
        let span = |at: u32, texels: u32, pixels: u32| {
            let first = (at * pixels / texels).min(pixels - 1);
            first..((at + 1) * pixels / texels).max(first + 1)
        };
        let (width, height) = shot.size;
        let (columns, rows) = (span(x, wide, width), span(y, tall, height));
        let all = columns.len() * rows.len();
        let (mut colour, mut normal, mut drawn) = (Vec3::ZERO, Vec3::ZERO, 0);
        for row in rows {
            for column in columns.clone() {
                let at = ((row * width + column) * 4) as usize;
                let read =
                    |page: &[u8]| Vec3::from([page[at], page[at + 1], page[at + 2]].map(f32::from));
                if !is_drawn(&shot.normal[at..]) {
                    continue;
                }
                let n = read(shot.normal) / 127.5 - 1.0;
                // The shader rebuilds z as positive.
                normal += Vec3::new(n.dot(right), -n.y, n.dot(toward).abs());
                colour += (read(shot.colour) / 255.0).map(gamma_to_linear);
                drawn += 1;
            }
        }
        Self {
            colour: colour / (drawn.max(1)) as f32,
            normal: normal.try_normalize().unwrap_or(Vec3::Z),
            coverage: drawn as f32 / all as f32,
        }
    }
}

/// So no filter or mip reads black.
fn spread(texels: &mut [Texel], wide: usize) {
    let mut filled: Vec<bool> = texels.iter().map(|t| t.coverage > 0.0).collect();
    let covered = (0..texels.len()).filter(|&i| filled[i]);
    let mut edge: VecDeque<usize> = covered.collect();
    while let Some(i) = edge.pop_front() {
        let (x, y) = (i % wide, i / wide);
        let beside = [
            (x > 0).then(|| i - 1),
            (x + 1 < wide).then_some(i + 1),
            (y > 0).then(|| i - wide),
            Some(i + wide).filter(|&n| n < filled.len()),
        ];
        for near in beside.into_iter().flatten() {
            if !filled[near] {
                filled[near] = true;
                (texels[near].colour, texels[near].normal) = (texels[i].colour, texels[i].normal);
                edge.push_back(near);
            }
        }
    }
}

fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}
