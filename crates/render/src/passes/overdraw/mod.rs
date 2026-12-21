//! `"Overdraw"`: after the forward pass, one layer per shaded fragment is counted into a float
//! target (`fs_overdraw`, additive), then drawn on a ramp over the frame. Opaque solids count as
//! the forward pass tests them; translucents and particles test the opaque depth. The target
//! lives in `PostFx::targets` only while a camera draws the mode.

mod pipelines;
mod record;

pub(crate) use pipelines::{Count, Counting, OverdrawPasses};

use rusty_scene::view_mode::ViewMode;

/// The mode's name in `rusty_core::view_mode::VIEW_MODES`.
pub(crate) const NAME: &str = "Overdraw";

/// A float that blends, exact to 2048 layers.
pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

/// One layer per fragment: added into the count.
pub(crate) fn add() -> wgpu::BlendState {
    let one = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    wgpu::BlendState {
        color: one,
        alpha: one,
    }
}

pub(crate) fn drawn_by(mode: ViewMode) -> bool {
    mode.name() == NAME
}

pub(crate) struct OverdrawTarget {
    size: (u32, u32),
    counts: crate::postfx::PfxTarget,
    depth: wgpu::TextureView,
}

pub(crate) fn counts(view: &crate::RenderView) -> Option<&wgpu::TextureView> {
    view.post_fx
        .targets
        .get::<OverdrawTarget>()
        .map(|t| &t.counts.view)
}

/// A particle or ribbon pass's colour: the count in the mode, else the HDR scene.
pub(crate) fn attachments(
    view: &crate::RenderView,
) -> Vec<Option<wgpu::RenderPassColorAttachment<'_>>> {
    let Some(counts) = counts(view) else {
        return crate::postfx::effects::taa::reactive::hdr_attachments(view);
    };
    vec![Some(wgpu::RenderPassColorAttachment {
        depth_slice: None,
        view: counts,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Load,
            store: wgpu::StoreOp::Store,
        },
    })]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_a_row_of_the_table() {
        let mode = ViewMode::parse(NAME).unwrap();
        assert!(drawn_by(mode));
        assert!(!drawn_by(ViewMode::SHADED));
    }
}
