use crate::gpu::ops::CountedDevice as _;

use super::list::{Effects, Placed};
use super::{Composite, PostEffect};
use crate::gpu::bind_entry as entry;
use crate::gpu::layout_entries::texture_entry;
use crate::postfx::PostFx;

pub(crate) struct CompositeTexture {
    pub name: &'static str,
    pub view: fn(&PostFx) -> Option<&wgpu::TextureView>,
}

pub(crate) struct PlacedTexture {
    pub effect: &'static PostEffect,
    pub function: &'static Composite,
    pub texture: &'static CompositeTexture,
}

impl PlacedTexture {
    pub(super) fn all(layout: &[Placed<Composite>]) -> Vec<Self> {
        let textures = |p: &Placed<Composite>| {
            let (effect, function) = (p.effect, p.function);
            (function.textures.iter()).map(move |texture| Self {
                effect,
                function,
                texture,
            })
        };
        layout.iter().flat_map(textures).collect()
    }

    pub(crate) fn of<'a>(
        effects: &'a Effects,
        function: &'a Composite,
    ) -> impl Iterator<Item = &'a PlacedTexture> {
        (effects.textures().iter()).filter(move |t| std::ptr::eq(t.function, function))
    }

    pub(crate) fn wgsl_name(&self) -> String {
        format!("{}_{}", self.effect.name, self.texture.name)
    }
}

pub(crate) const GROUP: u32 = 1;

pub(crate) struct CompositeTextures {
    pub(crate) layout: wgpu::BindGroupLayout,
    fallback: wgpu::TextureView,
}

impl CompositeTextures {
    pub(crate) fn new(device: &wgpu::Device, effects: &Effects) -> Self {
        let entries: Vec<_> = (0..effects.textures().len() as u32)
            .map(|binding| texture_entry(binding, wgpu::TextureViewDimension::D2))
            .collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("PostFX Effect Textures Layout"),
            entries: &entries,
        });
        Self {
            layout,
            fallback: black(device),
        }
    }

    pub(crate) fn black(&self) -> &wgpu::TextureView {
        &self.fallback
    }

    pub(crate) fn bind_group(&self, device: &wgpu::Device, pfx: &PostFx) -> wgpu::BindGroup {
        let views = bound_views(pfx, &self.fallback);
        let entries: Vec<_> = (views.iter().enumerate())
            .map(|(i, view)| entry(i as u32, wgpu::BindingResource::TextureView(view)))
            .collect();
        device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("PostFX Effect Textures"),
            layout: &self.layout,
            entries: &entries,
        })
    }
}

pub(super) fn bound_views<'a>(
    pfx: &'a PostFx,
    fallback: &'a wgpu::TextureView,
) -> Vec<&'a wgpu::TextureView> {
    (pfx.effects.textures().iter())
        .map(|p| (p.texture.view)(pfx).unwrap_or(fallback))
        .collect()
}

/// Never written: wgpu zero-fills a new texture.
fn black(device: &wgpu::Device) -> wgpu::TextureView {
    let texture = device.counted_texture(&wgpu::TextureDescriptor {
        label: Some("PostFX No Effect Texture"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&Default::default())
}
