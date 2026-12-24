//! A bake's surface shaders, drawn once on a headless renderer before anything is traced.

use rusty_lighting::lightmap::UnreadScene;
use rusty_render::Renderer;
use rusty_scene::Scene;

/// On the `lent` renderer, else one of its own: a scene without a surface shader asks for none.
pub(super) fn painted(
    scene: &Scene,
    unread: UnreadScene,
    lent: Option<&mut Renderer>,
) -> UnreadScene {
    match lent {
        Some(renderer) => unread.painted(|sheets| Some(renderer.draw_meta(scene, sheets))),
        None => painted_keeping(scene, unread, &mut None),
    }
}

/// On the renderer `kept` holds, made at the first surface shader: one for a run of scenes.
pub(super) fn painted_keeping(
    scene: &Scene,
    unread: UnreadScene,
    kept: &mut Option<Renderer>,
) -> UnreadScene {
    unread.painted(|sheets| {
        if kept.is_none() {
            *kept = pollster::block_on(Renderer::new_headless(64, 64));
        }
        let Some(renderer) = kept else {
            log::warn!(
                "[Bake] no GPU/software adapter available: surface shaders bake as their \
                 materials' own colours"
            );
            return None;
        };
        Some(renderer.draw_meta(scene, sheets))
    })
}

#[cfg(test)]
#[path = "paint_gpu_tests.rs"]
mod gpu_tests;
