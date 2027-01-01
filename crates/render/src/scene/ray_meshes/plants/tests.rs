use super::make::{Grown, Source};
use super::plant::Part;
use rusty_components::mesh::primitives::generate_box;
use rusty_components::mesh::Vertex;

/// Boxes of a size, each at a height.
fn source(parts: &[(Part, f32, f32)]) -> Source {
    let (mut vertices, mut indices, mut runs) = (Vec::<Vertex>::new(), Vec::new(), Vec::new());
    for &(part, size, height) in parts {
        let (v, i) = generate_box(size, size, size);
        let (base, first) = (vertices.len() as u32, indices.len() as u32);
        vertices.extend(v.into_iter().map(|mut v| {
            v.position[1] += height;
            v
        }));
        indices.extend(i.into_iter().map(|i| i + base));
        runs.push((part, first..indices.len() as u32));
    }
    Source {
        vertices: vertices.into(),
        indices: indices.into(),
        runs,
        keep: false,
    }
}

fn faces(parts: &[(Part, f32, f32)]) -> usize {
    Grown::of(&source(parts)).shape.triangles.len()
}

#[test]
fn a_crown_of_leaves_stands_on_a_trunk_and_one_of_solid_leaves_on_its_pot() {
    use Part::{Bends, Clear, Leaf, Still};
    assert_eq!(faces(&[(Leaf, 2.0, 4.0)]), 80);
    for trunk in [Bends, Still] {
        assert_eq!(faces(&[(Leaf, 2.0, 4.0), (trunk, 0.5, 1.0)]), 92);
    }
    assert_eq!(faces(&[(Bends, 2.0, 4.0)]), 80, "a bush");
    assert_eq!(faces(&[(Bends, 2.0, 4.0), (Still, 0.5, 1.0)]), 92);
    assert_eq!(faces(&[(Leaf, 2.0, 4.0), (Clear, 9.0, 1.0)]), 80, "glass");
}

#[test]
fn a_mesh_that_is_mostly_no_plant_or_has_no_size_has_no_shape() {
    use Part::{Leaf, Still};
    let house = [(Still, 8.0, 0.0), (Leaf, 1.0, 4.0)];
    assert_eq!(faces(&house), 0, "ivy on a house");
    assert_eq!(faces(&[(Leaf, 0.0, 0.0)]), 0);
    assert_eq!(faces(&[(Leaf, f32::NAN, 0.0)]), 0);
    assert_eq!(faces(&[]), 0);
    let mut torn = source(&[(Leaf, 2.0, 0.0)]);
    let mut indices = torn.indices.to_vec();
    indices[4] = 9999;
    torn.indices = indices.into();
    assert_eq!(Grown::of(&torn).shape.triangles.len(), 80, "one face less");
}

#[test]
fn a_mesh_gives_the_same_shape_every_time() {
    let tree = source(&[(Part::Leaf, 2.0, 4.0), (Part::Bends, 0.5, 1.0)]);
    assert_eq!(Grown::of(&tree), Grown::of(&tree));
}
