//! Clump by clump, on the GPU (`grass_cull.wgsl`): what is left of a camera's cells is drawn from
//! a list and args of the camera's own.

mod rows;

use super::CLUMP_BYTES;
use crate::draw::camera::CameraCtx;
use crate::gpu::draw_buffers::DRAW_GROUP_BUFFERS;
use crate::gpu::grow_buffer::GrowBuffer;
use crate::gpu::kept::Kept;
use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _, CountedQueue as _};
use crate::gpu::pipelines::{lazy_compute, LazyCompute};
use crate::gpu::shaders::ShaderRegistry;
use crate::passes::hiz::clusters::workgroups;
use crate::passes::hiz::counters::{Counter, Read, Triangles};
use crate::passes::hiz::{lap_of, Culled, ARGS, FEATURE};
use crate::timing::GpuPart;
use crate::{RenderView, Renderer};
use rows::{layout, rows, CellRow, Params};
pub(super) use rows::{FieldRow, Judged};

pub(crate) struct GrassCull {
    layout: wgpu::BindGroupLayout,
    cull: LazyCompute,
    /// Bound where the occlusion stage built no pyramid.
    no_pyramid: wgpu::TextureView,
    #[cfg(test)]
    pub(super) off: bool,
}

impl GrassCull {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let mut registry = ShaderRegistry::new(rusty_shadergen::engine_shader_dir());
        let module = registry.load(device, "grass_cull.wgsl", "Grass Cull");
        let layout = layout(device);
        let cull = lazy_compute(device, &module, ("Grass Cull", "cs_cull"), Some(&[&layout]));
        let texel = device.counted_texture(&wgpu::TextureDescriptor {
            label: Some("Grass Cull No Pyramid"),
            size: wgpu::Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        Self {
            layout,
            cull,
            no_pyramid: texel.create_view(&Default::default()),
            #[cfg(test)]
            off: false,
        }
    }

    /// Without indirect first instances the cells are drawn as they are.
    fn runs(&self, device: &wgpu::Device) -> bool {
        #[cfg(test)]
        if self.off {
            return false;
        }
        device.features().contains(FEATURE)
    }

    pub(crate) fn lazy_compute(&self) -> &LazyCompute {
        &self.cull
    }
}

type Buffers = [wgpu::Buffer; 7];

/// One camera's, kept on its view.
pub(crate) struct CameraGrass {
    params: wgpu::Buffer,
    fields: GrowBuffer,
    cells: GrowBuffer,
    steps: GrowBuffer,
    kept: GrowBuffer,
    args: GrowBuffer,
    group: Kept<(Buffers, wgpu::TextureView), wgpu::BindGroup>,
    drawn: Kept<[wgpu::Buffer; DRAW_GROUP_BUFFERS], wgpu::BindGroup>,
    pub(super) counter: Counter,
}

impl CameraGrass {
    fn new(device: &wgpu::Device) -> Self {
        use wgpu::BufferUsages as U;
        let buffer = |label, usage| GrowBuffer::new(device, label, U::STORAGE | usage);
        Self {
            params: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Grass Cull Params"),
                size: std::mem::size_of::<Params>() as u64,
                usage: U::UNIFORM | U::COPY_DST,
                mapped_at_creation: false,
            }),
            fields: buffer("Grass Cull Fields", U::empty()),
            cells: buffer("Grass Cull Cells", U::empty()),
            steps: buffer("Grass Cull Steps", U::empty()),
            kept: buffer("Grass Kept Clumps", U::COPY_SRC),
            args: buffer("Grass Indirect Args", U::INDIRECT | U::COPY_SRC),
            group: Kept::default(),
            drawn: Kept::default(),
            counter: Counter::default(),
        }
    }

    /// Named `Culled` in `draw::graph::tags`.
    pub(crate) fn culled_buffers(&self) -> [&wgpu::Buffer; 2] {
        [self.kept.buffer(), self.args.buffer()]
    }
}

