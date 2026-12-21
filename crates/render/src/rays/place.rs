//! Writes in place: a mover's new mesh tree past the static top's slot, the moving top after;
//! a buffer short of room grows by a GPU copy.

use super::build::Node;
use super::gpu::{fits, groups, limit, Gpu, GpuTree, Refused, NODE, STORAGE};
use super::mesh::{MeshTree, Tri, TriUv};
use super::top::{self, Bases, Header, Instance, Placed, NONE};
use crate::gpu::ops::{CountedEncoder as _, CountedQueue as _};
use crate::scene::MeshHandle;

fn write<T: bytemuck::Pod>(queue: &wgpu::Queue, b: &wgpu::Buffer, at: u32, items: &[T]) {
    if !items.is_empty() {
        let offset = std::mem::size_of::<T>() as u64 * u64::from(at);
        queue.counted_write_buffer(b, offset, bytemuck::cast_slice(items));
    }
}

#[derive(Clone, Copy, Debug)]
struct Need {
    nodes: u32,
    tris: u32,
    instances: u32,
    faces: u32,
}

impl GpuTree {
    /// The moving top left to write; `Ok(false)` past its slot.
    pub(super) fn top(&mut self, gpu: Gpu, placed: &[Placed]) -> Result<bool, Refused> {
        let (first, end) = self.slot;
        let at = Bases {
            node: first,
            ..Bases::default()
        };
        let statics = top::top(&self.roots, placed, at);
        let past = statics.end(at);
        let appended = self.after.node > end;
        if past.node > end && appended {
            return Ok(false);
        }
        let end = end.max(past.node);
        let need = Need {
            nodes: end,
            tris: self.tris_used,
            instances: past.instance,
            faces: past.face,
        };
        self.grow(gpu, need)?;
        let queue = gpu.1;
        write(queue, &self.nodes, first, &statics.nodes);
        write(queue, &self.instances, 0, &statics.instances);
        write(queue, &self.faces, 0, &statics.faces);
        self.header_value = Header {
            top: statics.root,
            instances: past.instance,
            moving: NONE,
            pad: 0,
        };
        let header = bytemuck::bytes_of(&self.header_value);
        queue.counted_write_buffer(&self.header, 0, header);
        self.slot.1 = end;
        let node = if appended { self.after.node } else { end };
        self.after = Bases { node, ..past };
        self.moving_written = false;
        Ok(true)
    }

    /// The growths it took.
    pub(super) fn moving(
        &mut self,
        gpu: Gpu,
        meshes: &[(MeshHandle, &MeshTree)],
        placed: &[Placed],
    ) -> Result<u32, Refused> {
        let (mut node, mut tri) = (self.after.node, self.tris_used);
        for &(handle, tree) in meshes {
            self.roots
                .insert(handle, tree.nodes.first().map(|n| (node, *n)));
            node += tree.nodes.len() as u32;
            tri += tree.tris.len() as u32;
        }
        let at = Bases { node, ..self.after };
        let moving = top::top(&self.roots, placed, at);
        let end = moving.end(at);
        let need = Need {
            nodes: end.node,
            tris: tri,
            instances: end.instance,
            faces: end.face,
        };
        let grown = self.grow(gpu, need)?;
        let queue = gpu.1;
        let (mut node, mut tri) = (self.after.node, self.tris_used);
        for &(_, tree) in meshes {
            let rebased: Vec<Node> = tree
                .nodes
                .iter()
                .map(|&n| Node {
                    first: n.first + if n.count == 0 { node } else { tri },
                    ..n
                })
                .collect();
            write(queue, &self.nodes, node, &rebased);
            write(queue, &self.tris, tri, &tree.tris);
            write(queue, &self.uvs, tri, &tree.uvs);
            node += tree.nodes.len() as u32;
            tri += tree.tris.len() as u32;
        }
        write(queue, &self.nodes, at.node, &moving.nodes);
        write(queue, &self.instances, at.instance, &moving.instances);
        write(queue, &self.faces, at.face, &moving.faces);
        let header = Header {
            instances: end.instance,
            moving: moving.root,
            ..self.header_value
        };
        queue.counted_write_buffer(&self.moving_header, 0, bytemuck::bytes_of(&header));
        (self.after.node, self.tris_used) = (at.node, tri);
        self.moving_written = true;
        Ok(grown)
    }

    /// 1 when one grew; refused, unchanged, past the limit.
    fn grow(&mut self, (device, queue, layout): Gpu, need: Need) -> Result<u32, Refused> {
        let limit = limit(device);
        let Self {
            nodes,
            tris,
            uvs,
            instances,
            faces,
            ..
        } = self;
        let mut short: Vec<(&'static str, &mut wgpu::Buffer, u64, u64)> = [
            ("nodes", nodes, NODE, need.nodes),
            ("triangles", tris, size::<Tri>(), need.tris),
            ("UVs", uvs, size::<TriUv>(), need.tris),
            ("instances", instances, size::<Instance>(), need.instances),
            ("faces", faces, 4, need.faces),
        ]
        .into_iter()
        .map(|(name, b, item, need)| (name, b, item, u64::from(need)))
        .filter(|(_, b, item, need)| b.size() < need * item)
        .collect();
        if short.is_empty() {
            return Ok(0);
        }
        let sizes: Vec<(&'static str, u64)> = short.iter().map(|s| (s.0, s.3 * s.2)).collect();
        fits(device, &sizes)?;
        let mut encoder = device.create_command_encoder(&Default::default());
        for (name, b, item, need) in &mut short {
            let grown = (*need + *need / 2).min(limit / *item) * *item;
            let made = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(name),
                size: grown,
                usage: STORAGE,
                mapped_at_creation: false,
            });
            encoder.counted_copy_buffer_to_buffer((b, 0), (&made, 0), b.size());
            **b = made;
        }
        queue.counted_submit(std::iter::once(encoder.finish()));
        let storage = [
            &self.nodes,
            &self.tris,
            &self.uvs,
            &self.instances,
            &self.faces,
        ];
        let headers = (&self.header, &self.moving_header);
        (self.group, self.moving_group) = groups(device, layout, headers, storage);
        Ok(1)
    }
}

fn size<T>() -> u64 {
    std::mem::size_of::<T>() as u64
}
