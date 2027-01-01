use super::MeshComponent;

impl MeshComponent {
    /// `None` once the geometry was edited, as its clusters.
    pub fn lods(&self) -> Option<&rusty_asset::mesh_lods::MeshLods> {
        let (of, lods) = self.lods.as_ref()?;
        (*of == self.revision).then_some(lods)
    }

    /// For an upload alone: a bake hashes `indices`' own order.
    pub fn gpu_indices(&self) -> &[u32] {
        let full = self.lods().map(|l| &l.full[..]);
        full.filter(|f| f.len() == self.indices.len())
            .unwrap_or(&self.indices)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rusty_asset::mesh_lods::MeshLods;

    use super::*;

    fn ordered(full: Vec<u32>) -> MeshComponent {
        let vertices = vec![rusty_asset::Vertex::new(glam::Vec3::ZERO, glam::Vec3::Y, [0.0; 2]); 3];
        let mut mesh = MeshComponent::new("Asset", vertices, vec![0, 1, 2]);
        let levels = Vec::new();
        mesh.lods = Some((mesh.revision, Arc::new(MeshLods { full, levels })));
        mesh
    }

    #[test]
    fn an_edited_mesh_is_drawn_by_its_own_indices() {
        let mut mesh = ordered(vec![1, 2, 0]);
        assert_eq!(mesh.gpu_indices(), [1, 2, 0]);
        assert_eq!(mesh.clone().gpu_indices(), [1, 2, 0]);
        mesh.indices_mut().swap(0, 1);
        assert!(mesh.lods().is_none());
        assert_eq!(mesh.gpu_indices(), [1, 0, 2]);
    }

    #[test]
    fn with_no_list_of_its_own_the_gpu_draws_the_parsed_one() {
        assert_eq!(ordered(Vec::new()).gpu_indices(), [0, 1, 2]);
    }
}
