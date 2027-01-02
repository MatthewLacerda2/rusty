use serde_json::{json, Value};

use rusty_components::MeshComponent;

pub(crate) fn mesh_value(m: &MeshComponent) -> Value {
    let mut v = json!({ "primitive_type": m.primitive_type, "asset_ref": m.asset_ref });
    if m.subdivisions != 1 {
        v["subdivisions"] = json!(m.subdivisions);
    }
    if !m.cast_shadows.is_on() {
        v["cast_shadows"] = json!(m.cast_shadows.name());
    }
    if m.scale_in_lightmap != 1.0 {
        v["scale_in_lightmap"] = json!(m.scale_in_lightmap);
    }
    if m.receive_gi != rusty_components::ReceiveGi::default() {
        v["receive_gi"] = json!(m.receive_gi.name());
    }
    if let Some(ray) = &m.ray_mesh {
        v["ray_mesh"] = json!(ray);
        v["ray_mesh_color"] = json!(m.ray_mesh_color);
    }
    if m.max_draw_distance != 0.0 {
        v["max_draw_distance"] = json!(m.max_draw_distance);
    }
    if m.min_screen_size != 0.0 {
        v["min_screen_size"] = json!(m.min_screen_size);
    }
    if m.force_mesh_lod != MeshComponent::PICKED_LOD {
        v["force_mesh_lod"] = json!(m.force_mesh_lod);
    }
    if m.mesh_lod_bias != 1.0 {
        v["mesh_lod_bias"] = json!(m.mesh_lod_bias);
    }
    v
}

super::fields::snapshot! {
    MeshComponent => mesh_value,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mesh_lod_fields_show_once_set() {
        let mut m = MeshComponent::new("Box", Vec::new(), Vec::new());
        let both = |m: &MeshComponent| {
            let v = mesh_value(m);
            ["force_mesh_lod", "mesh_lod_bias"].map(|name| v.get(name).cloned())
        };
        assert_eq!(both(&m), [None, None]);
        (m.force_mesh_lod, m.mesh_lod_bias) = (0, 0.5);
        assert_eq!(both(&m), [Some(json!(0)), Some(json!(0.5))]);
    }
}
