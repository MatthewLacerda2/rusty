//! A fade's skies, held only while it lasts, and the one cube mixed from theirs.

mod blend;

use std::rc::Rc;

use super::SkyReflection;
use crate::skybox::SkyboxRenderer;
use crate::IblGpu;
use rusty_gpu::ops::CountedQueue as _;
use rusty_gpu::textures::GpuTexture;
use rusty_gpu::uniforms::{panorama, ProceduralSkyUniform};
use rusty_scene::{Scene, SceneId, Sky};

use super::gpu::{Cube, Source};
pub use blend::Blend;

/// Mirrors `Sky` in `engine/shaders/sky/fade.wgsl`: change both together.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SkyUniform {
    tint: [f32; 4],
    procedural: ProceduralSkyUniform,
    panorama: [f32; 4],
}

impl SkyUniform {
    fn of(sky: &Sky) -> Self {
        let textured = f32::from(u8::from(!sky.path.is_empty()));
        Self {
            tint: sky.ambient.extend(textured).to_array(),
            procedural: ProceduralSkyUniform::from_settings(&sky.procedural),
            panorama: panorama(&sky.look),
        }
    }

    /// A tint is applied as the cubes are mixed.
    fn bakes_as(&self, cube: &Self) -> bool {
        match self.tint[3] > 0.5 {
            true => self.panorama == cube.panorama,
            false => self.procedural == cube.procedural,
        }
    }
}

struct Layer {
    path: String,
    texture: Rc<GpuTexture>,
    cube: Cube,
    baked: Option<SkyUniform>,
    now: SkyUniform,
    written: Option<SkyUniform>,
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
    weight: f32,
}

/// `share` of it goes over the skies before it.
pub struct Drawn<'a> {
    pub texture: &'a GpuTexture,
    pub group: &'a wgpu::BindGroup,
    pub share: f32,
}

#[derive(Default)]
pub struct SkyFade {
    layers: Vec<Layer>,
    cube: Option<Cube>,
    blend: blend::Kept,
    owner: Option<SceneId>,
    /// This frame's scene is fading.
    drawn: bool,
}

impl SkyFade {
    pub fn view(&self) -> Option<&wgpu::TextureView> {
        let cube = self.cube.as_ref().filter(|_| self.drawn)?;
        Some(&cube.view)
    }

    pub fn drawn(&self) -> Option<impl Iterator<Item = Drawn<'_>>> {
        let mut sum = 0.0;
        let seen = self.layers.iter().filter(|l| l.weight > 0.0);
        let skies = seen.map(move |layer| {
            sum += layer.weight;
            Drawn {
                texture: &layer.texture,
                group: &layer.group,
                share: layer.weight / sum,
            }
        });
        self.drawn.then_some(skies)
    }

    /// A test hook.
    #[doc(hidden)]
    pub fn is_empty(&self) -> bool {
        self.layers.is_empty() && self.cube.is_none()
    }

    fn free(&mut self) -> Vec<Layer> {
        let drawn = self.drawn;
        let old = std::mem::take(self);
        self.drawn = drawn;
        old.layers
    }
}

/// This frame's: [`Self::make`] each [`Self::missing`] one, then [`SkyFade::settle`].
pub struct Skies {
    drawn: Vec<(Sky, f32)>,
    wanted: Vec<SkyUniform>,
    layers: Vec<Option<Layer>>,
    /// No longer drawn.
    left: Vec<Layer>,
}

impl Skies {
    /// Each one's place and panorama.
    pub fn missing(&self) -> Vec<(usize, String)> {
        let empty = |&(_, (layer, _)): &(usize, (&Option<Layer>, &(Sky, f32)))| layer.is_none();
        let all = self.layers.iter().zip(&self.drawn).enumerate();
        all.filter(empty)
            .map(|(i, (_, (sky, _)))| (i, sky.path.clone()))
            .collect()
    }

    pub fn make(
        &mut self,
        device: &wgpu::Device,
        (i, texture): (usize, Rc<GpuTexture>),
        (own, renderer): (&mut SkyReflection, &SkyboxRenderer),
    ) {
        let now = self.wanted[i];
        let kept = own.give_cube(&texture.texture, now.panorama);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Sky Fade"),
            size: std::mem::size_of::<SkyUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.layers[i] = Some(Layer {
            path: self.drawn[i].0.path.clone(),
            texture,
            baked: kept.is_some().then_some(now),
            cube: kept.unwrap_or_else(|| Cube::new(device, "Fading Sky Reflection")),
            now,
            written: None,
            group: renderer.fade_group(device, &buffer),
            buffer,
            weight: 0.0,
        });
    }
}

