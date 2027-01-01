//! What holds the device's memory: the allocator report's allocations summed by the labels
//! the code gives them.

use std::collections::BTreeMap;

const CLUSTERS: &str = "clusters";
const LIGHTMAPS: &str = "lightmaps";
const MESHES: &str = "meshes";
const OTHER: &str = "other";
const RAY_STRUCTURES: &str = "ray_structures";
const RAY_TREE: &str = "ray_tree";
const REFLECTIONS: &str = "reflections";
const SCREEN: &str = "screen";
const SHADOWS: &str = "shadows";
const STAGING: &str = "staging";
const SURFACE_CACHE: &str = "surface_cache";
const TEXTURES: &str = "textures";

/// Every row, in the order it is printed; a row holding nothing reads `0`.
const ROWS: [&str; 12] = [
    SCREEN,
    SHADOWS,
    RAY_TREE,
    RAY_STRUCTURES,
    SURFACE_CACHE,
    TEXTURES,
    MESHES,
    LIGHTMAPS,
    REFLECTIONS,
    CLUSTERS,
    STAGING,
    OTHER,
];

/// The largest labels named beside the rows.
const LARGEST: usize = 5;

/// A label's first characters, and the row it is in. The longest that fits wins.
const TABLE: &[(&str, &str)] = &[
    // sorted: the longest match wins, whatever the order
    ("Auto Exposure Readback", STAGING),
    ("Baked Lamp", LIGHTMAPS),
    ("Bloom ", SCREEN),
    ("Cluster ", CLUSTERS),
    ("Cube Readback", STAGING),
    ("Decal Atlas", TEXTURES),
    ("Default Checkerboard Texture", TEXTURES),
    ("Default Particle Texture", TEXTURES),
    ("DoF ", SCREEN),
    ("Editor Capture Target", SCREEN),
    ("Game Gizmo Depth", SCREEN),
    ("GPU Timestamp Readback", STAGING),
    ("Hi-Z Counter Read Back", STAGING),
    ("Hi-Z Pyramid", SCREEN),
    ("Lens Flare", SCREEN),
    ("Light Probes", LIGHTMAPS),
    ("Lightmap ", LIGHTMAPS),
    ("Mesh Indices", MESHES),
    ("Mesh Skins", MESHES),
    ("Mesh Vertices", MESHES),
    ("Motion Blur", SCREEN),
    ("Opaque Copy", SCREEN),
    ("Overdraw ", SCREEN),
    ("PostFX ", SCREEN),
    ("Procedural Sky Reflection", REFLECTIONS),
    ("Ray Mesh", RAY_STRUCTURES),
    ("Ray Movers", RAY_STRUCTURES),
    ("Ray Shade ", RAY_TREE),
    ("Ray Statics", RAY_STRUCTURES),
    ("Ray Tree", RAY_TREE),
    ("RCAS", SCREEN),
    ("Readback Buffer", STAGING),
    ("Realtime Probe", REFLECTIONS),
    ("Reflection Probe", REFLECTIONS),
    ("Render Texture", TEXTURES),
    ("Selection ", SCREEN),
    ("Shadow ", SHADOWS),
    ("Sky Reflection", REFLECTIONS),
    ("Slot Table Readback", STAGING),
    ("SSAO ", SCREEN),
    ("SSIL ", SCREEN),
    ("SSR ", SCREEN),
    ("Stand-in Atlas", TEXTURES),
    ("Stand-in Indices", MESHES),
    ("Stand-in Vertices", MESHES),
    ("Streamed Texture", TEXTURES),
    ("Surface Cache ", SURFACE_CACHE),
    ("TAA ", SCREEN),
    ("UI Backdrop Blur", SCREEN),
    ("UI Glyph Atlas", TEXTURES),
    ("UI Mask", SCREEN),
    ("UI Outline Blur", TEXTURES),
    ("UI White", TEXTURES),
    ("Velocity Target", SCREEN),
    ("View ", SCREEN),
    ("Volumetric ", SCREEN),
    ("(wgpu internal) Staging", STAGING),
    ("(wgpu) scratch buffer", RAY_STRUCTURES),
    ("(wgpu-core) instances_buffer", RAY_STRUCTURES),
    ("White Texture", TEXTURES),
];

