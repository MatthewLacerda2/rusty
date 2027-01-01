//! Every counted GPU call says here what it writes, and a check its caller opened may refuse it.
//! Debug builds only. Bind groups are unseen: a compute pass's storage writes never come here.

use std::cell::RefCell;

#[derive(Clone, Copy)]
pub enum Target<'a> {
    Buffer(&'a wgpu::Buffer),
    Texture(&'a wgpu::Texture),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Write,
    Upload,
}

/// What to panic with, when the write is not one the watched work may make.
pub type Check = Box<dyn Fn(Target, How) -> Option<String>>;

thread_local! {
    static OPEN: RefCell<Vec<Check>> = const { RefCell::new(Vec::new()) };
}

/// Watches until dropped; one opened inside another watches alone.
pub struct Watch {
    armed: bool,
}

/// `check` is made only in a debug build.
pub fn watch(check: impl FnOnce() -> Check) -> Watch {
    if !cfg!(debug_assertions) {
        return Watch { armed: false };
    }
    let check = check();
    OPEN.with(|o| o.borrow_mut().push(check));
    Watch { armed: true }
}

impl Drop for Watch {
    fn drop(&mut self) {
        if self.armed {
            OPEN.with(|o| o.borrow_mut().pop());
        }
    }
}

pub(super) fn note(target: Target, how: How) {
    if !cfg!(debug_assertions) {
        return;
    }
    let refused = OPEN.with(|o| o.borrow().last().and_then(|check| check(target, how)));
    if let Some(message) = refused {
        panic!("{message}");
    }
}

pub(super) fn note_attachments(desc: &wgpu::RenderPassDescriptor<'_>) {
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
