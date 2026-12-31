use super::extras;
use crate::mesh_data::MaterialData;

/// `file` names the file in warnings. Nothing else of a material is read.
pub(super) fn material_data(material: gltf::Material, file: &str) -> MaterialData {
    let told = extras::read(&material, file);
    MaterialData {
        name: material.name().unwrap_or("").to_string(),
        surface: told.surface,
        part_m: told.part_m,
    }
}
