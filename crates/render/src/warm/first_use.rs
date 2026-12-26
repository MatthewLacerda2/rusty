use rusty_asset::MapRef;
use rusty_components::MaterialAsset;

use crate::draw::map_slots::material_texture_paths;
use crate::gpu::pipelines::surface::{Compiling, STANDARD};
use crate::render_texture::is_render_texture;
use crate::Renderer;
use rusty_scene::serialize::SceneData;

use super::plan::Item;

impl Renderer {
    /// Whether `item` is made, or left to its first draw: a shader may still compile.
    pub(super) fn first_use(
        &mut self,
        data: &SceneData,
        item: &Item,
        compiling: Option<&mut Compiling>,
    ) -> bool {
        match item {
            Item::Shader(name) => {
                return compiling.is_none_or(|c| self.surface_shaders.install_ahead(c, name))
            }
            Item::Material(name) => self.warm_material(&data.materials[name]),
            Item::RenderTexture(path, size) => self.spare_render_texture(path, *size),
            Item::UiTexture(map) => self.warm_ui_texture(map),
            Item::ShadowMaps(casting) => self.warm_shadow_maps(*casting),
            Item::Records { objects, materials } => self.warm_records(*objects, *materials),
            Item::Mesh(_)
            | Item::Texture(..)
            | Item::Lightmaps
            | Item::RayMesh(_)
            | Item::RayShape(_) => {
                unreachable!("an asset, uploaded by `make`")
            }
        }
        true
    }

    /// Its bind group, which every scene's material of the same maps shares. One with shader
    /// params binds a buffer of its own scene's, and a render texture's is not yet known: both
    /// are left to their first draw.
    fn warm_material(&mut self, asset: &MaterialAsset) {
        let shader = asset.shader.as_deref();
        if shader.is_some_and(|s| !self.surface_shaders.is_built(s)) {
            return;
        }
        let pipeline = shader.map_or(STANDARD, |s| {
            self.surface_shaders.pipeline_id(&self.device, Some(s))
        });
        let maps = material_texture_paths(Some(asset));
        let live = maps.iter().flatten().any(|m| is_render_texture(m.as_str()));
        if live || self.surface_shaders.params(pipeline).is_some() {
            return;
        }
        self.group_index(maps, None);
    }

    fn warm_ui_texture(&mut self, map: &MapRef) {
        let texture = self.load_texture(map);
        (self.ui_renderer).bind_texture(&self.device, map.as_str(), texture);
    }

    pub(super) fn warm_records(&mut self, objects: u32, materials: u32) {
        let tables = (
            &mut self.retained.objects,
            self.retained.records.table_for_sync(),
        );
        self.draw_buffers.make_room(
            (&self.device, &self.queue),
            &self.entity_bones_layout,
            tables,
            (objects, materials),
        );
    }
}
