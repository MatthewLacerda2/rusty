use crate::mesh_data::ImportedAsset;

/// About how much memory an import's geometry and animation keys take. Instances
/// share the buffers (`mesh_data::Shared`), so geometry counts once.
pub fn approx_bytes(asset: &ImportedAsset) -> usize {
    use std::mem::size_of;
    let keys = |c: &crate::AnimationClip| -> usize {
        let t = c.tracks.iter();
        t.map(|t| {
            let times = t.translation.times.len() + t.rotation.times.len() + t.scale.times.len();
            times * size_of::<f32>()
                + (t.translation.values.len() + t.scale.values.len()) * size_of::<glam::Vec3>()
                + t.rotation.values.len() * size_of::<glam::Quat>()
        })
        .sum()
    };
    let subs = asset.sub_meshes.iter().map(|s| {
        s.vertices.len() * size_of::<crate::Vertex>()
            + s.indices.len() * size_of::<u32>()
            + s.lods.as_ref().map_or(0, |l| l.bytes())
            + s.clips.iter().map(keys).sum::<usize>()
    });
    subs.sum()
}
