//! Writes in place: the meshes that join, each at its own items, then the top that places them;
//! a buffer short of room grows by a GPU copy.

use super::{limit, size, storage, Gpu, GpuTree, Need, NODE};
use crate::gpu::ops::{CountedEncoder as _, CountedQueue as _};
use crate::rays::ahead::{Kept, Where};
use crate::rays::hardware::{Geometry, Path, Top};
use crate::rays::mesh::{Tri, TriUv};
use crate::rays::top::{self, Bases, Header, Instance, Place, Placed, Root, NONE};
use crate::scene::MeshHandle;
use rusty_components::mesh::MeshRevision;
use rusty_scene::SceneId;
use std::collections::BTreeMap;

pub(in crate::rays) type Others<'a> = &'a dyn Fn(Option<SceneId>) -> Option<&'a GpuTree>;

fn write<T: bytemuck::Pod>(queue: &wgpu::Queue, b: &wgpu::Buffer, at: u32, items: &[T]) {
    if !items.is_empty() {
        let offset = size::<T>() * u64::from(at);
        queue.counted_write_buffer(b, offset, bytemuck::cast_slice(items));
    }
}

impl GpuTree {
    /// The `meshes` it lacks, then one top; the statics' leaves the movers' to write. The
    /// growths it took; `None` when it must start over.
    pub(in crate::rays) fn place(
        &mut self,
        gpu: Gpu,
        (meshes, others): (&mut BTreeMap<MeshHandle, Kept>, Others),
        (which, placed): (Top, &[Placed]),
    ) -> Option<u32> {
        let new = |(&h, k): (&_, &Kept)| (!k.is_placed()).then_some((h, k.revision));
        let joined: Vec<(MeshHandle, MeshRevision)> = meshes.iter().filter_map(new).collect();
        for (mesh, _) in &joined {
            let extent = meshes.get(mesh)?.extent;
            let node = self.node_space.take(extent.nodes);
            let tri = self.tri_space.take(extent.tris);
            self.roots.insert(*mesh, Root::of(extent, node, tri));
        }
        let kept = &mut self.tops[which as usize];
        self.node_space.give(*kept);
        let room = top::room(placed);
        *kept = (self.node_space.take(room), room);
        let at = Bases {
            node: kept.0,
            ..match which {
                Top::Statics => Bases::default(),
                Top::Movers => self.after,
            }
        };
        let top = top::top(&self.roots, placed, at);
        let end = top.end(at);
        let need = Need {
            nodes: self.node_space.end(),
            tris: self.tri_space.end(),
            instances: end.instance,
            faces: end.face,
        };
        let grown = self.grow(gpu, need)?;
        self.join(gpu, (meshes, others), &joined)?;
        let queue = gpu.1;
        if self.path == Path::Shader {
            write(queue, &self.nodes, at.node, &top.nodes);
        }
        write(queue, &self.instances, at.instance, &top.instances);
        write(queue, &self.faces, at.face, &top.faces);
        self.head(queue, which, (top.root, end));
        self.build(gpu, &joined, (which, &top.places))?;
        Some(grown)
    }

    fn head(&mut self, queue: &wgpu::Queue, which: Top, (root, end): (u32, Bases)) {
        let write = |buffer, header: &Header| {
            queue.counted_write_buffer(buffer, 0, bytemuck::bytes_of(header));
        };
        match which {
            Top::Statics => {
                self.after = end;
                self.header_value = Header {
                    top: root,
                    instances: end.instance,
                    moving: NONE,
                    first: end.instance,
                };
                write(&self.header, &self.header_value);
                self.moving_written = self.still;
                if self.still {
                    write(&self.moving_header, &self.header_value);
                }
            }
            Top::Movers => {
                let header = Header {
                    instances: end.instance,
                    moving: root,
                    ..self.header_value
                };
                write(&self.moving_header, &header);
                (self.moving_written, self.still) = (true, root == NONE);
            }
        }
    }

