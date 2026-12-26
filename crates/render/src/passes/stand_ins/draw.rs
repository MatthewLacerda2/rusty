use super::object::{StandInObject, VERTEX_LEN};
use super::StandIns;
use crate::gpu::groups;
use crate::gpu::pipelines::cache::CachedDevice as _;
use crate::gpu::pipelines::{velocity_target, LazyPipeline, Targets};
use crate::gpu::DEPTH_FORMAT;
use crate::postfx::effects::ssr::surface;
use crate::postfx::HDR_FORMAT;
use crate::{Frustum, Renderer};
use rusty_scene::{Camera, Scene};

/// `Default`: a camera of the viewmodel's layer alone draws none.
const LAYER: u8 = 0;

const VERTEX: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: VERTEX_LEN,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
};

const SHIFT: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    // Every instance reads the one shift: the instance index is the object's fade.
    array_stride: 0,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![3 => Float32x3],
};

/// By the scene pass's targets, without SSIL then with it.
pub(super) fn pipelines(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
) -> [[LazyPipeline; 3]; 2] {
    let plain = [("fs_main", 1), ("fs_velocity", 2), ("fs_velocity_ssr", 4)];
    let ssil = [
        ("fs_main_ssil", 1),
        ("fs_velocity_ssil", 2),
        ("fs_velocity_ssr_ssil", 4),
    ];
    let lazy = |(fragment, targets)| {
        let (shader, layout) = (shader.clone(), layout.clone());
        LazyPipeline::new(device, move |device| {
            pipeline(device, &shader, &layout, (fragment, targets))
        })
    };
    [plain, ssil].map(|set| set.map(lazy))
}

fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    (fragment, targets): (&str, usize),
) -> wgpu::RenderPipeline {
    let all = wgpu::ColorWrites::ALL;
    let colour = wgpu::ColorTargetState {
        format: HDR_FORMAT,
        blend: None,
        write_mask: all,
    };
    let surface = || Some(surface::target_state(all));
    let outputs = [
        Some(colour),
        Some(velocity_target(all)),
        surface(),
        surface(),
    ];
    device.cached_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Stand-in Pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(VERTEX), Some(SHIFT)],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &outputs[..targets],
        }),
        // Both faces: a merged sheet has no back of its own, and culled it would be a hole.
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            // In no prepass, so it writes its depth itself, primed pass or not.
            depth_write_enabled: Some(true),
            depth_compare: Some(crate::gpu::depth::NEARER),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

impl StandIns {
    fn object(&self, at: usize) -> Option<&StandInObject> {
        self.world.as_ref()?.objects.get(at)?.as_ref()
    }

    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass,
        drawn: &[(usize, u8)],
        (targets, ssil): (Targets, bool),
    ) {
        if drawn.is_empty() {
            return;
        }
        pass.set_pipeline(self.pipelines[usize::from(ssil)][targets as usize].get());
        pass.set_vertex_buffer(1, self.shift_buffer.slice(..));
        let objects = drawn
            .iter()
            .filter_map(|&(at, fade)| Some((self.object(at)?, u32::from(fade))));
        for (object, fade) in objects {
            pass.set_bind_group(groups::MATERIAL, &object.group, &[]);
            pass.set_vertex_buffer(0, object.vertices.slice(..));
            pass.set_index_buffer(object.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..object.count, 0, fade..fade + 1);
        }
    }
}

impl Renderer {
    /// Each by place in the world's list, with its fade. A bake capture sees none: a stand-in
    /// is no static mesh.
    pub(crate) fn drawn_stand_ins(
        &mut self,
        scene: &Scene,
        (camera, frustum): (&Camera, &Frustum),
        (own_pipeline, fades): (bool, bool),
    ) -> Vec<(usize, u8)> {
        let world = self.stand_ins.world.as_ref();
        let Some(world) = world.filter(|w| w.scene == scene.id()) else {
            return Vec::new();
        };
        if own_pipeline || self.capture.static_only || !camera.renders_layer(LAYER) {
            return Vec::new();
        }
        let shift = self.stand_ins.shift;
        let seen = |object: &StandInObject| {
            let (min, max) = object.bounds;
            frustum.intersects_aabb(min + shift, max + shift)
        };
        let objects = world.objects.iter().zip(&world.shown).zip(&world.pieces);
        let drawn: Vec<(usize, u8, u32)> = objects
            .enumerate()
            .filter_map(|(at, ((object, &shown), piece))| {
                let fade = match fades {
                    true => piece.stand_in(shown)?,
                    false => shown.then_some(0)?,
                };
                Some((at, fade, object.as_ref().filter(|o| seen(o))?.count))
            })
            .collect();
        self.frame_counters.stand_ins += drawn.len() as u32;
        let draws = drawn.iter().map(|&(_, _, indices)| (indices, 1));
        self.frame_counters.add_draws(draws);
        drawn.into_iter().map(|(at, fade, _)| (at, fade)).collect()
    }
}
