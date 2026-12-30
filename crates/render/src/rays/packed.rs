//! The tree as arrays, for the CPU's walk: a scene keeps no mesh tree once the GPU holds it, so
//! each is built again from its mesh.

use std::collections::BTreeMap;

use super::ahead::source_tree;
use super::build::Node;
use super::mesh::{MeshTree, Tri, TriUv};
use super::top::{self, Bases, Header, Instance, Placed, Root, Roots};
use crate::scene::MeshHandle;
use crate::Renderer;
use rusty_scene::Scene;

/// As the buffers hold it, what they hold for no mesh left zero.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Packed {
    pub header: Header,
    pub nodes: Vec<Node>,
    pub tris: Vec<Tri>,
    pub uvs: Vec<TriUv>,
    pub instances: Vec<Instance>,
    pub faces: Vec<u32>,
}

pub(super) type Trees = BTreeMap<MeshHandle, MeshTree>;

/// Each mesh after the last, and the nodes they take.
pub(super) fn in_order(trees: &Trees) -> (Roots, u32) {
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
pub(super) fn pack(trees: &Trees, roots: &Roots, tops: [(u32, &[Placed]); 2]) -> Packed {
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

impl Renderer {
    /// The scene's tree as it stands, laid out as on the GPU, or in order while refused; `None`
    /// before its first extract. A mover's mesh is not there until a moving top brought it.
    pub(crate) fn packed_rays(&self, scene: &Scene) -> Option<Packed> {
        let rs = self.retained.scene(scene.id())?;
        let (tree, shapes) = (&rs.rays, &rs.ray_meshes);
        let used = tree.used();
        let mut trees = Trees::new();
        for (id, o) in rs.objects() {
            let mesh = shapes.of(o).map_or(o.mesh, |shape| shape.mesh);
            if used.contains(&mesh) && !trees.contains_key(&mesh) {
                trees.insert(mesh, source_tree((id, mesh, shapes), scene)?);
            }
        }
        let placed = [&tree.placed[..], &tree.moving.placed];
        let held = tree.gpu.as_ref().filter(|_| !tree.refused());
        Some(match held {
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
        })
    }
}
