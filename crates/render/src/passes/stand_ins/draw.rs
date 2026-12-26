use super::object::{StandInObject, VERTEX_LEN};
use super::StandIns;
use crate::gpu::depth::{NEARER, NEARER_OR_EQUAL};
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

pub(super) struct Pipelines {
    /// By whether the prepass drew them too, by SSIL, by the scene pass's targets.
    colour: [[[LazyPipeline; 3]; 2]; 2],
    depth: LazyPipeline,
}

impl Pipelines {
    pub(super) fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        [layout, depth_layout]: [&wgpu::PipelineLayout; 2],
    ) -> Self {
        let plain = [("fs_main", 1), ("fs_velocity", 2), ("fs_velocity_ssr", 4)];
        let ssil = [
            ("fs_main_ssil", 1),
            ("fs_velocity_ssil", 2),
            ("fs_velocity_ssr_ssil", 4),
        ];
        let lazy = |layout: &wgpu::PipelineLayout, fragment, compare| {
            let (shader, layout) = (shader.clone(), layout.clone());
            LazyPipeline::new(device, move |device| {
                pipeline(device, &shader, &layout, fragment, compare)
            })
        };
        let colour = [NEARER, NEARER_OR_EQUAL]
            .map(|compare| [plain, ssil].map(|set| set.map(|f| lazy(layout, f, compare))));
        Self {
            colour,
            depth: lazy(depth_layout, ("fs_depth", 0), NEARER),
        }
    }

    pub(super) fn all(&self) -> impl Iterator<Item = &LazyPipeline> {
        let colour = self.colour.iter().flatten().flatten();
        colour.chain([&self.depth])
    }
}

fn pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    (fragment, targets): (&str, usize),
    compare: wgpu::CompareFunction,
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
            // The scene pass's too: the prepass seldom draws one.
            depth_write_enabled: Some(true),
            depth_compare: Some(compare),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

impl StandIns {
    fn objects_of<'a>(
        &'a self,
        drawn: &'a [(usize, u8)],
    ) -> impl Iterator<Item = (&'a StandInObject, u8)> {
        let objects = self.world.as_ref().map_or(&[][..], |w| &w.objects);
        let object = |at: usize| objects.get(at)?.as_ref();
        (drawn.iter()).filter_map(move |&(at, fade)| Some((object(at)?, fade)))
    }

    pub(crate) fn draws_of<'a>(
        &'a self,
        drawn: &'a [(usize, u8)],
    ) -> impl Iterator<Item = (u32, u32)> + 'a {
        self.objects_of(drawn).map(|(object, _)| (object.count, 1))
    }

    /// `laid`: after a [`Self::draw_depth`].
    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass,
        drawn: &[(usize, u8)],
        (targets, ssil, laid): (Targets, bool, bool),
    ) {
        if drawn.is_empty() {
            return;
        }
        let set = &self.pipelines.colour[usize::from(laid)][usize::from(ssil)];
        pass.set_pipeline(set[targets as usize].get());
        self.issue(pass, drawn, |pass, object| {
            pass.set_bind_group(groups::MATERIAL, &object.group, &[]);
        });
    }

    /// With the pixels their colour will keep.
    pub(crate) fn draw_depth(&self, pass: &mut wgpu::RenderPass, drawn: &[(usize, u8)]) {
        if drawn.is_empty() {
            return;
        }
        pass.set_pipeline(self.pipelines.depth.get());
        self.issue(pass, drawn, |_, _| {});
    }

    fn issue(
        &self,
        pass: &mut wgpu::RenderPass,
        drawn: &[(usize, u8)],
        bind: impl Fn(&mut wgpu::RenderPass, &StandInObject),
    ) {
        pass.set_vertex_buffer(1, self.shift_buffer.slice(..));
        for (object, fade) in self.objects_of(drawn) {
            let fade = u32::from(fade);
            bind(pass, object);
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
