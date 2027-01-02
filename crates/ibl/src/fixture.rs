//! The probes placed alone, with no renderer: a device, the array and the realtime probes.

use std::sync::OnceLock;

use glam::Vec3;

use crate::ktx2_encode::flat_cube;
use crate::realtime::RealtimeProbes;
use crate::reflection_prefilter::gpu::ProbePrefilter;
use crate::reflection_probes::{slots::LAYERS, Placement, ProbeArray};
use crate::IblGpu;
use rusty_gpu::ops::Staging;
use rusty_gpu::test_gpu::{device_asking_or_skip, Gpu};
use rusty_gpu::textures::compressed;
use rusty_gpu::timing::GpuTimer;
use rusty_scene::Scene;

/// Holds a headless budget slot until dropped: never park it in a static.
pub(crate) struct Stage {
    pub(crate) reflection_probes: ProbeArray,
    pub(crate) realtime_probes: RealtimeProbes,
    /// Since last cleared.
    pub(crate) rebuilt: bool,
    // Declared last: its slot frees after everything made from it.
    pub(crate) on: On,
}

/// What an [`IblGpu`] borrows, apart from the probes it is handed to.
pub(crate) struct On {
    prefilter: OnceLock<ProbePrefilter>,
    staging: Staging,
    timer: GpuTimer,
    pub(crate) gpu: Gpu,
}

impl On {
    pub(crate) fn ibl(&self) -> IblGpu<'_> {
        IblGpu {
            device: &self.gpu.device,
            writes: (&self.gpu.queue, &self.staging),
            timer: &self.timer,
            prefilter: &self.prefilter,
        }
    }
}

impl Stage {
    /// Its arrays take as many layers as the renderer's.
    pub(crate) fn or_skip() -> Option<Self> {
        Self::within(LAYERS)
    }

    /// On a device of at most `layers` a texture array.
    pub(crate) fn within(layers: u32) -> Option<Self> {
        let gpu = device_asking_or_skip(|adapter| wgpu::DeviceDescriptor {
            required_features: adapter.features() & compressed::FEATURE,
            required_limits: wgpu::Limits {
                max_texture_array_layers: layers.min(adapter.limits().max_texture_array_layers),
                ..Default::default()
            },
            ..Default::default()
        })?;
        Some(Self {
            reflection_probes: ProbeArray::new(&gpu.device),
            realtime_probes: RealtimeProbes::default(),
            rebuilt: false,
            on: On {
                prefilter: OnceLock::new(),
                staging: Staging::new(&gpu.device),
                timer: GpuTimer::new(&gpu.device, &gpu.queue),
                gpu,
            },
        })
    }

    /// In BC6H, as a real GPU holds them: a baked cube is copied in, so no encoder is compiled.
    pub(crate) fn compressed() -> Option<Self> {
        let mut stage = Self::or_skip()?;
        stage.reflection_probes.force_bc6h(&stage.on.gpu.device);
        Some(stage)
    }

    pub(crate) fn uncompressed() -> Option<Self> {
        let mut stage = Self::or_skip()?;
        stage.reflection_probes.force_uncompressed();
        Some(stage)
    }

    pub(crate) fn wanted_reflections(&mut self, scene: &Scene, held: u64) -> u64 {
        let resolution = scene.lighting_settings.reflections.resolution;
        let probes = (scene.reflection_candidates(), resolution);
        (self.reflection_probes).wanted_bytes(&mut self.realtime_probes, probes, held)
    }

    pub(crate) fn update_reflection_probes(&mut self, scene: &Scene, eye: Vec3) {
        let settings = &scene.lighting_settings.reflections;
        let at = Placement {
            probes: scene.reflection_candidates(),
            resolution: settings.resolution,
            budget: settings.budget_bytes(),
            eye,
        };
        self.rebuilt |=
            (self.reflection_probes).update(self.on.ibl(), &mut self.realtime_probes, at);
    }
}

pub(crate) fn cube_file(name: &str, size: u32, value: u8) -> String {
    let path = rusty_test_support::temp::dir().join(name);
    rusty_core::fs::written::write(&path, &flat_cube(size, value)).unwrap();
    path.to_string_lossy().into_owned()
}

pub(crate) fn probes_at(probes: &[(f32, &str)]) -> Scene {
    let mut scene = Scene::new();
    for (x, path) in probes {
        let set = &mut scene.reflection_probes;
        let i = set.add(Vec3::new(*x, 0.0, 0.0), Vec3::ONE);
        set.set_cubemap(i, path.to_string());
    }
    scene
}

pub(crate) fn first(packed: u32) -> usize {
    assert_ne!(packed >> 16 & 255, 0, "a probe is named");
    (packed & 255) as usize
}
