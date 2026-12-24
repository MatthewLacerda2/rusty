//! stored-format: `assets/impostors/<name>.glb`, the mesh, and its atlas, `<name>_base_color.png`
//! and `<name>_normal.png`
//!
//! `Editor.BakeImpostor`: an object drawn from eight directions, shown by the `impostor` block.

mod card;
mod level;
mod look;
mod picture;
pub(in crate::bake) mod subject;

use std::path::Path;

use rusty_asset::sidecar::prepare_bake;
use rusty_components::{MaterialComponent, ReceiveGi, ShadowCasting};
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

/// The picture's entity; `None`, and nothing changed, without an adapter.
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
    let plan = level::Plan::of(scene, &subject, settings.height)?;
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
    let [mesh, colour, normal] = files(name, settings.atlas)?;
    write(&mesh, &card::glb(name, &subject.frame(settings.atlas)))?;
    write(&colour, &atlas.png(&atlas.colour)?)?;
    write(&normal, &atlas.png(&atlas.normal)?)?;

    let key = material_name(name);
    let earlier = scene.materials.get(&key);
    let worn = look::material(&subject, atlas.masks(), [&colour, &normal], earlier);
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
    dress(scene, &subject, picture);
    plan.apply(scene, picture)?;
    Ok(Some(picture))
}

fn dress(scene: &mut Scene, subject: &Subject, picture: u32) {
    let world = &mut scene.world;
    let still = subject.drawn.iter().all(|&id| world.is_static(id));
    world.set_static(picture, still);
    world.set_layer(picture, world.layer(subject.drawn[0]));
    if let Some(mut mesh) = world.mesh_mut(picture) {
        // Inside the object a lightmap is dark; this keeps it out of `for_lightmaps` too.
        mesh.receive_gi = ReceiveGi::LightProbes;
        if !subject.casts {
            mesh.cast_shadows = ShadowCasting::Off;
        }
    }
}

/// The mesh's path and the atlas's two, imported at `edge`.
fn files(name: &str, edge: u32) -> Result<[String; 3], String> {
    let at = |file: &str| format!("{DIR}/{name}{file}");
    let [mesh, colour, normal] = [".glb", "_base_color.png", "_normal.png"].map(at);
    std::fs::create_dir_all(DIR).map_err(|e| format!("{DIR}: {e}"))?;
    let atlas = [colour.as_str(), &normal];
    prepare_bake("Editor.BakeImpostor", (edge, edge), atlas)?;
    Ok([mesh, colour, normal])
}

pub(super) fn check_name(name: &str) -> Result<(), String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    match !name.is_empty() && name.chars().all(plain) {
        true => Ok(()),
        false => Err(format!(
            "the name {name:?} must be letters, digits, '_' and '-'"
        )),
    }
}

pub(super) fn write(path: &str, bytes: &[u8]) -> Result<(), String> {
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
        let mut channels = Vec::new();
        for channel in [
            &subject.colour,
            &subject.normal,
            &subject.metallic,
            &subject.roughness,
        ] {
            match shoot(channel)? {
                Some(pixels) => channels.push(pixels),
                None => return Ok(None),
            }
        }
        atlas.take(
            view,
            &Shot {
                size: (width, height),
                colour: &channels[0],
                normal: &channels[1],
                metallic: &channels[2],
                roughness: &channels[3],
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
