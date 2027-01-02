//! The tree as arrays, for the CPU's walk: a scene keeps no mesh tree once the GPU holds it, so
//! each is built again from its mesh.

use std::collections::BTreeMap;

use super::build::Node;
use super::mesh::{MeshTree, Tri, TriUv};
use super::top::{self, Bases, Header, Instance, Placed, Root, Roots};
use crate::{MeshKey, RayTree};

/// As the buffers hold it, what they hold for no mesh left zero.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Packed {
    pub header: Header,
    pub nodes: Vec<Node>,
    pub tris: Vec<Tri>,
    pub uvs: Vec<TriUv>,
    pub instances: Vec<Instance>,
    pub faces: Vec<u32>,
}

pub(crate) type Trees = BTreeMap<MeshKey, MeshTree>;

/// Each mesh after the last, and the nodes they take.
pub(crate) fn in_order(trees: &Trees) -> (Roots, u32) {
    let (mut node, mut tri) = (0, 0);
    let roots = trees.iter().map(|(&mesh, tree)| {
        let extent = tree.extent();
        let root = Root::of(extent.clone(), node, tri);
        (node, tri) = (node + extent.nodes, tri + extent.tris);
        (mesh, root)
    });
    let roots = roots.collect();
    (roots, node)
}

fn put<T: Copy + Default>(all: &mut Vec<T>, at: u32, items: impl ExactSizeIterator<Item = T>) {
    let at = at as usize;
    all.resize(all.len().max(at + items.len()), T::default());
    all[at..].iter_mut().zip(items).for_each(|(a, i)| *a = i);
}

/// The static top and the moving one, each from its first node.
pub(crate) fn pack(trees: &Trees, roots: &Roots, tops: [(u32, &[Placed]); 2]) -> Packed {
    let mut p = Packed::default();
    for (mesh, tree) in trees {
        let Some(Some(root)) = roots.get(mesh) else {
            continue;
        };
        let nodes = tree.nodes.iter().map(|n| n.moved((root.at, root.tri)));
        put(&mut p.nodes, root.at, nodes);
        put(&mut p.tris, root.tri, tree.tris.iter().copied());
        put(&mut p.uvs, root.tri, tree.uvs.iter().copied());
    }
    let mut at = Bases::default();
    let mut add = |(node, placed)| {
        at.node = node;
        let top = top::top(roots, placed, at);
        let first = at.instance;
        at = top.end(at);
        put(&mut p.nodes, node, top.nodes.into_iter());
        p.instances.extend(top.instances);
        p.faces.extend(top.faces);
        (top.root, first)
    };
    let [statics, movers] = tops;
    let (top, _) = add(statics);
    let (moving, first) = add(movers);
    p.header = Header {
        top,
        instances: at.instance,
        moving,
        first,
    };
    p
}

impl RayTree {
    /// As it stands, laid out as on the GPU, or in order while refused, each mesh's tree asked of
    /// `source`. A mover's mesh is not there until a moving top brought it.
    pub fn packed(&self, source: impl Fn(MeshKey) -> Option<MeshTree>) -> Packed {
        let used = self.used().into_iter();
        let trees: Trees = used
            .filter_map(|mesh| Some((mesh, source(mesh)?)))
            .collect();
        let placed = [&self.placed[..], &self.moving.placed];
        let held = self.gpu.as_ref().filter(|_| !self.refused());
        match held {
            Some(gpu) => {
                let [statics, movers] = gpu.tops.map(|t| t.0);
                let tops = [(statics, placed[0]), (movers, placed[1])];
                pack(&trees, &gpu.roots, tops)
            }
            None => {
                let (roots, end) = in_order(&trees);
                let after = end + top::room(placed[0]);
                pack(&trees, &roots, [(end, placed[0]), (after, placed[1])])
            }
        }
    }
}