impl SkyFade {
    /// Whether the reflection binds another cube now, and the skies while it fades.
    pub fn follow(&mut self, device: &wgpu::Device, scene: &Scene) -> (bool, Option<Skies>) {
        let fades = scene.sky_fades();
        let mut rebind = std::mem::replace(&mut self.drawn, fades) != fades;
        if !fades {
            return (rebind, None);
        }
        if self.owner != Some(scene.id()) {
            self.free();
            self.owner = Some(scene.id());
        }
        if self.cube.is_none() {
            self.cube = Some(Cube::new(device, "Sky Fade Reflection"));
            rebind = true;
        }
        let mut left = std::mem::take(&mut self.layers);
        let drawn = scene.drawn_skies();
        let wanted: Vec<_> = drawn.iter().map(|(s, _)| SkyUniform::of(s)).collect();
        let mut layers: Vec<Option<Layer>> = (drawn.iter().zip(&wanted))
            .map(|((sky, _), now)| {
                let same = |l: &Layer| l.path == sky.path && now.bakes_as(&l.now);
                left.iter().position(same).map(|i| left.remove(i))
            })
            .collect();
        for (layer, (sky, _)) in layers.iter_mut().zip(&drawn) {
            if layer.is_none() {
                let same = left.iter().position(|l| l.path == sky.path);
                *layer = same.map(|i| left.remove(i));
            }
        }
        let skies = Skies {
            drawn,
            wanted,
            layers,
            left,
        };
        (rebind, Some(skies))
    }

    /// The panoramas `scene` draws no more.
    pub fn settle(&mut self, scene: &Scene, skies: Skies) -> Vec<String> {
        let layers = skies.layers.into_iter().flatten();
        self.layers = (layers.zip(skies.wanted).zip(&skies.drawn))
            .map(|((layer, now), (_, weight))| Layer {
                now,
                weight: *weight,
                ..layer
            })
            .collect();
        self.undrawn(scene, skies.left)
    }

    fn undrawn(&self, scene: &Scene, gone: Vec<Layer>) -> Vec<String> {
        let drawn = |path: &str| self.layers.iter().any(|l| l.path == path);
        (gone.into_iter().map(|layer| layer.path))
            .filter(|p| !p.is_empty() && *p != scene.skybox_path && !drawn(p))
            .collect()
    }

    /// As [`Self::settle`], the fade over. `aside`: an Inspector preview, which ends nothing.
    pub fn end(&mut self, scene: &Scene, aside: bool, own: &mut SkyReflection) -> Vec<String> {
        if self.owner.is_none() || (self.owner != Some(scene.id()) && aside) {
            return Vec::new();
        }
        let mut layers = self.free();
        let last = layers.pop_if(|l| !l.path.is_empty() && l.path == scene.skybox_path);
        if let Some(Layer {
            texture,
            cube,
            baked: Some(baked),
            ..
        }) = last
        {
            own.take_cube(texture.texture.clone(), cube, baked.panorama);
        }
        self.undrawn(scene, layers)
    }

    /// Skies baked.
    pub fn mix(&mut self, gpu: IblGpu, own: &SkyReflection, blend: &Blend) -> u32 {
        let (timer, gpu) = (gpu.timer, (gpu.device, gpu.writes.0));
        let mut baked = 0;
        for layer in &mut self.layers {
            if layer.written != Some(layer.now) {
                let bytes = bytemuck::bytes_of(&layer.now);
                gpu.1.counted_write_buffer(&layer.buffer, 0, bytes);
                layer.written = Some(layer.now);
            }
            if layer.baked.is_some_and(|b| layer.now.bakes_as(&b)) {
                continue;
            }
            let source = match layer.path.is_empty() {
                true => Source::Procedural(&layer.now.procedural),
                false => Source::Panorama(&layer.texture, layer.now.panorama),
            };
            own.filter.bake(gpu, timer, &layer.cube, source);
            layer.baked = Some(layer.now);
            baked += 1;
        }
        let skies: Vec<_> = (self.layers.iter())
            .map(|l| (&l.cube, l.weight, l.now.tint))
            .collect();
        let out = self.cube.as_ref().expect("made in `follow`");
        let timer = (baked == 0).then_some(timer);
        blend.mix(gpu, (&mut self.blend, baked > 0), (&skies, out), timer);
        baked
    }
}
