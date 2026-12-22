use std::collections::BTreeMap;

use glam::{Mat4, Vec3};

use super::build::{build, Leaf, Node, INSTANCES};
use super::mesh::{MeshTree, Tri, TriUv};
use crate::frustum::transform_aabb;
use crate::scene::{MeshHandle, RenderObject};
use rusty_components::RenderFace;

pub(crate) const NONE: u32 = u32::MAX;
/// `rt/trace.wgsl`'s `RT_MORE`.
pub(crate) const MORE: u32 = 1 << 31;

#[cfg(test)]
thread_local! {
    /// Several a top leaf.
    pub(super) static TOP_LEAF: std::cell::Cell<Option<Leaf>> = const { std::cell::Cell::new(None) };
}

fn top_leaf() -> Leaf {
    #[cfg(test)]
    if let Some(leaf) = TOP_LEAF.get() {
        return leaf;
    }
    INSTANCES
}

/// A face word: its material's cull mode, then a traced run's material record slot.
pub(crate) mod face {
    pub const SKIP: u32 = 0;
    pub const FRONT: u32 = 1;
    pub const BACK: u32 = 2;
    pub const BOTH: u32 = 3;
    pub const RECORD_SHIFT: u32 = 2;
}

/// A static object in the top tree: its world-to-local rows, its mesh's root node, its
/// object slot, and its runs' [`face`] codes in `faces`; `runs` carries [`MORE`] when
/// the next instance shares its leaf.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Instance {
    pub to_local: [[f32; 4]; 3],
    pub root: u32,
    pub slot: u32,
    pub faces: u32,
    pub runs: u32,
}

/// Each top's root, or [`NONE`]; `first`, the moving top's first instance.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Header {
    pub top: u32,
    pub instances: u32,
    pub moving: u32,
    pub first: u32,
}

/// The meshes' nodes, the static top's, the moving top's.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Packed {
    pub header: Header,
    pub nodes: Vec<Node>,
    pub tris: Vec<Tri>,
    pub uvs: Vec<TriUv>,
    pub instances: Vec<Instance>,
    pub faces: Vec<u32>,
}

