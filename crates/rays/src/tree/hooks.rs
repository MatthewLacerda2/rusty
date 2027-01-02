//! Test hooks: what a test reads of a tree.

use super::{Built, Kept, Objects, RayTree};

impl RayTree {
    /// A test hook: the static top's header, then the nodes, triangles, UVs, instances and faces.
    #[doc(hidden)]
    pub fn buffers(&self) -> Option<[wgpu::Buffer; 6]> {
        Some(self.gpu.as_ref()?.buffers().map(Clone::clone))
    }

    /// A test hook: the end of the last triangle a mesh takes of them.
    #[doc(hidden)]
    pub fn tris_end(&self) -> u32 {
        let roots = self.gpu.iter().flat_map(|g| g.roots.values().flatten());
        roots.map(|root| root.tri + root.tris).max().unwrap_or(0)
    }

    /// A test hook: whether the buffers alone hold every mesh.
    #[doc(hidden)]
    pub fn all_placed(&self) -> bool {
        self.meshes.values().all(Kept::is_placed)
    }

    /// A test hook: what of it differs from one made new from the same objects.
    #[doc(hidden)]
    pub fn differs_from_fresh(&self, from: &mut Objects) -> Option<String> {
        let mut fresh = Self::default();
        fresh.rebuild(from, &mut Built::default());
        let same = |(mesh, new): (_, &Kept)| {
            let old = self.meshes.get(mesh).map(|k| (k.revision, &k.extent));
            old == Some((new.revision, &new.extent))
        };
        let equal = self.placed == fresh.placed && fresh.meshes.iter().all(same);
        (!equal).then(|| format!("{:?} vs {:?}", self.placed, fresh.placed))
    }
}
