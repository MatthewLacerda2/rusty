use super::{effects, PfxTarget, PostFx};
use rusty_gpu::graph::FrameResource::{self, Effect, SceneColor};

/// What `scene_color` may return: the scene, or the last pass that redrew it.
pub(crate) const SCENE_COLOR: &[FrameResource] = &[
    SceneColor,
    Effect("depth_of_field"),
    Effect("taa"),
    Effect("motion_blur"),
];

impl PostFx {
    pub(crate) fn bloom_view(&self) -> &wgpu::TextureView {
        let chain = self.targets.get::<effects::bloom::BloomTargets>();
        chain.map_or(self.effect_textures.black(), |t| t.view())
    }

    pub(crate) fn scene_color(&self) -> &wgpu::TextureView {
        self.scene_before(u16::MAX)
    }

    /// The scene as the scene passes ordered before `order` left it.
    pub(crate) fn scene_before(&self, order: u16) -> &wgpu::TextureView {
        scene_of(self.effects, &self.targets, &self.scene_hdr, order)
    }

    /// Whether `effect`'s scene pass redrew the scene this frame.
    pub(crate) fn redrawn_by(&self, effect: &str) -> bool {
        let mut redraws = self.effects.redraws().iter();
        redraws.any(|(_, name, drawn)| *name == effect && drawn(&self.targets).is_some())
    }

    pub(crate) fn exposure_and_scene(
        &mut self,
    ) -> (
        &mut effects::exposure::ExposureMeter,
        (&wgpu::TextureView, [u32; 2]),
    ) {
        let size = [self.chain_size.0, self.chain_size.1];
        let scene = scene_of(self.effects, &self.targets, &self.scene_hdr, u16::MAX);
        (&mut self.exposure, (scene, size))
    }
}

fn scene_of<'a>(
    effects: &effects::Effects,
    targets: &'a effects::Slots,
    scene_hdr: &'a PfxTarget,
    order: u16,
) -> &'a wgpu::TextureView {
    let before = effects
        .redraws()
        .iter()
        .rev()
        .filter(|(at, ..)| *at < order);
    let mut drawn = before.filter_map(|(_, _, drawn)| drawn(targets));
    &drawn.next().unwrap_or(scene_hdr).view
}
