//! The last step of Generate Lighting, for a scene that has sound paths.

use super::outcome::{done, fail};
use super::Step;
use rusty_dev::bake::sound::SoundBakeJob;
use rusty_navigation::NavigationGraph;
use rusty_scene::Scene;
use rusty_script::scripting::ConsoleLogs;

/// `ended`: the lighting's summary, and whether the scene needs a full save.
pub(super) fn start(
    step: &mut Step,
    scene: &mut Scene,
    log: &mut ConsoleLogs,
    nav: &NavigationGraph,
    (summary, needs_save): (String, bool),
) -> Option<bool> {
    let Step::Occlusion { path, .. } = step else {
        return None;
    };
    match SoundBakeJob::start(scene, Some(nav)) {
        Ok(job) => {
            *step = Step::Sound {
                job,
                path: std::mem::take(path),
                summary,
                needs_save,
            };
            None
        }
        Err(e) => fail(scene, log, e, needs_save),
    }
}

pub(super) fn advance(step: &mut Step, scene: &mut Scene, log: &mut ConsoleLogs) -> Option<bool> {
    let Step::Sound {
        job,
        path,
        summary,
        needs_save,
    } = step
    else {
        return None;
    };
    match job.poll(scene, path)? {
        Ok(sound) => {
            log.info(format!("[Audio] {}", sound.summary()));
            Some(done(scene, log, std::mem::take(summary), *needs_save))
        }
        Err(e) => fail(scene, log, e, *needs_save),
    }
}