impl Renderer {
    /// After the occlusion stage, whose pyramid it reads where one was built.
    pub(crate) fn cull_grass(&mut self, view: &mut RenderView, ctx: &mut CameraCtx) {
        let idx = ctx.uniform.stack[0] as usize;
        let grass = &mut ctx.solids.draws.opaque.grass;
        if grass.batches.is_empty() || !self.grass_cull.runs(&self.device) {
            if let Some(cam) = view.grass.get_mut(idx) {
                cam.counter.forget();
            }
            return;
        }
        while view.grass.len() <= idx {
            view.grass.push(CameraGrass::new(&self.device));
        }
        let cam = &mut view.grass[idx];
        cam.counter.collect(&self.device, read);
        let pyramid = view.hiz.pyramid.as_ref();
        let pyramid = pyramid.filter(|_| ctx.solids.culled.is_some());
        let (rows, clumps) = rows(grass);
        let size = pyramid.map_or((1, 1), |p| p.depth);
        let params = Params {
            view_proj: ctx.view_proj.to_cols_array(),
            planes: ctx.frustum.planes().map(|p| p.to_array()),
            eye: ctx.cam.position.to_array(),
            cells: rows.len() as u32,
            size: [size.0 as f32, size.1 as f32],
            levels: pyramid.map_or(0, |p| p.levels()),
            _pad: 0,
        };
        let pyramid = pyramid.map_or(&self.grass_cull.no_pyramid, |p| &p.view);
        self.ready_grass(cam, (&params, &grass.fields, &rows), (clumps, pyramid));
        let encoder = ctx.commands.encoder();
        self.record_grass(encoder, cam, rows.len() as u32);
        let args = (cam.args.buffer(), 0, ARGS * rows.len() as u64);
        cam.counter.copy(&self.device, encoder, &[args]);
        cam.counter.request(clumps, &mut ctx.commands);
        let drawn = cam.drawn.value().expect("made by ready_grass").clone();
        let read = cam.counter.triangles;
        grass.kept = read.map(|_| cam.counter.drawn);
        grass.culled = Some(Culled::whole(drawn, cam.args.buffer().clone(), read));
        self.lap(lap_of(GpuPart::OcclusionGrass));
    }

    fn record_grass(&self, encoder: &mut wgpu::CommandEncoder, cam: &CameraGrass, cells: u32) {
        let group = cam.group.value().expect("made by ready_grass");
        let writes = match self.gpu_timer.splits() {
            true => self.gpu_timer.part_compute_writes(GpuPart::OcclusionGrass),
            false => None,
        };
        let mut pass = encoder.counted_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Grass Cull"),
            timestamp_writes: writes,
        });
        pass.set_pipeline(self.grass_cull.cull.get());
        pass.set_bind_group(crate::gpu::ONLY_GROUP, group, &[]);
        let (x, y) = workgroups(cells);
        pass.dispatch_workgroups(x, y, 1);
    }

    fn ready_grass(
        &self,
        cam: &mut CameraGrass,
        (params, fields, rows): (&Params, &[FieldRow], &[CellRow]),
        (clumps, pyramid): (u32, &wgpu::TextureView),
    ) {
        let (device, queue) = (&self.device, &self.queue);
        queue.counted_write_buffer(&cam.params, 0, bytemuck::bytes_of(params));
        cam.fields
            .upload(device, queue, bytemuck::cast_slice(fields));
        cam.cells.upload(device, queue, bytemuck::cast_slice(rows));
        cam.steps.reserve(device, 4 * u64::from(clumps));
        cam.kept.reserve(device, CLUMP_BYTES * u64::from(clumps));
        cam.args.reserve(device, ARGS * rows.len() as u64);
        let given = self.grass.buffer();
        let grown = [&cam.fields, &cam.cells].map(GrowBuffer::buffer);
        let written = [&cam.steps, &cam.kept, &cam.args].map(GrowBuffer::buffer);
        let [fields, cells] = grown;
        let [steps, kept, args] = written;
        let buffers = [&cam.params, fields, cells, given, steps, kept, args].map(Clone::clone);
        let layout = &self.grass_cull.layout;
        cam.group.get((buffers.clone(), pyramid.clone()), || {
            let bound = (0..)
                .zip(&buffers)
                .map(|(binding, buffer)| (binding, buffer.as_entire_binding()));
            let pyramid = (7, wgpu::BindingResource::TextureView(pyramid));
            let entry = |(binding, resource)| wgpu::BindGroupEntry { binding, resource };
            device.counted_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Grass Cull"),
                layout,
                entries: &bound.chain([pyramid]).map(entry).collect::<Vec<_>>(),
            })
        });
        let draws = &self.draw_buffers;
        let kept = cam.kept.buffer();
        let key = draws.draw_group_buffers(kept).map(Clone::clone);
        let layout = &self.entity_bones_layout;
        (cam.drawn).get(key, || draws.group_with_instances(device, layout, kept));
    }
}

fn read(args: &[u32]) -> Read {
    let draws = || args.chunks_exact(ARGS as usize / 4);
    Read {
        drawn: draws().map(|a| a[1]).sum(),
        late: 0,
        triangles: Triangles {
            last: draws().map(|a| u64::from(a[0] / 3) * u64::from(a[1])).sum(),
            ..Default::default()
        },
    }
}

#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod order_gpu_tests;
