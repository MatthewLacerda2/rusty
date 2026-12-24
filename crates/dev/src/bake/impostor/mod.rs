//! stored-format: `assets/impostors/<name>.glb`, the mesh, and its atlas, `<name>_base_color.png`
//! and `<name>_normal.png`
//!
//! `Editor.BakeImpostor`: an object drawn from eight directions, shown by the `impostor` block.

mod card;
mod level;
mod look;
mod picture;
mod subject;

use std::path::Path;

use rusty_components::MaterialComponent;
use rusty_render::readback::read_texture_rgba8;
use rusty_scene::Scene;
use rusty_shadergen::recipe::{BlockSel, PassKind, ShaderRecipe};
use rusty_shadergen::{bake_recipe, engine_shader_dir, DEFAULT_OUT_DIR};

use crate::capture::{no_adapter, CaptureHost};
use picture::{Atlas, Frame, Shot};
use subject::Subject;

pub const DIR: &str = "assets/impostors";
pub const SHADER: &str = "impostor";

/// Directions around the up axis, from +Z.
const VIEWS: u32 = 8;
const COLUMNS: u32 = 4;
const ROWS: u32 = VIEWS / COLUMNS;

/// Texels a side, a power of two.
pub const MIN_ATLAS: u32 = 128;
pub const MAX_ATLAS: u32 = 4096;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImpostorSettings {
    pub atlas: u32,
    /// Where the picture takes over; `None` for the last level's threshold, or
    /// [`DEFAULT_HEIGHT`] where that is 0.
    pub height: Option<f32>,
}

pub const DEFAULT_HEIGHT: f32 = 0.1;

impl Default for ImpostorSettings {
    fn default() -> Self {
        Self {
            atlas: 1024,
            height: None,
        }
    }
}

pub fn material_name(name: &str) -> String {
    format!("{name}_impostor")
}

/// The picture's entity, a new child of `id`; `None`, and nothing changed, without an adapter.
pub fn bake_impostor(
    scene: &mut Scene,
    id: u32,
    name: &str,
    settings: &ImpostorSettings,
) -> Result<Option<u32>, String> {
    check_name(name)?;
    if scene.is_playing() {
        return Err("it edits the scene: Stop first".into());
    }
    let subject = Subject::of(scene, id)?;
    let plan = level::Plan::of(scene, id, &subject, settings.height)?;
    let Some(atlas) = drawn(&subject, settings.atlas)? else {
        return Ok(None);
    };
    let recipe = ShaderRecipe {
        pass: PassKind::Surface,
        name: SHADER.into(),
        blocks: vec![BlockSel {
            id: SHADER.into(),
            params: Default::default(),
        }],
    };
    bake_recipe(&recipe, engine_shader_dir(), DEFAULT_OUT_DIR).map_err(|e| e.to_string())?;
    let at = |file: &str| format!("{DIR}/{name}{file}");
    let [mesh, colour, normal] = [".glb", "_base_color.png", "_normal.png"].map(at);
    write(&mesh, &card::glb(name, &subject.frame(settings.atlas)))?;
    write(&colour, &atlas.png(&atlas.colour)?)?;
    write(&normal, &atlas.png(&atlas.normal)?)?;

    let key = material_name(name);
    let worn = look::material(&subject, &colour, &normal);
    scene.materials.insert(key.clone(), worn);
    let asset = rusty_asset::import_and_sync_sidecar(Path::new(&mesh))
        .map_err(|e| format!("{mesh}: {e}"))?;
    let at = glam::Vec3::ZERO;
    let label = Some("Impostor");
    let picture =
        rusty_edit::authoring::instantiate_imported(scene, &mesh, &asset, name, label, at)?;
    let imported = scene.world.material(picture).map(|m| m.materials.clone());
    let worn = MaterialComponent::new(key);
    scene.world.set_material(picture, Some(worn));
    rusty_edit::authoring::material::drop_unused(scene, &imported.unwrap_or_default());
    scene.world.set_layer(picture, scene.world.layer(id));
    scene.world.set_static(picture, scene.world.is_static(id));
    plan.apply(scene, picture)?;
    Ok(Some(picture))
}

/// A file name, a sub-object's name and a material's.
fn check_name(name: &str) -> Result<(), String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    match !name.is_empty() && name.chars().all(plain) {
        true => Ok(()),
        false => Err(format!(
            "the name {name:?} must be letters, digits, '_' and '-'"
        )),
    }
}

fn write(path: &str, bytes: &[u8]) -> Result<(), String> {
    std::fs::create_dir_all(DIR).map_err(|e| format!("{DIR}: {e}"))?;
    rusty_core::fs::write_atomic(Path::new(path), bytes).map_err(|e| format!("{path}: {e}"))?;
    rusty_core::fs::written::note_written(path);
    Ok(())
}

fn drawn(subject: &Subject, edge: u32) -> Result<Option<Atlas>, String> {
    let frame = subject.frame(edge);
    let (width, height) = frame.shot_size(edge);
    let mut host = CaptureHost::new();
    let mut atlas = Atlas::new(edge);
    for view in 0..VIEWS {
        let camera = frame.camera(view);
        let mut shoot = |scene: &Scene| -> Result<Option<Vec<u8>>, String> {
            let Some((renderer, target)) = host.frame(width, height, Default::default()) else {
                no_adapter("bake an impostor")?;
                return Ok(None);
            };
            let out = target.color_target_view().ok_or("the view has no target")?;
            renderer.render(target, scene, &camera, &out, false);
            let texture = target.color_target().ok_or("the view has no target")?;
            let (device, queue) = (&renderer.device, &renderer.queue);
            let pixels = read_texture_rgba8(device, queue, texture, width, height);
            Ok(Some(pixels))
        };
        let [colour, normal] = [shoot(&subject.colour)?, shoot(&subject.normal)?];
        let (Some(colour), Some(normal)) = (colour, normal) else {
            return Ok(None);
        };
        atlas.take(
            view,
            &Shot {
                size: (width, height),
                colour: &colour,
                normal: &normal,
            },
        );
    }
    match atlas.covered() {
        true => Ok(Some(atlas)),
        false => Err("its meshes draw nothing".into()),
    }
}

#[cfg(test)]
mod tests;
