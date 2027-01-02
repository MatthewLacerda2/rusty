mod effect;

pub use effect::EFFECT;
use rusty_gpu::ops::{CountedDevice as _, CountedQueue as _};

use std::collections::{BTreeMap, HashMap};

use naga_oil::compose::Composer;

use crate::{PfxTarget, PostFx};
use rusty_core::fs::written::written_since;
use rusty_gpu::layout_entries::uniform_entry;
use rusty_scene::SceneId;
use rusty_shadergen::params::{is_shader_file, PackedParams, ParamLayout};
use rusty_shadergen::{compose, engine_shader_dir, DEFAULT_OUT_DIR};

pub struct Effect {
    pub pipeline: wgpu::RenderPipeline,
    pub params: wgpu::BindGroup,
    layout: ParamLayout,
    buffer: wgpu::Buffer,
}

pub(super) struct ChainTargets {
    pub(crate) ldr_b: PfxTarget,
    pub history: PfxTarget,
}

pub struct CustomChain {
    /// `None` until an effect of the scene runs; then kept while the scene is drawn, as the
    /// history outlives an emptied list.
    targets: Option<ChainTargets>,
    scene: Option<SceneId>,
    effects: EffectCache,
}

impl CustomChain {
    pub fn new(
        device: &wgpu::Device,
        io_layout: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
    ) -> Self {
        let params_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("PostFX Custom Params Layout"),
            entries: &[uniform_entry(0, wgpu::ShaderStages::FRAGMENT)],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("PostFX Custom Layout"),
            bind_group_layouts: &[Some(io_layout), Some(&params_layout)],
            immediate_size: 0,
        });
        Self {
            targets: None,
            scene: None,
            effects: EffectCache {
                dir: DEFAULT_OUT_DIR.to_string(),
                layout,
                params_layout,
                format,
                seen: written_since(u64::MAX).0,
                composer: None,
                pipelines: HashMap::new(),
            },
        }
    }

    /// Test hook: the chain's last frame, while its targets are held.
    #[doc(hidden)]
    pub fn history(&self) -> Option<&wgpu::TextureView> {
        self.targets.as_ref().map(|t| &t.history.view)
    }

    pub(crate) fn drop_targets(&mut self) {
        self.targets = None;
    }

    /// Called every frame, before any effect runs.
    pub fn enter(&mut self, scene: SceneId) {
        if self.scene.replace(scene) != Some(scene) {
            self.drop_targets();
        }
    }

    /// Whether any of `names` runs, its targets then made.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        names: &[String],
        (width, height): (u32, u32),
    ) -> bool {
        self.effects.prepare(device, names);
        if self.loaded(names).is_empty() {
            return false;
        }
        let format = self.effects.format;
        let target = |label| PostFx::target(device, width, height, label, format);
        self.targets.get_or_insert_with(|| ChainTargets {
            ldr_b: target("PostFX LDR B"),
            history: target("PostFX History"),
        });
        true
    }

    pub fn loaded<'a>(&'a self, names: &'a [String]) -> Vec<&'a Effect> {
        let cache = &self.effects.pipelines;
        names
            .iter()
            .filter_map(|name| cache.get(name).and_then(Option::as_ref))
            .collect()
    }

    pub fn write_params(
        queue: &wgpu::Queue,
        effects: &[&Effect],
        values: &BTreeMap<String, Vec<f32>>,
    ) {
        for e in effects.iter().filter(|e| !e.layout.params.is_empty()) {
            let packed: PackedParams = e.layout.pack(values);
            queue.counted_write_buffer(&e.buffer, 0, bytemuck::cast_slice(&packed));
        }
    }
}

struct EffectCache {
    dir: String,
    layout: wgpu::PipelineLayout,
    params_layout: wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    seen: u64,
    composer: Option<Composer>,
    pipelines: HashMap<String, Option<Effect>>,
}

impl EffectCache {
    fn prepare(&mut self, device: &wgpu::Device, names: &[String]) {
        let (seen, written) = written_since(self.seen);
        self.seen = seen;
        if written.iter().any(|p| is_shader_file(p)) {
            self.pipelines.clear();
        }
        for name in names {
            if self.pipelines.contains_key(name) {
                continue;
            }
            let pipeline = self.load(device, name);
            if let Err(e) = &pipeline {
                log::warn!("[Render] post-FX effect `{name}` skipped: {e}");
            }
            self.pipelines.insert(name.clone(), pipeline.ok());
        }
    }

    /// Traps wgpu's validation: a module that composes but doesn't fit the pass fails here, not
    /// on the device.
    fn load(&mut self, device: &wgpu::Device, name: &str) -> Result<Effect, String> {
        let path = format!("{}/{name}.wgsl", self.dir);
        let baked = rusty_shadergen::baked::load(std::path::Path::new(&path))?;
        let layout = baked.layout(std::path::Path::new(&path))?;
        let composer = match &mut self.composer {
            Some(c) => c,
            slot => slot.insert(compose::composer_with_common(engine_shader_dir())?),
        };
        let module = compose::compose(composer, &baked.source, &path)
            .map_err(|e| format!("{path} failed to compose: {e}"))?;
        for entry in ["vs_fullscreen", "fs_main"] {
            if !module.entry_points.iter().any(|e| e.name == entry) {
                return Err(format!("{path} has no `{entry}` (not a postfx module?)"));
            }
        }
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(name),
            source: wgpu::ShaderSource::Naga(std::borrow::Cow::Owned(module)),
        });
        let pipeline = PostFx::fullscreen_pipeline(
            device,
            &shader,
            &self.layout,
            ("vs_fullscreen", "fs_main"),
            self.format,
        );
        match pollster::block_on(scope.pop()) {
            Some(e) => Err(format!("{path} does not fit the post pass: {e}")),
            None => Ok(self.effect(device, name, pipeline, layout)),
        }
    }

    fn effect(
        &self,
        device: &wgpu::Device,
        name: &str,
        pipeline: wgpu::RenderPipeline,
        layout: ParamLayout,
    ) -> Effect {
        use wgpu::util::DeviceExt;
        let packed: PackedParams = layout.pack(&BTreeMap::new());
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(name),
            contents: bytemuck::cast_slice(&packed),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let params = device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(name),
            layout: &self.params_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        Effect {
            pipeline,
            params,
            layout,
            buffer,
        }
    }
}
