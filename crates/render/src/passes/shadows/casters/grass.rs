use super::super::sweeps::depth_pass;
use super::super::ShadowRenderer;
use super::buffer::{CasterBuffer, CasterData, CasterRecords, CasterUpload};
use super::CasterFrame;
use crate::gpu::groups;
use crate::grass::GrassCaster;
use crate::{DrawUniform, InstanceData};

impl ShadowRenderer {
    /// Over the first cascade's other casters.
    pub(in crate::passes::shadows) fn draw_grass(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &CasterFrame,
    ) {
        if frame.grass.is_empty() {
            return;
        }
        self.upload_grass(frame);
        self.copied[0] = false;
        let mut pass = depth_pass(
            encoder,
            frame,
            "Shadow Grass Pass",
            &self.active_layers[0],
            false,
        );
        pass.set_bind_group(groups::GLOBAL, &self.global_bind_group, &[0]);
        for (i, field) in (0u32..).zip(frame.grass) {
            let Some(mesh) = frame.gpu_mesh(field.key.mesh) else {
                continue;
            };
            let clip = field.clip.clip;
            pass.set_pipeline(self.pipeline_for(frame.surfaces, Some(clip), field.key.facing));
            let group = &self.grass_casters.bind_group;
            pass.set_bind_group(groups::DRAW, group, &CasterBuffer::offsets(i));
            pass.set_bind_group(groups::MATERIAL, frame.materials.group(clip.material), &[]);
            pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
            pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            for cell in &field.cells {
                let indices = field.key.indices;
                pass.draw_indexed(indices.range(), 0, cell.clone());
                self.drawn.push((indices.len(), cell.len() as u32));
            }
        }
    }

    fn upload_grass(&mut self, frame: &CasterFrame) {
        let clips = frame.grass.iter().map(|field| Some(&field.clip.clip));
        let records = CasterRecords::new(clips, frame.records.table());
        let casters: Vec<CasterData> = (frame.grass.iter())
            .map(|field| {
                let mut plain = CasterData::new(field.model, 0);
                plain.lod_fade = field.lod_fade.into();
                field.clip.cutout.map_or(plain, |cut| plain.cutout(cut))
            })
            .collect();
        let draw = |(i, field): (u32, &GrassCaster)| DrawUniform {
            clumps: DrawUniform::CLUMPS,
            clump_shared: InstanceData::of(i),
            clump_thin: field.thin,
            ..DrawUniform::new(
                glam::Mat4::IDENTITY,
                0,
                records.index(Some(&field.clip.clip)),
            )
        };
        let upload = CasterUpload {
            casters: &casters,
            joints: &[],
            records: &records,
            draws: &(0u32..).zip(frame.grass).map(draw).collect::<Vec<_>>(),
            clumps: Some(frame.clumps),
        };
        let (device, layout) = (frame.device, &self.entity_layout);
        self.grass_casters
            .upload(device, frame.queue, layout, upload);
    }
}
