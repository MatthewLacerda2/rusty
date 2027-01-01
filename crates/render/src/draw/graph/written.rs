//! Debug builds panic when a counted GPU call (`gpu::ops`) writes an object tagged with a
//! resource the running stage does not declare. Bind groups are unseen: compute storage
//! writes and all reads rest on the declarations.

use super::{Access, FrameResource};
use crate::gpu::ops::written::{self, How, Target, Watch};

pub(crate) enum Object {
    Buffer(wgpu::Buffer),
    Texture(wgpu::Texture),
}

impl Object {
    fn is(&self, target: Target) -> bool {
        match (self, target) {
            (Object::Buffer(a), Target::Buffer(b)) => a == b,
            (Object::Texture(a), Target::Texture(b)) => a == b,
            _ => false,
        }
    }
}

struct Open {
    list: &'static str,
    stage: &'static str,
    access: Access,
    tags: Vec<(Object, FrameResource)>,
}

/// Watches until dropped; a render inside a stage watches its own. `tags` runs only in a debug
/// build; `list` names the stage's list (`FRAME_PASSES`, `CAMERA_PASSES`).
pub(crate) fn watch(
    (list, stage): (&'static str, &'static str),
    access: Access,
    tags: impl FnOnce() -> Vec<(Object, FrameResource)>,
) -> Watch {
    written::watch(|| {
        let open = Open {
            list,
            stage,
            access,
            tags: tags(),
        };
        Box::new(move |target, how| open.undeclared(target, how))
    })
}

impl Open {
    fn undeclared(&self, target: Target, how: How) -> Option<String> {
        let declared = match how {
            How::Write => self.access.writes,
            How::Upload => self.access.uploads,
        };
        let tagged: Vec<FrameResource> = (self.tags.iter())
            .filter(|(object, _)| object.is(target))
            .map(|(_, resource)| *resource)
            .collect();
        let first = *tagged.first()?;
        (!tagged.iter().any(|r| declared.contains(r))).then(|| message(self, first, how))
    }
}

fn message(open: &Open, resource: FrameResource, how: How) -> String {
    let (list, stage) = (open.list, open.stage);
    let (did, field) = match how {
        How::Write => ("wrote", "writes"),
        How::Upload => ("uploaded (a queue write, landing at the submit)", "uploads"),
    };
    format!(
        "stage `{stage}` {did} {resource:?}, which its row in `{list}` does not list under \
         `{field}`: add it there (the order check then holds it, \
         `draw::graph::order`), or write the stage's own scratch instead"
    )
}

#[cfg(test)]
#[path = "written_tests.rs"]
mod tests;
