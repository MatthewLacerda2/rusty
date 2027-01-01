use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{Mat4, Vec3};

use super::build::{build, transform_aabb, Leaf, Node, INSTANCES};
use super::hardware::Worn;
use super::mesh::{Extent, Runs};
use crate::MeshKey;

pub const NONE: u32 = u32::MAX;
/// `rt/tree.wgsl`'s `RT_MORE`.
pub const MORE: u32 = 1 << 31;
/// `rt/tree.wgsl`'s `RT_CASTS_NONE`.
pub const CASTS_NONE: u32 = 1 << 30;
/// `rt/tree.wgsl`'s `RT_UNSEEN`.
pub const UNSEEN: u32 = 1 << 29;

thread_local! {
    /// A test hook: several a top leaf.
    #[doc(hidden)]
    pub static TOP_LEAF: std::cell::Cell<Option<Leaf>> = const { std::cell::Cell::new(None) };
}

fn top_leaf() -> Leaf {
    TOP_LEAF.get().unwrap_or(INSTANCES)
}

/// Its world-to-local rows, its mesh's root node, its object slot and its runs'
/// [`face`](crate::face) words; `runs` carries [`MORE`] when the next instance shares its leaf,
/// and [`CASTS_NONE`] when no shadow ray meets it, [`UNSEEN`] when only one does.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Instance {
    pub to_local: [[f32; 4]; 3],
    pub root: u32,
    pub slot: u32,
    pub faces: u32,
    pub runs: u32,
}

/// Each top's root, or [`NONE`]; `first`, the moving top's first instance.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Header {
    pub top: u32,
    pub instances: u32,
    pub moving: u32,
    pub first: u32,
}

impl Header {
    /// Every ray misses it.
    pub const EMPTY: Self = Self {
        top: NONE,
        instances: 0,
        moving: NONE,
        first: 0,
    };
}

/// An object rays meet.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub mesh: MeshKey,
    pub world: Mat4,
    /// What a hit names it by.
    pub slot: u32,
    /// Its runs' [`face`](crate::face) words.
    pub faces: Vec<u32>,
    /// To a shadow ray.
    pub casts: bool,
    /// To others.
    pub seen: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Bases {
    pub(crate) node: u32,
    pub(crate) instance: u32,
    pub(crate) face: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Root {
    /// `node`'s index.
    pub(crate) at: u32,
    pub(crate) node: Node,
    pub(crate) nodes: u32,
    pub(crate) tri: u32,
    pub(crate) tris: u32,
    pub(crate) runs: Arc<Runs>,
}

impl Root {
    pub(crate) fn of(extent: Extent, at: u32, tri: u32) -> Option<Self> {
        extent.root.map(|node| Self {
            at,
            node,
            nodes: extent.nodes,
            tri,
            tris: extent.tris,
            runs: extent.runs,
        })
    }
}

pub(crate) type Roots = BTreeMap<MeshKey, Option<Root>>;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Place {
    pub(crate) worn: Worn,
    pub(crate) world: Mat4,
    pub(crate) casts: bool,
    pub(crate) seen: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Top {
    pub(crate) root: u32,
    pub(crate) nodes: Vec<Node>,
    pub(crate) instances: Vec<Instance>,
    pub(crate) faces: Vec<u32>,
    /// In `instances`' order.
    pub(crate) places: Vec<Place>,
}

impl Top {
    fn empty() -> Self {
        Self {
            root: NONE,
            ..Self::default()
        }
    }

    pub(crate) fn end(&self, at: Bases) -> Bases {
        Bases {
            node: at.node + self.nodes.len() as u32,
            instance: at.instance + self.instances.len() as u32,
            face: at.face + self.faces.len() as u32,
        }
    }
}

/// The nodes its top takes at most.
pub(crate) fn room(placed: &[Placed]) -> u32 {
    placed.len() as u32 * 2
}

pub(crate) fn top(roots: &Roots, placed: &[Placed], at: Bases) -> Top {
    let (mut instances, mut bounds, mut faces) = (Vec::new(), Vec::new(), Vec::new());
    let mut places = Vec::new();
    for o in placed {
        let Some(Some(root)) = roots.get(&o.mesh) else {
            continue;
        };
        let (instance, bound) = instance(o, root, at.face + faces.len() as u32);
        places.push(Place {
            worn: Worn::of(o.mesh, &root.runs, &o.faces),
            world: o.world,
            casts: o.casts,
            seen: o.seen,
        });
        instances.push(instance);
        bounds.push(bound);
        faces.extend_from_slice(&o.faces);
    }
    if instances.is_empty() {
        return Top::empty();
    }
    let (tree, order) = build(&bounds, top_leaf());
    let nodes = tree.iter().map(|n| n.moved((at.node, at.instance)));
    let mut instances: Vec<Instance> = order.iter().map(|&i| instances[i as usize]).collect();
    let places = order.iter().map(|&i| places[i as usize].clone()).collect();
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

fn instance(o: &Placed, root: &Root, faces: u32) -> (Instance, (Vec3, Vec3)) {
    let (lo, hi) = (
        Vec3::from_array(root.node.lo),
        Vec3::from_array(root.node.hi),
    );
    let rows = o.world.inverse().transpose();
    let casts = if o.casts { 0 } else { CASTS_NONE };
    let seen = if o.seen { 0 } else { UNSEEN };
    let instance = Instance {
        to_local: [rows.x_axis, rows.y_axis, rows.z_axis].map(|r| r.to_array()),
        root: root.at,
        slot: o.slot,
        faces,
        runs: o.faces.len() as u32 | casts | seen,
    };
    (instance, transform_aabb(lo, hi, o.world))
}
