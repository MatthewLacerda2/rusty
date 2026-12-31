//! A fade's skies, held only while it lasts, and the one cube mixed from theirs.

mod blend;

use std::rc::Rc;

use crate::gpu::ops::CountedQueue as _;
use crate::gpu::uniforms::{panorama, ProceduralSkyUniform};
use crate::{GpuTexture, Renderer};
use rusty_scene::{Scene, SceneId, Sky};

use super::gpu::{Cube, Source};
pub(crate) use blend::Blend;

/// Mirrors `Sky` in `engine/shaders/sky/fade.wgsl`: change both together.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct SkyUniform {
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
pub(crate) struct Drawn<'a> {
    pub texture: &'a GpuTexture,
    pub group: &'a wgpu::BindGroup,
    pub share: f32,
}

#[derive(Default)]
pub(crate) struct SkyFade {
    layers: Vec<Layer>,
    cube: Option<Cube>,
    blend: blend::Kept,
    owner: Option<SceneId>,
    /// This frame's scene is fading.
    drawn: bool,
}

impl SkyFade {
    pub(crate) fn view(&self) -> Option<&wgpu::TextureView> {
        let cube = self.cube.as_ref().filter(|_| self.drawn)?;
        Some(&cube.view)
    }

    pub(crate) fn drawn(&self) -> Option<impl Iterator<Item = Drawn<'_>>> {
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

    fn free(&mut self) -> Vec<Layer> {
        let drawn = self.drawn;
        let old = std::mem::take(self);
        self.drawn = drawn;
        old.layers
    }
}

impl Renderer {
    /// Whether it fades; the renderer's own sky then waits.
    pub(crate) fn follow_sky_fade(&mut self, scene: &Scene) -> bool {
        let fades = scene.sky_fades();
        if std::mem::replace(&mut self.sky_fade.drawn, fades) != fades {
            self.global_bind_group_dirty = true;
        }
        if !fades {
            return false;
        }
        if self.sky_fade.owner != Some(scene.id()) {
            self.sky_fade.free();
            self.sky_fade.owner = Some(scene.id());
        }
        if self.sky_fade.cube.is_none() {
            self.sky_fade.cube = Some(Cube::new(&self.device, "Sky Fade Reflection"));
            self.global_bind_group_dirty = true;
        }
        let mut held = std::mem::take(&mut self.sky_fade.layers);
        let skies = scene.drawn_skies();
        let wanted: Vec<_> = skies.iter().map(|(s, _)| SkyUniform::of(s)).collect();
        let mut layers: Vec<Option<Layer>> = (skies.iter().zip(&wanted))
            .map(|((sky, _), now)| {
                let same = |l: &Layer| l.path == sky.path && now.bakes_as(&l.now);
                held.iter().position(same).map(|i| held.remove(i))
            })
            .collect();
        for (layer, (sky, _)) in layers.iter_mut().zip(&skies) {
            if layer.is_none() {
                let same = held.iter().position(|l| l.path == sky.path);
                *layer = Some(match same {
                    Some(i) => held.remove(i),
                    None => self.sky_layer(sky),
                });
            }
        }
        let layers = layers.into_iter().flatten();
        self.sky_fade.layers = (layers.zip(wanted).zip(&skies))
            .map(|((layer, now), (_, weight))| Layer {
                now,
                weight: *weight,
                ..layer
            })
            .collect();
        self.release_skies(scene, held);
        true
    }

    fn release_skies(&mut self, scene: &Scene, gone: Vec<Layer>) {
        for layer in gone {
            let drawn = |l: &Layer| l.path == layer.path;
            let kept = layer.path == scene.skybox_path || self.sky_fade.layers.iter().any(drawn);
            if !layer.path.is_empty() && !kept {
                self.release_map(scene, &layer.path);
            }
        }
    }

    fn sky_layer(&mut self, sky: &Sky) -> Layer {
        let now = SkyUniform::of(sky);
        let own = self.skybox_texture.clone();
        let own = own.filter(|_| !sky.path.is_empty() && self.skybox_path == sky.path);
        let texture = match (own, sky.path.is_empty()) {
            (Some(own), _) => own,
            (None, true) => Rc::clone(&self.default_texture),
            (None, false) => self.load_panorama(&sky.path),
        };
        let kept = self
            .sky_reflection
            .give_cube(&texture.texture, now.panorama);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Sky Fade"),
            size: std::mem::size_of::<SkyUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Layer {
            path: sky.path.clone(),
            texture,
            baked: kept.is_some().then_some(now),
            cube: kept.unwrap_or_else(|| Cube::new(&self.device, "Fading Sky Reflection")),
            now,
            written: None,
            group: self.skybox_renderer.fade_group(&self.device, &buffer),
            buffer,
            weight: 0.0,
        }
    }

    pub(crate) fn drop_faded_skies(&mut self, scene: &Scene) {
        let owner = self.sky_fade.owner;
        // An Inspector preview drawn beside the game ends nothing.
        if owner.is_none() || (owner != Some(scene.id()) && self.is_aside()) {
            return;
        }
        let mut layers = self.sky_fade.free();
        let own = layers.pop_if(|l| !l.path.is_empty() && l.path == scene.skybox_path);
        if let Some(Layer {
            texture,
            cube,
            baked: Some(baked),
            ..
        }) = own
        {
            let texture = texture.texture.clone();
            (self.sky_reflection).take_cube(texture, cube, baked.panorama);
        }
        self.release_skies(scene, layers);
    }

    pub(crate) fn mix_fading_skies(&mut self) {
        let gpu = (&self.device, &self.queue);
        let fade = &mut self.sky_fade;
        let mut baked = 0;
        for layer in &mut fade.layers {
            if layer.written != Some(layer.now) {
                let bytes = bytemuck::bytes_of(&layer.now);
                self.queue.counted_write_buffer(&layer.buffer, 0, bytes);
                layer.written = Some(layer.now);
            }
            if layer.baked.is_some_and(|b| layer.now.bakes_as(&b)) {
                continue;
            }
            let source = match layer.path.is_empty() {
                true => Source::Procedural(&layer.now.procedural),
                false => Source::Panorama(&layer.texture, layer.now.panorama),
            };
            let filter = &self.sky_reflection.filter;
            filter.bake(gpu, &self.gpu_timer, &layer.cube, source);
            layer.baked = Some(layer.now);
            baked += 1;
        }
        self.frame_counters.sky_reflection_bakes += baked;
        let skies: Vec<_> = (fade.layers.iter())
            .map(|l| (&l.cube, l.weight, l.now.tint))
            .collect();
        let out = fade.cube.as_ref().expect("made in `follow_sky_fade`");
        let timer = (baked == 0).then_some(&self.gpu_timer);
        self.sky_blend
            .mix(gpu, (&mut fade.blend, baked > 0), (&skies, out), timer);
    }
}

#[cfg(test)]
#[path = "../fade_tests.rs"]
mod gpu_tests;