fn row(label: &str) -> &'static str {
    let fits = TABLE.iter().filter(|(first, _)| label.starts_with(first));
    match fits.max_by_key(|(first, _)| first.len()) {
        Some(&(_, row)) => row,
        // An image texture is labelled with its path.
        None if label.contains(['/', '#']) => TEXTURES,
        None => OTHER,
    }
}

pub(super) fn ray_structure_bytes<'a>(allocations: impl Iterator<Item = (&'a str, u64)>) -> u64 {
    let of = allocations.filter(|(label, _)| row(label) == RAY_STRUCTURES);
    of.map(|(_, bytes)| bytes).sum()
}

/// Bytes by row, every row of [`ROWS`], and the largest labels with theirs.
pub(super) type Held = (Vec<(&'static str, u64)>, Vec<(String, u64)>);

pub(super) fn held<'a>(allocations: impl Iterator<Item = (&'a str, u64)>) -> Held {
    let mut labels = BTreeMap::<&str, u64>::new();
    for (label, bytes) in allocations {
        *labels.entry(label).or_default() += bytes;
    }
    let mut rows = ROWS.map(|name| (name, 0));
    for (label, bytes) in &labels {
        let name = row(label);
        for held in rows.iter_mut().filter(|held| held.0 == name) {
            held.1 += bytes;
        }
    }
    let mut largest: Vec<_> = labels.into_iter().collect();
    // Stable, so equal sizes keep the labels' order.
    largest.sort_by_key(|&(_, bytes)| std::cmp::Reverse(bytes));
    largest.truncate(LARGEST);
    let largest = largest.into_iter().map(|(l, b)| (l.to_string(), b));
    (rows.to_vec(), largest.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(held: &Held, name: &str) -> u64 {
        held.0.iter().find(|r| r.0 == name).expect("a row").1
    }

    #[test]
    fn every_allocation_lands_in_one_row_and_the_rows_add_up() {
        let allocations = [
            ("Shadow Atlas", 1),
            ("Ray Tree Nodes", 2),
            ("Ray Statics", 4),
            ("Ray Shade Maps", 8),
            ("assets/textures/a.png", 16),
            ("(wgpu internal) Staging", 32),
            ("Unlabeled buffer", 64),
            ("Shadow Atlas", 128),
            ("Stand-in Vertices", 256),
            ("Stand-in Indices", 512),
        ];
        let held = held(allocations.into_iter());
        assert_eq!(bytes(&held, SHADOWS), 129);
        assert_eq!(bytes(&held, RAY_TREE), 10);
        assert_eq!(bytes(&held, RAY_STRUCTURES), 4);
        assert_eq!(bytes(&held, TEXTURES), 16);
        assert_eq!(bytes(&held, STAGING), 32);
        assert_eq!(bytes(&held, MESHES), 768);
        assert_eq!(bytes(&held, OTHER), 64);
        assert_eq!(held.0.iter().map(|r| r.1).sum::<u64>(), 1023);
        let largest: Vec<_> = held.1.iter().map(|(l, b)| (l.as_str(), *b)).collect();
        assert_eq!(largest.len(), LARGEST);
        assert_eq!(largest[0], ("Stand-in Indices", 512));
        assert_eq!(largest[2], ("Shadow Atlas", 129));
    }

    #[test]
    fn the_ray_tree_counter_is_in_mib_and_keeps_its_fraction() {
        let counters = crate::RenderCounters {
            ray_tree_bytes: 3 << 19,
            ..Default::default()
        };
        let pairs = counters.pairs();
        assert!(pairs.contains(&("ray_tree_mb", 1.5)), "{pairs:?}");
        assert!(!pairs.iter().any(|p| p.0 == "ray_tree_bytes"), "{pairs:?}");
    }

    #[test]
    fn every_table_entry_names_a_printed_row() {
        for (label, name) in TABLE {
            assert!(ROWS.contains(name), "{label}: {name}");
        }
    }
}
