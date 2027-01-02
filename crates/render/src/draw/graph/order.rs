use super::{Access, FrameResource};
use crate::draw::camera::passes::Declared;
use crate::draw::camera::{flushes_after, CAMERA_PASSES};
use crate::draw::frame::passes::{Cameras, FrameStage};
use crate::EarlyFlushes;

/// A frame or camera stage as the check walks it; `sends` ends a recording.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Step {
    pub list: &'static str,
    pub name: &'static str,
    pub access: Access,
    pub sends: bool,
}

/// Read as last frame left it, before this frame writes it.
fn history(resource: FrameResource) -> bool {
    matches!(
        resource,
        FrameResource::SsilSource | FrameResource::ParticleDepth
    )
}

/// Every read with no earlier writer (history aside), and every upload after an earlier
/// step of its recording touched the resource.
pub(crate) fn check(steps: &[Step]) -> Vec<String> {
    let mut broken = Vec::new();
    let mut recording = 0;
    for (at, step) in steps.iter().enumerate() {
        for &resource in step.access.reads {
            let written = steps[..at].iter().any(|s| {
                s.access.writes.contains(&resource) || s.access.uploads.contains(&resource)
            });
            if !written && !history(resource) {
                broken.push(unwritten(step, resource));
            }
        }
        for &resource in step.access.uploads {
            let touched = |s: &&Step| {
                s.access.reads.contains(&resource) || s.access.writes.contains(&resource)
            };
            if let Some(earlier) = steps[recording..at].iter().find(touched) {
                broken.push(unflushed(earlier, step, resource));
            }
        }
        if step.sends {
            recording = at + 1;
        }
    }
    broken
}

fn unwritten(step: &Step, resource: FrameResource) -> String {
    let (list, stage) = (step.list, step.name);
    format!(
        "stage `{stage}` of `{list}` reads {resource:?}, which no earlier stage writes: move \
         `{stage}` after the stage that writes it, declare that write in its row of \
         `FRAME_PASSES` or `CAMERA_PASSES`, or mark {resource:?} last frame's \
         (`draw::graph::order::history`) when it is read before this frame writes it"
    )
}

fn unflushed(earlier: &Step, later: &Step, resource: FrameResource) -> String {
    let (earlier, later) = (earlier.name, later.name);
    format!(
        "stage `{later}` uploads {resource:?} after `{earlier}` touched it in the same \
         recording: the upload lands at the submit, so `{earlier}` sees `{later}`'s bytes. \
         Move `{later}` before `{earlier}`, flush between them (`EARLY_FLUSHES`, or a frame \
         stage that `sends`), or give `{later}` a resource of its own (or record the change \
         in the encoder, as `draw::camera::buffer` does)"
    )
}

/// `frame` with the camera stages spliced in where they run; the texture cameras' only
/// when `textures`, so their writes never meet a screen camera's read.
pub(crate) fn steps(
    (list, frame): (&'static str, &[FrameStage]),
    textures: bool,
    flushes: EarlyFlushes,
) -> Vec<Step> {
    let mut steps = Vec::new();
    for stage in frame {
        let (name, access) = (stage.name, stage.access);
        steps.push(Step {
            list,
            name,
            access,
            sends: false,
        });
        let runs = match stage.cameras {
            Cameras::None => false,
            Cameras::Texture => textures,
            Cameras::Screen => true,
        };
        if runs {
            for c in CAMERA_PASSES {
                match c.declared {
                    Declared::Row(access) => steps.push(Step {
                        list: "CAMERA_PASSES",
                        name: c.name,
                        access,
                        sends: false,
                    }),
                    Declared::Chain => steps.extend(chain_steps()),
                }
                let last = steps.last_mut().expect("pushed above");
                last.sends = flushes_after(flushes, c.name);
            }
        }
        let last = steps.last_mut().expect("pushed above");
        last.sends |= stage.sends || (runs && stage.cameras == Cameras::Texture);
    }
    steps
}

/// The post chain's steps (`postfx::effects::declared`).
pub(crate) fn chain_steps() -> impl Iterator<Item = Step> {
    (crate::postfx::effects::all().chain())
        .iter()
        .map(|s| Step {
            list: s.list,
            name: s.name,
            access: Access {
                reads: &s.reads,
                writes: &s.writes,
                uploads: &[],
            },
            sends: false,
        })
}
