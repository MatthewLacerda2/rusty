use super::{Access, FrameResource};

/// Every break of one camera's stages: a read with no earlier writer outside `inputs`,
/// or an upload after an earlier stage of its recording touched the resource. A recording
/// ends at a stage `flushes_after` names, and at each camera.
pub(crate) fn check(
    stages: &[(&str, Access)],
    inputs: &[FrameResource],
    flushes_after: impl Fn(&str) -> bool,
) -> Vec<String> {
    let mut broken = Vec::new();
    let mut recording = 0;
    for (at, (name, access)) in stages.iter().enumerate() {
        for &resource in access.reads {
            let written = stages[..at]
                .iter()
                .any(|(_, a)| a.writes.contains(&resource) || a.uploads.contains(&resource));
            if !written && !inputs.contains(&resource) {
                broken.push(unwritten(name, resource));
            }
        }
        for &resource in access.uploads {
            let touched = |(_, a): &&(&str, Access)| {
                a.reads.contains(&resource) || a.writes.contains(&resource)
            };
            if let Some((earlier, _)) = stages[recording..at].iter().find(touched) {
                broken.push(unflushed(earlier, name, resource));
            }
        }
        if flushes_after(name) {
            recording = at + 1;
        }
    }
    broken
}

fn unwritten(stage: &str, resource: FrameResource) -> String {
    format!(
        "camera stage `{stage}` reads {resource:?}, which no earlier stage writes and which \
         is no frame input: move `{stage}` after the stage that writes it, or list it in \
         `FRAME_INPUTS` when the frame writes it before the cameras"
    )
}

fn unflushed(earlier: &str, later: &str, resource: FrameResource) -> String {
    format!(
        "camera stage `{later}` uploads {resource:?} after `{earlier}` touched it in the \
         same recording: the upload lands at the submit, so `{earlier}` sees `{later}`'s \
         bytes. Move `{later}` before `{earlier}`, flush between them (`EARLY_FLUSHES`), or \
         give `{later}` a resource of its own (or record the change in the encoder, as \
         `draw::camera::buffer` does)"
    )
}
