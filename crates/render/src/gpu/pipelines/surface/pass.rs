use super::super::ssil::Drawn;
use super::super::{
    DepthPostpassPipelines, FacedPipeline, Facing, PrepassPipelines, PrimedPipelines,
    SsilPipelines, Targets, TransparentBlend, TransparentPipelines, VelocityPipelines,
};
use super::ssil_twins::OpaqueDraw;
use super::{SurfacePipelines, SurfaceShaders};
use crate::passes::overdraw::{Count, Counting};

/// Whether the pass would be primed were SSIL switched, which asks for the prepass itself.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Flipped {
    pub primed: bool,
}

/// A batch the prepass leaves out (`BatchKey::in_prepass`: an unlit solid) keeps the depth-writing
/// pipeline.
#[derive(Clone, Copy)]
pub(crate) enum SolidPass<'a> {
    Prepass(&'a PrepassPipelines),
    Opaque(&'a FacedPipeline, Option<&'a PrimedPipelines>, Flipped),
    Velocity(
        &'a VelocityPipelines,
        Option<&'a PrimedPipelines>,
        bool,
        Flipped,
    ),
    /// `Opaque` or `Velocity` for a camera running SSIL.
    Ssil(&'a SsilPipelines, Drawn, Flipped),
    Transparent(&'a TransparentPipelines, bool),
    /// SSR's *Mixed* translucent surface, the nearest one.
    SsrSurface(&'a TransparentPipelines),
    DepthPostpass(&'a DepthPostpassPipelines, bool),
    MotionPostpass(&'a DepthPostpassPipelines),
    /// `"Overdraw"`'s count: the standard module's pipelines, or the variant's own where the
    /// surface has an authored block (its vertices may move, its fragments cut) and a baked
    /// `fs_overdraw`.
    Overdraw(&'a Counting, Count),
}

impl<'a> SolidPass<'a> {
    pub(crate) fn is_prepass(self) -> bool {
        matches!(self, Self::Prepass(_))
    }

    pub(crate) fn depth_only(self, facing: Facing) -> Option<&'a wgpu::RenderPipeline> {
        match self {
            Self::Prepass(p) => Some(p.depth_only.get(facing)),
            _ => None,
        }
    }

    /// The same pass over what no prepass drew; `None` for a prepass.
    pub(crate) fn unprimed(self) -> Option<Self> {
        let never = Flipped { primed: false };
        match self {
            Self::Prepass(_) => None,
            Self::Opaque(all, ..) => Some(Self::Opaque(all, None, never)),
            Self::Velocity(all, _, ssr, _) => Some(Self::Velocity(all, None, ssr, never)),
            Self::Ssil(all, (targets, _), _) => Some(Self::Ssil(all, (targets, false), never)),
            other => Some(other),
        }
    }

    pub(crate) fn primed(self) -> bool {
        matches!(
            self,
            Self::Opaque(_, Some(_), _)
                | Self::Velocity(_, Some(_), ..)
                | Self::Ssil(_, (_, true), _)
        )
    }

    /// What an opaque pass draws a batch with, and would with SSIL switched.
    fn opaque(self, in_prepass: bool) -> Option<[OpaqueDraw; 2]> {
        let (ssil, targets, flipped) = match self {
            Self::Opaque(_, _, flipped) => (false, Targets::Colour, flipped),
            Self::Velocity(_, _, ssr, flipped) => (false, Targets::of(true, ssr), flipped),
            Self::Ssil(_, (targets, _), flipped) => (true, targets, flipped),
            _ => return None,
        };
        let draw = |ssil, primed| OpaqueDraw {
            ssil,
            drawn: (targets, primed && in_prepass),
        };
        Some([draw(ssil, self.primed()), draw(!ssil, flipped.primed)])
    }
}

impl SurfacePipelines {
    pub(super) fn opaque(&self, draw: OpaqueDraw) -> &FacedPipeline {
        let (targets, primed) = draw.drawn;
        if draw.ssil {
            return self.ssil.set(draw.drawn);
        }
        let (forward, velocity) = match primed {
            true => (&self.primed.forward, &self.primed.velocity),
            false => (&self.forward, &self.velocity),
        };
        match targets {
            Targets::Colour => forward,
            Targets::Velocity => velocity.set(false),
            Targets::Surface => velocity.set(true),
        }
    }
}

impl SurfaceShaders {
    pub(crate) fn pick<'a>(
        &'a self,
        pass: SolidPass<'a>,
        id: usize,
        in_prepass: bool,
        blend: TransparentBlend,
        facing: Facing,
    ) -> &'a wgpu::RenderPipeline {
        let variant = self.get(id);
        if let (Some(v), Some([draw, flipped])) = (variant, pass.opaque(in_prepass)) {
            if self.warm {
                self.ssil_twins.follow(v, flipped, facing);
            }
            return v.opaque(draw).get(facing);
        }
        match pass {
            SolidPass::Prepass(standard) => self
                .cut(id)
                .map_or(&standard.clip, |c| &c.prepass)
                .get(facing),
            SolidPass::Opaque(_, Some(p), _) if in_prepass => p.forward.get(facing),
            SolidPass::Opaque(standard, ..) => standard.get(facing),
            SolidPass::Velocity(_, Some(p), ssr, _) if in_prepass => p.velocity.get(ssr, facing),
            SolidPass::Velocity(standard, _, ssr, _) => standard.get(ssr, facing),
            SolidPass::Ssil(standard, (targets, primed), _) => {
                standard.get((targets, primed && in_prepass), facing)
            }
            SolidPass::Transparent(standard, reactive) => variant
                .map_or(standard, |v| &v.transparent)
                .get(blend, facing, reactive),
            SolidPass::SsrSurface(standard) => variant
                .map_or(standard, |v| &v.transparent)
                .ssr_surface(facing),
            SolidPass::DepthPostpass(standard, velocity) => variant
                .map_or(standard, |v| &v.depth_postpass)
                .get(velocity, facing),
            SolidPass::Overdraw(standard, kind) => variant
                .and_then(|v| v.overdraw.as_ref())
                .unwrap_or(standard)
                .get(kind)
                .get(facing),
            SolidPass::MotionPostpass(standard) => variant
                .map_or(standard, |v| &v.depth_postpass)
                .motion(facing),
        }
    }
}
