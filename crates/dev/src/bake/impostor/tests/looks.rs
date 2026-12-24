use super::*;
use rusty_scene::create::create_live_light;

/// A box with a colour a side, by its vertices.
fn painted_box(scene: &mut Scene) -> u32 {
    let root = scene.add_entity("Box".into());
    let size = Vec3::new(2.0, 4.0, 2.0);
    let id = part(scene, root, Primitive::Box, Vec3::Y * 2.0, size);
    let mut mesh = scene.world.mesh_mut(id).unwrap();
    for v in mesh.vertices_mut().iter_mut() {
        v.color = match v.normal.map(|n| n.round() as i32) {
            [0, _, 1] => [255, 0, 0, 255],
            [1, _, 0] => [0, 255, 0, 255],
            [0, _, -1] => [0, 0, 255, 255],
            [-1, _, 0] => [255, 255, 0, 255],
            _ => [255; 4],
        };
    }
    root
}

#[test]
fn gpu_a_box_painted_differently_a_side_shows_each_colour_from_its_side() {
    let named = Named::new("sides");
    let mut scene = dark();
    let root = painted_box(&mut scene);
    let Some((mut host, _)) = baked(&mut scene, root, &named) else {
        return;
    };
    show(&mut scene, root, true);
    let sides = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0]];
    // The object's own turn, a mirrored placement and one stretched along a side, each seen from
    // off a side's middle too, where the side is still the nearest.
    for (turn, scale, off) in [
        (0.0, Vec3::ONE, 7.0),
        (90.0, Vec3::ONE, 7.0),
        (90.0, Vec3::new(1.0, 1.0, -1.0), 7.0),
        (180.0, Vec3::new(3.0, 1.0, 0.5), 2.0),
    ] {
        let mut t = scene.world.transform_mut(root).unwrap();
        t.rotation = Quat::from_rotation_y(f32::to_radians(turn));
        t.scale = scale;
        drop(t);
        for (k, want) in (0..).zip(sides) {
            let mirrored = if scale.z < 0.0 && k % 2 == 0 {
                180.0
            } else {
                0.0
            };
            for off in [-off, 0.0, off] {
                let camera = from(k as f32 * 90.0 + turn + mirrored + off);
                let px = shot(&mut host, &mut scene, "Albedo", &camera);
                let got = at(&px, RES / 2, RES / 2);
                let apart = (0..3).map(|c| (got[c] - want[c]).abs()).max();
                assert!(
                    apart < Some(12),
                    "side {k} {off} off, turned {turn}, scaled {scale}: {got:?}, not {want:?}"
                );
            }
        }
    }
}

/// How many pixels only one of the two draws, and how many `mesh` draws.
pub(super) fn apart(mesh: &[u8], picture: &[u8]) -> (usize, usize) {
    let drawn = |p: &[u8]| p[..3] != [0; 3];
    let pairs = mesh.chunks(4).zip(picture.chunks(4));
    let odd = pairs.filter(|(a, b)| drawn(a) != drawn(b)).count();
    (odd, mesh.chunks(4).filter(|p| drawn(p)).count())
}

#[test]
fn gpu_a_picture_covers_what_its_mesh_covers_and_keeps_its_normals() {
    let named = Named::new("shape");
    let mut scene = dark();
    let root = tree(&mut scene);
    let Some((mut host, _)) = baked(&mut scene, root, &named) else {
        return;
    };
    scene.world.transform_mut(root).unwrap().rotation = Quat::from_rotation_y(0.4);
    for view in 0..8 {
        let camera = from(0.4f32.to_degrees() + view as f32 * 45.0);
        let [mesh, picture] = [false, true].map(|picture| {
            show(&mut scene, root, picture);
            shot(&mut host, &mut scene, "Normals", &camera)
        });
        let (odd, whole) = apart(&mesh, &picture);
        assert!(whole > 4000, "control: it fills the view, {whole}");
        let share = odd as f32 / whole as f32;
        // 0.031 at most on lavapipe.
        assert!(share < 0.05, "view {view}: {share} of the silhouette");
        let off = mesh.chunks(4).zip(picture.chunks(4));
        let off = off.filter(|(a, b)| a[..3] != [0; 3] && b[..3] != [0; 3]);
        let off = off.map(|(a, b)| (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap());
        let (sum, n) = off.fold((0.0, 0.0), |(s, n), d| (s + f32::from(d), n + 1.0));
        // 1.7 at most on lavapipe.
        assert!(sum / n < 6.0, "view {view}: normals {} of 255 off", sum / n);
    }
}

#[test]
fn gpu_a_picture_is_lit_from_above_as_its_mesh_is() {
    let named = Named::new("above");
    let mut scene = dark();
    scene.ambient_intensity = 0.0;
    let root = scene.add_entity("Ball".into());
    part(
        &mut scene,
        root,
        Primitive::Sphere,
        Vec3::Y * 2.0,
        Vec3::splat(4.0),
    );
    let Some((mut host, _)) = baked(&mut scene, root, &named) else {
        return;
    };
    // 45 degrees down, onto the side the camera sees.
    let sun = create_live_light(&mut scene, "Sun", Primitive::DirectionalLight);
    let down = Vec3::new(0.0, -1.0, -1.0).normalize();
    scene.world.transform_mut(sun).unwrap().rotation = Quat::from_rotation_arc(Vec3::NEG_Z, down);
    for picture in [false, true] {
        show(&mut scene, root, picture);
        let px = shot(&mut host, &mut scene, "Shaded", &from(0.0));
        let [upper, lower] = [RES * 3 / 8, RES * 5 / 8].map(|y| at(&px, RES / 2, y)[1]);
        assert!(
            upper > lower + 40,
            "picture {picture}: {upper} above its middle, {lower} below"
        );
    }
}

#[test]
fn gpu_some_picture_shows_from_every_angle_however_it_is_stretched() {
    let named = Named::new("round");
    let mut scene = dark();
    let root = tree(&mut scene);
    let Some((mut host, _)) = baked(&mut scene, root, &named) else {
        return;
    };
    show(&mut scene, root, true);
    for scale in [Vec3::ONE, Vec3::new(3.0, 1.0, 0.4)] {
        scene.world.transform_mut(root).unwrap().scale = scale;
        for step in 0..48 {
            let px = shot(&mut host, &mut scene, "Albedo", &from(step as f32 * 7.5));
            let drawn = px.chunks(4).filter(|p| p[..3] != [0; 3]).count();
            assert!(drawn > 1000, "step {step}, scaled {scale}: {drawn} pixels");
        }
    }
}