impl Packed {
    /// A tree holding nothing, which every ray misses.
    pub(crate) fn empty() -> Self {
        let header = Header {
            top: NONE,
            moving: NONE,
            ..Header::default()
        };
        Self {
            header,
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Placed {
    pub mesh: MeshHandle,
    pub world: Mat4,
    pub slot: u32,
    pub faces: Vec<u32>,
}

impl Placed {
    pub(crate) fn of(object: &RenderObject) -> Option<Self> {
        let faces: Vec<u32> = object.slots.iter().map(slot_face).collect();
        let traced = faces.iter().any(|&f| f != face::SKIP);
        let inverse = object.world.inverse();
        (traced && inverse.is_finite()).then_some(Self {
            mesh: object.mesh,
            world: object.world,
            slot: object.slot,
            faces,
        })
    }
}

fn slot_face(slot: &crate::scene::SlotDraw) -> u32 {
    if slot.transparent || slot.clip.is_some() {
        return face::SKIP;
    }
    let code = match slot.face {
        RenderFace::Front => face::FRONT,
        RenderFace::Back => face::BACK,
        RenderFace::Both => face::BOTH,
    };
    code | slot.key.record << face::RECORD_SHIFT
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Bases {
    pub node: u32,
    pub instance: u32,
    pub face: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Root {
    /// `node`'s index.
    pub at: u32,
    pub node: Node,
    pub tri: u32,
    pub tris: u32,
}

impl Root {
    pub(crate) fn of(tree: &MeshTree, at: u32, tri: u32) -> Option<Self> {
        tree.nodes.first().map(|&node| Self {
            at,
            node,
            tri,
            tris: tree.tris.len() as u32,
        })
    }
}

pub(crate) type Roots = BTreeMap<MeshHandle, Option<Root>>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    pub mesh: MeshHandle,
    pub world: Mat4,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Top {
    pub root: u32,
    pub nodes: Vec<Node>,
    pub instances: Vec<Instance>,
    pub faces: Vec<u32>,
    /// In `instances`' order.
    pub places: Vec<Place>,
}

impl Top {
    pub(crate) fn end(&self, at: Bases) -> Bases {
        Bases {
            node: at.node + self.nodes.len() as u32,
            instance: at.instance + self.instances.len() as u32,
            face: at.face + self.faces.len() as u32,
        }
    }
}

/// And the node count.
pub(crate) fn roots<'a>(meshes: impl Iterator<Item = (MeshHandle, &'a MeshTree)>) -> (Roots, u32) {
    let mut roots = Roots::new();
    let (mut node_base, mut tri_base) = (0, 0);
    for (handle, tree) in meshes {
        roots.insert(handle, Root::of(tree, node_base, tri_base));
        node_base += tree.nodes.len() as u32;
        tri_base += tree.tris.len() as u32;
    }
    (roots, node_base)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Layout {
    pub geometry: u32,
    pub moving: Bases,
}

/// Without `whole`, only the tops' nodes and no triangle.
pub(crate) fn pack<'a>(
    meshes: impl Iterator<Item = (MeshHandle, &'a MeshTree)> + Clone,
    (placed, moving): (&[Placed], &[Placed]),
    whole: bool,
) -> (Packed, Layout, [Vec<Place>; 2]) {
    let mut p = Packed::default();
    let (roots, geometry) = roots(meshes.clone());
    if whole {
        let (mut node_base, mut tri_base) = (0, 0);
        for (_, tree) in meshes {
            let rebased = tree.nodes.iter().map(|&n| Node {
                first: n.first + if n.count == 0 { node_base } else { tri_base },
                ..n
            });
            p.nodes.extend(rebased);
            p.tris.extend_from_slice(&tree.tris);
            p.uvs.extend_from_slice(&tree.uvs);
            node_base += tree.nodes.len() as u32;
            tri_base += tree.tris.len() as u32;
        }
    }
    let at = Bases {
        node: geometry,
        ..Bases::default()
    };
    let statics = top(&roots, placed, at);
    let after = statics.end(at);
    let moving = top(&roots, moving, after);
    p.header = Header {
        top: statics.root,
        instances: after.instance + moving.instances.len() as u32,
        moving: moving.root,
        first: after.instance,
    };
    let places = [statics, moving].map(|t| {
        p.nodes.extend(t.nodes);
        p.instances.extend(t.instances);
        p.faces.extend(t.faces);
        t.places
    });
    let layout = Layout {
        geometry,
        moving: after,
    };
    (p, layout, places)
}

pub(crate) fn top(roots: &Roots, placed: &[Placed], at: Bases) -> Top {
    let (mut instances, mut bounds, mut faces) = (Vec::new(), Vec::new(), Vec::new());
    let mut places = Vec::new();
    for o in placed {
        let Some(&Some(root)) = roots.get(&o.mesh) else {
            continue;
        };
        let (instance, bound) = instance(o, root, at.face + faces.len() as u32);
        places.push(Place {
            mesh: o.mesh,
            world: o.world,
        });
        instances.push(instance);
        bounds.push(bound);
        faces.extend_from_slice(&o.faces);
    }
    if instances.is_empty() {
        let root = NONE;
        return Top {
            root,
            ..Top::default()
        };
    }
    let (tree, order) = build(&bounds, top_leaf());
    let nodes = tree.iter().map(|&n| Node {
        first: n.first + if n.count == 0 { at.node } else { at.instance },
        ..n
    });
    let mut instances: Vec<Instance> = order.iter().map(|&i| instances[i as usize]).collect();
    let places = order.iter().map(|&i| places[i as usize]).collect();
    for leaf in tree.iter().filter(|n| n.count > 1) {
        let followed = leaf.first as usize..(leaf.first + leaf.count - 1) as usize;
        instances[followed].iter_mut().for_each(|i| i.runs |= MORE);
    }
    Top {
        root: at.node,
        nodes: nodes.collect(),
        instances,
        faces,
        places,
    }
}

fn instance(o: &Placed, root: Root, faces: u32) -> (Instance, (Vec3, Vec3)) {
    let (lo, hi) = (
        Vec3::from_array(root.node.lo),
        Vec3::from_array(root.node.hi),
    );
    let rows = o.world.inverse().transpose();
    let instance = Instance {
        to_local: [rows.x_axis, rows.y_axis, rows.z_axis].map(|r| r.to_array()),
        root: root.at,
        slot: o.slot,
        faces,
        runs: o.faces.len() as u32,
    };
    (instance, transform_aabb(lo, hi, o.world))
}
