use glam::{Quat, Vec3};

use super::*;
use rusty_components::{MaterialAsset, MaterialComponent, RenderMode};
use rusty_scene::create::{create_entity, Primitive};

mod again;

/// Files under a name of the test's own, removed with it.
struct Named(String);

impl Named {
    fn new(tag: &str) -> Self {
        Self(format!("test_{tag}_{}", std::process::id()))
    }
}

impl Drop for Named {
    fn drop(&mut self) {
        let file = format!("{DIR}/{}.glb", self.0);
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_file(format!("{file}.meta"));
    }
}

fn part(scene: &mut Scene, root: u32, (at, size): (Vec3, Vec3), material: MaterialAsset) -> u32 {
    let id = create_entity(scene, "Part", Some(Primitive::Box));
    scene.set_parent(id, Some(root)).unwrap();
    let mut t = scene.world.transform_mut(id).unwrap();
    (t.position, t.scale) = (at, size);
    drop(t);
    let key = format!("part_{id}");
    scene.materials.insert(key.clone(), material);
    let worn = MaterialComponent::new(key);
    scene.world.set_material(id, Some(worn));
    id
}

fn leaves(color: [f32; 3]) -> MaterialAsset {
    MaterialAsset {
        base_color: color,
        render_mode: RenderMode::Cutout,
        ..Default::default()
    }
}

const CROWN: (Vec3, Vec3) = (Vec3::new(0.5, 4.0, 0.0), Vec3::new(3.0, 2.0, 2.0));

/// Leaves over a 0.4 m trunk, the root turned, scaled and mirrored as a placed copy may be.
fn tree(scene: &mut Scene) -> (u32, u32) {
    let root = scene.add_entity("Tree".into());
    part(scene, root, CROWN, leaves([0.1, 0.4, 0.05]));
    let stem = (Vec3::Y * 1.5, Vec3::new(0.4, 3.0, 0.4));
    let trunk = part(scene, root, stem, MaterialAsset::default());
    let mut t = scene.world.transform_mut(root).unwrap();
    t.position = Vec3::new(7.0, 1.0, -2.0);
    t.rotation = Quat::from_rotation_y(0.8);
    t.scale = Vec3::new(-1.5, 1.5, 1.5);
    drop(t);
    (root, trunk)
}

/// Its triangles in `root`'s space.
fn shape(scene: &Scene, root: u32, wearer: u32) -> Vec<[Vec3; 3]> {
    let spec = scene.world.mesh(wearer).unwrap().ray_mesh.clone().unwrap();
    let mesh = rusty_scene::serialize::asset_mesh_component(&spec);
    let of = |id| scene.world.local_to_world(id);
    let place = of(root).inverse() * of(wearer);
    let at = |i: u32| place.transform_point3(mesh.vertices[i as usize].position.into());
    let faces = mesh.indices.chunks_exact(3);
    faces.map(|t| [at(t[0]), at(t[1]), at(t[2])]).collect()
}

#[test]
fn the_shape_is_a_crown_inside_the_leaves_on_a_trunk_of_the_wood_s_width() {
    let mut scene = Scene::new();
    let (root, trunk) = tree(&mut scene);
    let named = Named::new("shape");
    let wearer = bake_ray_mesh(&mut scene, root, &named.0, 0.8).unwrap();
    assert_eq!(wearer, trunk, "which rays would hit beside it");
    let color = scene.world.mesh(trunk).unwrap().ray_mesh_color;
    assert_eq!(color, [0.1, 0.4, 0.05]);
    let faces = shape(&scene, root, wearer);
    assert_eq!(faces.len(), 92);
    let points = || faces.iter().flatten().copied();
    let (lo, hi) = points().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), p| {
        (lo.min(p), hi.max(p))
    });
    let (centre, size) = CROWN;
    let top = centre + size * 0.5 * 0.8;
    assert!((hi.y - top.y).abs() < 0.1 && hi.y <= top.y + 1e-3, "{hi}");
    assert!((hi.x - top.x).abs() < 0.1 && hi.x <= top.x + 1e-3, "{hi}");
    assert!(lo.y.abs() < 1e-3, "down to the foot: {lo}");
    let foot = points().filter(|p| p.y < 0.01);
    let wide = foot.map(|p| p.x.hypot(p.z)).fold(0.0, f32::max);
    assert!((0.15..0.3).contains(&wide), "a trunk {wide} m wide");
    // Faces wind outward: the signed volume about any point is the crown's and the trunk's.
    let volume = |t: &[Vec3; 3]| (t[0] - centre).cross(t[1] - centre).dot(t[2] - centre) / 6.0;
    let ellipsoid = 4.0 / 3.0 * std::f32::consts::PI * (size * 0.4).element_product();
    let crown: f32 = faces[..80].iter().map(volume).sum();
    let ratio = crown / ellipsoid;
    assert!((0.8..1.0).contains(&ratio), "{ratio} of the ellipsoid");
    assert!(faces[80..].iter().map(volume).sum::<f32>() > 0.0);
}

#[test]
fn the_colour_is_the_leaves_by_area_over_the_texels_they_keep() {
    let mut scene = Scene::new();
    let root = scene.add_entity("Tree".into());
    let map = rusty_test_support::temp::dir().join(format!("ray_leaf_{}.png", std::process::id()));
    // Half kept and red, half cut and white.
    let leaf = |x, _| match x < 4 {
        true => image::Rgba([255, 0, 0, 255]),
        false => image::Rgba([255, 255, 255, 0]),
    };
    image::RgbaImage::from_fn(8, 8, leaf).save(&map).unwrap();
    let mut mapped = leaves([0.5; 3]);
    mapped.base_color_map = Some(map.to_string_lossy().as_ref().into());
    part(&mut scene, root, (Vec3::Y, Vec3::ONE), mapped);
    let blue = leaves([0.0, 0.0, 1.0]);
    let far = part(&mut scene, root, (Vec3::X * 3.0, Vec3::splat(2.0)), blue);
    // Colours of its own, which its material does not ask for yet.
    let mut mesh = scene.world.mesh_mut(far).unwrap();
    for v in mesh.vertices_mut().iter_mut() {
        v.color = [0, 0, 51, 255];
    }
    drop(mesh);
    let named = Named::new("colour");
    let wearer = bake_ray_mesh(&mut scene, root, &named.0, 1.0).unwrap();
    let _ = std::fs::remove_file(&map);
    let color = Vec3::from(scene.world.mesh(wearer).unwrap().ray_mesh_color);
    // 6 m² of the one, 24 of the other.
    let want = Vec3::new(0.1, 0.0, 0.8);
    assert!(color.abs_diff_eq(want, 1e-3), "{color}, not {want}");
    assert_eq!(shape(&scene, root, wearer).len(), 80, "no wood, no trunk");
    let key = format!("part_{far}");
    scene.materials.get_mut(&key).unwrap().vertex_colors = true;
    image::RgbaImage::from_fn(8, 8, leaf).save(&map).unwrap();
    let wearer = bake_ray_mesh(&mut scene, root, &named.0, 1.0).unwrap();
    let _ = std::fs::remove_file(&map);
    let color = Vec3::from(scene.world.mesh(wearer).unwrap().ray_mesh_color);
    let want = Vec3::new(0.1, 0.0, 0.16);
    assert!(color.abs_diff_eq(want, 1e-3), "asked for: {color}");
}
