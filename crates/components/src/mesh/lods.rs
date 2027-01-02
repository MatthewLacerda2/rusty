use super::MeshComponent;

impl MeshComponent {
    /// `None` once the geometry was edited, as its clusters.
    pub fn lods(&self) -> Option<&rusty_asset::mesh_lods::MeshLods> {
        let (of, lods) = self.lods.as_ref()?;
        (*of == self.revision).then_some(lods)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[test]
    fn an_edited_mesh_has_no_levels() {
        let mut mesh = MeshComponent::new("Asset", Vec::new(), vec![0, 1, 2]);
        mesh.lods = Some((mesh.revision, Arc::default()));
        assert!(mesh.lods().is_some() && mesh.clone().lods().is_some());
        mesh.indices_mut().swap(0, 1);
        assert!(mesh.lods().is_none());
    }
}
