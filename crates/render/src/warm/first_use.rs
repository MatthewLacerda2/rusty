use rusty_asset::MapRef;
use rusty_components::MaterialAsset;

use crate::draw::map_slots::material_texture_paths;
use crate::gpu::pipelines::surface::STANDARD;
use crate::render_texture::is_render_texture;
use crate::Renderer;

impl Renderer {
    /// Its bind group, which every scene's material of the same maps shares. One with shader
    /// params binds a buffer of its own scene's, and a render texture's is not yet known: both
    /// are left to their first draw.
    pub(super) fn warm_material(&mut self, asset: &MaterialAsset) {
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

    pub(super) fn warm_ui_texture(&mut self, map: &MapRef) {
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
