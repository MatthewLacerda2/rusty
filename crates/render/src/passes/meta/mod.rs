//! Unity's Meta pass: what each surface shader draws of a baked mesh's albedo and emission, by
//! triangle, for `lighting::lightmap`'s rays to read. The clock stands at 0 and each surface is
//! seen head-on.

mod cells;
#[cfg(test)]
mod custom_gpu_tests;
#[cfg(test)]
mod faults_gpu_tests;
#[cfg(test)]
mod gpu_tests;
mod pipeline;
#[cfg(test)]
mod places_gpu_tests;
#[cfg(test)]
mod projection_gpu_tests;

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::draw::map_slots::{material_maps, material_texture_paths};
use crate::draw::materials::material_group;
use crate::draw::uniforms::material_data;
use crate::gpu::material_cache::MATERIAL_TEXTURES;
use crate::gpu::ops::{CountedEncoder as _, CountedQueue as _};
use crate::ibl::cubemap_capture::decode_half_texels;
use crate::readback::read_texture_bytes;
use crate::render_texture::is_render_texture;
use crate::{GpuTexture, Renderer};
use cells::{pages, Page, PAGE};
use pipeline::{storage, targets, vertex_buffer, Fixed, Look};
use rusty_components::MaterialAsset;
use rusty_lighting::lightmap::{Drawn, Sheet};
use rusty_scene::Scene;

impl Renderer {
    /// Each sheet's samples in `lightmap::Paint`'s order, zero where its shader discards. A
    /// shader that is missing or broken draws as the standard one, as in a frame.
    pub fn draw_meta(&mut self, scene: &Scene, sheets: &[Sheet]) -> Vec<Vec<Drawn>> {
        let fixed = Fixed::new(self);
        let mut looks = BTreeMap::new();
        let mut groups = Vec::with_capacity(sheets.len());
        for sheet in sheets {
            let entry = scene.material_entry_at(sheet.entity, sheet.slot);
            let material = entry.map(|(_, m)| m);
            let shader = material.and_then(|m| m.shader.clone());
            let look = (looks.entry(shader.clone()))
                .or_insert_with(|| Look::of(self, &fixed, shader.as_deref()));
            groups.push((shader, self.meta_groups(&fixed, look, material)));
        }
        let mut out: Vec<Vec<Drawn>> = (sheets.iter())
            .map(|s| vec![Drawn::default(); s.sample_count()])
            .collect();
        let [albedo, emission] = targets(&self.device);
        for page in pages(sheets) {
            self.draw_page(&page, &fixed, [&albedo, &emission], |i, pass| {
                let (shader, [material, draw]) = &groups[i];
                pass.set_pipeline(&looks[shader].pipeline);
                pass.set_bind_group(crate::gpu::groups::MATERIAL, material, &[]);
                pass.set_bind_group(crate::gpu::groups::DRAW, draw, &[]);
            });
            let [albedo, emission] = [&albedo, &emission].map(|t| {
                let bytes = read_texture_bytes(&self.device, &self.queue, t, (PAGE, PAGE), 8);
                decode_half_texels(&bytes)
            });
            page.each_sample(|(sheet, sample), texel| {
                out[sheet][sample] = [albedo[texel], emission[texel]];
            });
        }
        out
    }

    fn meta_groups(
        &mut self,
        fixed: &Fixed,
        look: &Look,
        material: Option<&MaterialAsset>,
    ) -> [wgpu::BindGroup; 2] {
        for (map, kind) in material_maps(material) {
            self.load_texture_as(&map, kind);
        }
        let values = material.map(|m| look.params.pack(&m.shader_params));
        let params = values.unwrap_or_default();
        let params = fixed.uniform(&self.device, bytemuck::cast_slice(&params));
        let maps = self.meta_maps(material);
        let maps = maps.each_ref().map(|m| m.as_ref());
        let record = self.with_map_channels(material_data(true, material), material);
        let record = storage(&self.device, bytemuck::bytes_of(&record));
        [
            material_group(&self.device, &self.material_layout, maps, &params),
            fixed.draw_group(&self.device, &record),
        ]
    }

    /// White where a map is named and has no picture to read, as `lightmap::gather` counts one: a
    /// missing file, and a camera's feed, which only a frame draws. A map never set is what a
    /// frame binds.
    fn meta_maps(&self, material: Option<&MaterialAsset>) -> [Rc<GpuTexture>; MATERIAL_TEXTURES] {
        let mut paths = material_texture_paths(material);
        let named = paths.each_ref().map(Option::is_some);
        for path in &mut paths {
            path.take_if(|p| is_render_texture(p.as_str()));
        }
        let mut maps = self.group_maps(&paths);
        for (map, named) in maps.iter_mut().zip(named) {
            if named && Rc::ptr_eq(map, &self.default_texture) {
                *map = Rc::clone(&self.white_texture);
            }
        }
        maps
    }

    fn draw_page(
        &self,
        page: &Page,
        fixed: &Fixed,
        targets: [&wgpu::Texture; 2],
        bind: impl Fn(usize, &mut wgpu::RenderPass<'_>),
    ) {
        let vertices = vertex_buffer(&self.device, &page.vertices);
        let views = targets.map(|t| t.create_view(&Default::default()));
        let attachments = views.each_ref().map(|view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Bake Meta Pass"),
                color_attachments: &attachments,
                ..Default::default()
            });
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.set_bind_group(crate::gpu::groups::GLOBAL, &fixed.camera, &[]);
            for (sheet, range) in &page.draws {
                bind(*sheet, &mut pass);
                pass.draw(range.clone(), 0..1);
            }
        }
        self.queue.counted_submit(std::iter::once(encoder.finish()));
    }
}