    /// Each tree goes as it is written.
    fn join(
        &self,
        (device, queue, _): Gpu,
        (meshes, others): (&mut BTreeMap<MeshHandle, Kept>, Others),
        joined: &[(MeshHandle, MeshRevision)],
    ) -> Option<()> {
        let mut copies = None;
        for (mesh, _) in joined {
            let from = std::mem::replace(&mut meshes.get_mut(mesh)?.at, Where::Placed);
            let Some(root) = self.roots.get(mesh).copied().flatten() else {
                continue;
            };
            match from {
                Where::Tree(tree) => {
                    if self.path == Path::Shader {
                        let moved = tree.nodes.iter().map(|n| n.moved((root.at, root.tri)));
                        write(queue, &self.nodes, root.at, &moved.collect::<Vec<_>>());
                    }
                    write(queue, &self.tris, root.tri, &tree.tris);
                    write(queue, &self.uvs, root.tri, &tree.uvs);
                }
                Where::Copy(scene) => {
                    let other = others(scene)?;
                    let first = other.roots.get(mesh).copied().flatten()?.tri;
                    let copies = copies.get_or_insert_with(|| {
                        device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default())
                    });
                    let mut copy = |from, to, item: u64| {
                        let [from_at, to_at, n] =
                            [first, root.tri, root.tris].map(|i| u64::from(i) * item);
                        copies.counted_copy_buffer_to_buffer((from, from_at), (to, to_at), n);
                    };
                    copy(&other.tris, &self.tris, size::<Tri>());
                    copy(&other.uvs, &self.uvs, size::<TriUv>());
                }
                Where::Placed | Where::Lost => return None,
            }
        }
        if let Some(copies) = copies {
            queue.counted_submit(std::iter::once(copies.finish()));
        }
        Some(())
    }

    /// `None` when it must start over.
    pub(in crate::rays) fn compact(&mut self, gpu: Gpu) -> Option<()> {
        let Some(mut held) = self.hardware.take() else {
            return Some(());
        };
        let stepped = held.compact((gpu.0, gpu.1), &self.roots);
        gpu.2.held(stepped)?;
        self.hardware = Some(held);
        Some(())
    }

    /// The hardware's structures after the buffers; `None` once they fail, as the shader's
    /// walk has no nodes here.
    fn build(
        &mut self,
        gpu: Gpu,
        joined: &[(MeshHandle, MeshRevision)],
        top: (Top, &[Place]),
    ) -> Option<()> {
        let Some(mut held) = self.hardware.take() else {
            return Some(());
        };
        let geometry = Geometry {
            tris: &self.tris,
            roots: &self.roots,
            joined,
        };
        // A group binds both.
        let tops = match std::mem::replace(&mut self.built, true) {
            true => vec![top],
            false => vec![top, (Top::Movers, &[])],
        };
        let built = held.build((gpu.0, gpu.1), geometry, &tops);
        let grown = gpu.2.held(built)?;
        self.hardware = Some(held);
        if grown {
            self.regroup(gpu);
        }
        Some(())
    }

    /// 1 when one grew; `None`, unchanged, past the limit.
    fn grow(&mut self, gpu: Gpu, need: Need) -> Option<u32> {
        let (device, queue, _) = gpu;
        let path = self.path;
        let sizes = need.sizes(path);
        super::fits(device, &sizes).ok()?;
        let limit = limit(device);
        let Self {
            nodes,
            tris,
            uvs,
            instances,
            faces,
            ..
        } = self;
        let items = [NODE, size::<Tri>(), size::<TriUv>(), size::<Instance>(), 4];
        let short: Vec<_> = [nodes, tris, uvs, instances, faces]
            .into_iter()
            .zip(sizes.into_iter().zip(items))
            .filter(|(b, ((_, bytes), _))| b.size() < *bytes)
            .collect();
        if short.is_empty() {
            return Some(0);
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        for (b, ((name, bytes), item)) in short {
            let grown = (bytes + bytes / 4).min(limit) / item * item;
            let made = storage(device, path, (name, grown));
            encoder.counted_copy_buffer_to_buffer((b, 0), (&made, 0), b.size());
            *b = made;
        }
        queue.counted_submit(std::iter::once(encoder.finish()));
        self.regroup(gpu);
        Some(1)
    }
}
