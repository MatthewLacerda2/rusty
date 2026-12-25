use super::super::ssil::Drawn;
use super::super::{
    DepthPostpassPipelines, FacedPipeline, Facing, PrepassPipelines, PrimedPipelines,
    SsilPipelines, Targets, TransparentBlend, TransparentPipelines, VelocityPipelines,
};
use super::SurfaceShaders;
use crate::passes::overdraw::{Count, Counting};

/// A batch the prepass leaves out (`BatchKey::in_prepass`: an unlit solid) keeps the depth-writing
/// pipeline.
#[derive(Clone, Copy)]
pub(crate) enum SolidPass<'a> {
    Prepass(&'a PrepassPipelines),
    Opaque(&'a FacedPipeline, Option<&'a PrimedPipelines>),
    Velocity(&'a VelocityPipelines, Option<&'a PrimedPipelines>, bool),
    /// `Opaque` or `Velocity` for a camera running SSIL.
    Ssil(&'a SsilPipelines, Drawn),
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
        match self {
            Self::Prepass(_) => None,
            Self::Opaque(all, _) => Some(Self::Opaque(all, None)),
            Self::Velocity(all, _, ssr) => Some(Self::Velocity(all, None, ssr)),
            Self::Ssil(all, (targets, _)) => Some(Self::Ssil(all, (targets, false))),
            other => Some(other),
        }
    }

    pub(crate) fn primed(self) -> bool {
        matches!(
            self,
            Self::Opaque(_, Some(_)) | Self::Velocity(_, Some(_), _) | Self::Ssil(_, (_, true))
        )
    }

    /// What SSIL would draw this pass's batch with, were it on.
    fn ssil_twin(self, primed: bool) -> Option<Drawn> {
        let targets = match self {
            Self::Opaque(..) => Targets::Colour,
            Self::Velocity(_, _, ssr) => Targets::of(true, ssr),
            _ => return None,
        };
        Some((targets, primed && self.primed()))
    }
}

impl SurfaceShaders {
    pub(crate) fn pick<'a>(
        &'a self,
        pass: SolidPass<'a>,
        id: usize,
        primed: bool,
        blend: TransparentBlend,
        facing: Facing,
    ) -> &'a wgpu::RenderPipeline {
        let variant = self.get(id);
        if let (true, Some(v), Some(twin)) = (self.warm, variant, pass.ssil_twin(primed)) {
            self.ssil_twins.follow(&v.ssil, twin, facing);
        }
        match pass {
            SolidPass::Prepass(standard) => self
                .cut(id)
                .map_or(&standard.clip, |c| &c.prepass)
                .get(facing),
            SolidPass::Opaque(_, Some(p)) if primed => variant
                .map_or(&p.forward, |v| &v.primed.forward)
                .get(facing),
            SolidPass::Opaque(standard, _) => variant.map_or(standard, |v| &v.forward).get(facing),
            SolidPass::Velocity(_, Some(p), ssr) if primed => variant
                .map_or(&p.velocity, |v| &v.primed.velocity)
                .get(ssr, facing),
            SolidPass::Velocity(standard, _, ssr) => {
                variant.map_or(standard, |v| &v.velocity).get(ssr, facing)
            }
            SolidPass::Ssil(standard, (targets, prepass)) => variant
                .map_or(standard, |v| &v.ssil)
                .get((targets, prepass && primed), facing),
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
