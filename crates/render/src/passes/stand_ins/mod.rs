//! A streamed world's stand-ins: one retained object each, resident until the world closes and
//! drawn while its piece is not in the World (`scene::streaming`'s `stand_ins_shown`) or `fade`s.

mod draw;
mod fade;
mod kept;
mod object;
mod read;

use std::sync::Arc;

use crate::gpu::groups;
use crate::gpu::layout_entries::{sampler_entry, texture_entry};
use crate::gpu::ops::{CountedDevice as _, CountedQueue as _};
use crate::gpu::pipelines::LazyPipeline;
use crate::gpu::shaders::ShaderRegistry;
use crate::Renderer;
use object::StandInObject;
use read::Reads;
use rusty_scene::streaming::{StandInFile, Streaming};
use rusty_scene::{Scene, SceneId};

/// A frame, so a world of hundreds never stalls: about 1.5 MB at the default edge.
const INSTALLS_PER_FRAME: usize = 8;

struct World {
    scene: SceneId,
    files: Arc<[StandInFile]>,
    /// By place in `files`: `None` until read, and for one refused.
    objects: Vec<Option<StandInObject>>,
    shown: Vec<bool>,
    reads: Reads,
    /// By place in `files`.
    pieces: Vec<fade::Piece>,
    seen: Option<fade::Seen>,
}

pub(crate) struct StandIns {
    pipelines: draw::Pipelines,
    layout: wgpu::BindGroupLayout,
    /// The emission of a piece that glows nowhere: never written, so zero.
    dark: wgpu::TextureView,
    /// The floating origin's, for every stand-in.
    shift_buffer: wgpu::Buffer,
    shift: glam::Vec3,
    in_line: bool,
    world: Option<World>,
}

impl StandIns {
    pub(crate) fn new(
        device: &wgpu::Device,
        registry: &mut ShaderRegistry,
        [global, scene]: [&wgpu::BindGroupLayout; 2],
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Stand-in Atlas Layout"),
            entries: &[
                texture_entry(0, wgpu::TextureViewDimension::D2),
                texture_entry(1, wgpu::TextureViewDimension::D2),
                sampler_entry(2),
            ],
        });
        // The solid path's indices, with no per-draw group.
        let mut bound = [None; groups::COUNT - 1];
        bound[groups::GLOBAL as usize] = Some(global);
        bound[groups::SCENE as usize] = Some(scene);
        bound[groups::MATERIAL as usize] = Some(&layout);
        let bound = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Stand-in Pipeline Layout"),
            bind_group_layouts: &bound,
            immediate_size: 0,
        });
        let depth_bound = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Stand-in Depth Pipeline Layout"),
            bind_group_layouts: &[Some(global)],
            immediate_size: 0,
        });
        let shader = registry.load(device, "stand_in.wgsl", "Stand-in Shader");
        let pipelines = draw::Pipelines::new(device, &shader, [&bound, &depth_bound]);
        let dark = device.counted_texture(&wgpu::TextureDescriptor {
            label: Some("Stand-in No Emission"),
            size: wgpu::Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        // Zeroed, as the unshifted origin is.
        let shift_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Stand-in Shift"),
            size: 12,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipelines,
            layout,
            dark: dark.create_view(&Default::default()),
            shift_buffer,
            shift: glam::Vec3::ZERO,
            in_line: false,
            world: None,
        }
    }

    pub(crate) fn read_in_line(&mut self, in_line: bool) {
        self.in_line = in_line;
    }

    pub(crate) fn lazy_pipelines(&self) -> impl Iterator<Item = &LazyPipeline> {
        self.pipelines.all()
    }

    fn objects(&self) -> impl Iterator<Item = &StandInObject> {
        self.world.iter().flat_map(|w| w.objects.iter().flatten())
    }

    pub(crate) fn textures(&self) -> impl Iterator<Item = &wgpu::Texture> {
        self.objects().flat_map(|o| o.textures.iter())
    }

    pub(crate) fn mesh_bytes(&self) -> u64 {
        self.objects().map(StandInObject::mesh_bytes).sum()
    }
}

impl Renderer {
    pub(crate) fn follow_stand_ins(&mut self, scene: &Scene, capture: bool) {
        let held = self.stand_ins.world.as_ref();
        // A preview scene drawn inside the frame changes nothing here.
        if self.is_aside() && held.is_none_or(|w| w.scene != scene.id()) {
            return;
        }
        let files = scene.loads.streaming.stand_ins();
        let files = files.filter(|files| !files.is_empty());
        let same = held
            .zip(files)
            .is_some_and(|(w, files)| w.scene == scene.id() && Arc::ptr_eq(&w.files, files));
        if !same {
            let in_line = self.stand_ins.in_line;
            let mut freed = Vec::new();
            if let Some(old) = &mut self.stand_ins.world {
                old.ghosts_into(&mut freed);
            }
            self.release_ghosts(freed);
            self.stand_ins.world = files.map(|files| World {
                scene: scene.id(),
                files: Arc::clone(files),
                objects: files.iter().map(|_| None).collect(),
                shown: Vec::new(),
                reads: Reads::start(files, in_line),
                pieces: files.iter().map(|_| Default::default()).collect(),
                seen: None,
            });
        }
        self.install_stand_ins();
        if self.stand_ins.world.is_none() {
            return;
        }
        let shown = Streaming::stand_ins_shown(scene);
        let shift = -scene.loaded.origin.offset_f32();
        if !capture {
            self.fade_stand_ins(scene, &shown, shift);
        }
        (self.stand_ins).relight_ghosts(&self.lightmaps, &mut self.retained.objects);
        if let Some(world) = &mut self.stand_ins.world {
            world.shown = shown;
        }
        if self.stand_ins.shift != shift {
            self.stand_ins.shift = shift;
            let bytes = shift.to_array();
            let bytes = bytemuck::cast_slice(&bytes);
            self.queue
                .counted_write_buffer(&self.stand_ins.shift_buffer, 0, bytes);
        }
    }

    fn install_stand_ins(&mut self) {
        let all = self.stand_ins.in_line;
        let Some(mut world) = self.stand_ins.world.take() else {
            return;
        };
        let most = if all { usize::MAX } else { INSTALLS_PER_FRAME };
        for _ in 0..most {
            let Some((at, read)) = world.reads.take(&world.files) else {
                break;
            };
            match read.and_then(|s| self.stand_in_object(&s, &world.files[at].path)) {
                Ok(object) => {
                    self.uploads.add(object.bytes());
                    world.objects[at] = Some(object);
                }
                Err(why) => log::warn!("[Render] {why}: its piece has no stand-in"),
            }
        }
        self.stand_ins.world = Some(world);
    }
}

#[cfg(test)]
mod tests;
