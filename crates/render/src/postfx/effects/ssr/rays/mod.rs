//! SSR's *Mixed* tracing (HDRP's): the march's misses traced against the scene and
//! merged into its hits (`postfx/ssr_rays.wgsl`), and the translucents' rays (`transparent`).
//! Nothing here exists under `RayMarching`; what a hit reads is `rays::shade`'s.

mod cached;
mod pass;
mod targets;
pub(crate) mod transparent;

pub(super) use cached::{fit_rays, remove_rays};
pub(crate) use pass::{trace_and_merge, RayGroups, RayPasses};
pub(crate) use targets::{ray_size, RayTargets};

use crate::postfx::params::PostSource;
#[cfg(test)]
use crate::postfx::PostFx;
use rusty_components::SsrTracing;
use rusty_core::settings::GraphicsSettings;

pub(crate) fn traces(post: PostSource, graphics: GraphicsSettings, full: bool) -> bool {
    let mixed = post
        .volume
        .is_some_and(|vc| vc.ssr.tracing == SsrTracing::Mixed);
    mixed && super::ssr_enabled(post, graphics, full)
}

/// Whether its rays hit the moving objects too.
pub(crate) fn hits_movers(post: PostSource, graphics: GraphicsSettings) -> bool {
    let ssr = post.volume.map(|vc| &vc.ssr);
    traces(post, graphics, true)
        && ssr.is_some_and(|ssr| super::march(ssr, graphics).trace_dynamic_objects)
}

/// Its textures, or a group over them.
#[cfg(test)]
pub(crate) fn holds_transparent_rays(pfx: &PostFx) -> bool {
    let groups = pfx.targets.get::<cached::CachedGroups>();
    pfx.targets.get::<transparent::TransparentRays>().is_some()
        || groups.is_some_and(|g| g.transparent.is_held() || g.bent.is_held())
}

#[cfg(test)]
pub(crate) fn holds_cached_rays(pfx: &PostFx) -> bool {
    pfx.targets.get::<cached::CachedGroups>().is_some()
}
