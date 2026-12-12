//! Debug builds panic when a counted GPU call (`gpu::ops`) writes an object tagged with a
//! resource the running stage does not declare. Bind groups are unseen: compute storage
//! writes and all reads rest on the declarations.

use super::{Access, FrameResource};
use std::cell::RefCell;

pub(crate) enum Object {
    Buffer(wgpu::Buffer),
    Texture(wgpu::Texture),
}

#[derive(Clone, Copy)]
pub(crate) enum Target<'a> {
    Buffer(&'a wgpu::Buffer),
    Texture(&'a wgpu::Texture),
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum How {
    Write,
    Upload,
}

struct Open {
    list: &'static str,
    stage: &'static str,
    access: Access,
    tags: Vec<(Object, FrameResource)>,
}

thread_local! {
    static OPEN: RefCell<Vec<Open>> = const { RefCell::new(Vec::new()) };
}

/// Watches until dropped; a render inside a stage watches its own.
pub(crate) struct Watch {
    armed: bool,
}

/// `tags` runs only in a debug build; `list` names the stage's list (`FRAME_PASSES`,
/// `CAMERA_PASSES`).
pub(crate) fn watch(
    (list, stage): (&'static str, &'static str),
    access: Access,
    tags: impl FnOnce() -> Vec<(Object, FrameResource)>,
) -> Watch {
    if !cfg!(debug_assertions) {
        return Watch { armed: false };
    }
    let tags = tags();
    OPEN.with(|o| {
        o.borrow_mut().push(Open {
            list,
            stage,
            access,
            tags,
        })
    });
    Watch { armed: true }
}

impl Drop for Watch {
    fn drop(&mut self) {
        if self.armed {
            OPEN.with(|o| o.borrow_mut().pop());
        }
    }
}

pub(crate) fn note(target: Target, how: How) {
    if !cfg!(debug_assertions) {
        return;
    }
    let undeclared = OPEN.with(|o| {
        let o = o.borrow();
        let open = o.last()?;
        let declared = match how {
            How::Write => open.access.writes,
            How::Upload => open.access.uploads,
        };
        let tagged: Vec<FrameResource> = (open.tags.iter())
            .filter(|(object, _)| object.is(target))
            .map(|(_, resource)| *resource)
            .collect();
        let first = *tagged.first()?;
        (!tagged.iter().any(|r| declared.contains(r))).then(|| message(open, first, how))
    });
    if let Some(message) = undeclared {
        panic!("{message}");
    }
}

pub(crate) fn note_attachments(desc: &wgpu::RenderPassDescriptor<'_>) {
    let stored = |store| store == wgpu::StoreOp::Store;
    for colour in desc.color_attachments.iter().flatten() {
        if stored(colour.ops.store) {
            note(Target::Texture(colour.view.texture()), How::Write);
        }
        if let Some(resolve) = colour.resolve_target {
            note(Target::Texture(resolve.texture()), How::Write);
        }
    }
    if let Some(depth) = &desc.depth_stencil_attachment {
        let ops = [
            depth.depth_ops.map(|o| o.store),
            depth.stencil_ops.map(|o| o.store),
        ];
        if ops.into_iter().flatten().any(stored) {
            note(Target::Texture(depth.view.texture()), How::Write);
        }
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
