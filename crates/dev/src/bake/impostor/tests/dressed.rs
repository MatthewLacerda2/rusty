//! What a picture wears: its object's own settings, and a shader the game chose.

use super::*;
use rusty_lighting::lightmap::BakeScene;

#[test]
fn gpu_a_picture_wearing_the_game_s_own_shader_is_replaced_and_keeps_it() {
    let named = Named::new("own_shader");
    let mut scene = dark();
    let root = tree(&mut scene);
    if baked(&mut scene, root, &named).is_none() {
        return;
    }
    let key = material_name(&named.0);
    let worn = scene.materials.get_mut(&key).unwrap();
    worn.shader = Some("oak_far".into());
    worn.shader_params.insert("strength".into(), vec![0.5]);
    let (_, second) = baked(&mut scene, root, &named).unwrap();
    let levels = scene.world.lod_group(root).unwrap().levels.clone();
    let count: Vec<_> = levels.iter().map(|l| l.renderers.len()).collect();
    assert_eq!(count, [2, 1]);
    assert_eq!(levels[1].renderers, [second]);
    let worn = &scene.materials[&key];
    assert_eq!(worn.shader.as_deref(), Some("oak_far"));
    assert_eq!(worn.shader_params["strength"], [0.5]);
}

#[test]
fn gpu_a_picture_is_as_metallic_and_rough_as_its_object_s_maps() {
    let map = rusty_test_support::temp::dir().join("packed.png");
    // glTF's packing: roughness in green, metallic in blue.
    let packed = image::Rgb([0u8, 128, 0]);
    image::RgbImage::from_pixel(8, 8, packed)
        .save(&map)
        .unwrap();
    let named = Named::new("masks");
    let mut scene = dark();
    let root = tree(&mut scene);
    for &id in &scene.world.children(root).to_vec() {
        let worn = scene.materials.get_mut(&format!("part_{id}")).unwrap();
        (worn.metallic, worn.roughness) = (1.0, 1.0);
        worn.metallic_map = Some(map.to_str().unwrap().into());
        worn.roughness_map = worn.metallic_map.clone();
    }
    if baked(&mut scene, root, &named).is_none() {
        return;
    }
    let worn = &scene.materials[&material_name(&named.0)];
    let (metallic, roughness) = (worn.metallic, worn.roughness);
    assert!(metallic < 0.02, "metallic {metallic}");
    assert!((roughness - 0.5).abs() < 0.03, "roughness {roughness}");
}

#[test]
fn gpu_a_static_object_s_picture_takes_no_part_in_a_light_bake() {
    let named = Named::new("still");
    let mut scene = dark();
    let root = tree(&mut scene);
    let parts = scene.world.children(root).to_vec();
    for &id in &parts {
        scene.world.set_static(id, true);
        scene.world.set_layer(id, 5);
    }
    let Some((_, picture)) = baked(&mut scene, root, &named) else {
        return;
    };
    assert!(scene.world.is_static(picture), "as its meshes are");
    assert_eq!(scene.world.layer(picture), 5);
    let read = BakeScene::gather(&scene, &|_, _| None);
    let read: Vec<u32> = read.meshes.iter().map(|m| m.entity).collect();
    assert_eq!(read, parts);
    assert!(scene.world.mesh(picture).unwrap().reads_probes());
}

#[test]
fn gpu_a_picture_casts_a_shadow_where_most_of_its_object_does() {
    let named = Named::new("casting");
    let mut scene = dark();
    let root = tree(&mut scene);
    let parts = scene.world.children(root).to_vec();
    let cases = [
        ([true, true], true),
        ([false, false], false),
        // The crown is the larger.
        ([true, false], false),
        ([false, true], true),
    ];
    for (casts, want) in cases {
        for (&id, casts) in parts.iter().zip(casts) {
            let mode = if casts {
                ShadowCasting::On
            } else {
                ShadowCasting::Off
            };
            scene.world.mesh_mut(id).unwrap().cast_shadows = mode;
        }
        let Some((_, picture)) = baked(&mut scene, root, &named) else {
            return;
        };
        let mode = scene.world.mesh(picture).unwrap().cast_shadows;
        assert_eq!(mode.casts(), want, "{casts:?}");
    }
}

/// `Light.md`'s invisible stand-in: a small hull casts for a crown that does not.
#[test]
fn gpu_a_picture_casts_for_the_shadow_stand_in_its_level_hides() {
    let named = Named::new("stand_in");
    let mut scene = dark();
    let root = tree(&mut scene);
    let parts = scene.world.children(root).to_vec();
    for &id in &parts {
        scene.world.mesh_mut(id).unwrap().cast_shadows = ShadowCasting::Off;
    }
    let small = Vec3::splat(0.5);
    let hull = part(&mut scene, root, Primitive::Box, Vec3::Y * 3.0, small);
    scene.world.mesh_mut(hull).unwrap().cast_shadows = ShadowCasting::ShadowsOnly;
    // In no level it is never hidden, and casts far away itself.
    for (listed, active, want) in [
        (false, true, false),
        (true, true, true),
        (true, false, false),
    ] {
        scene.world.set_active(hull, active);
        if listed {
            let mut group = scene.world.lod_group_mut(root).unwrap();
            group.levels[0].renderers = vec![parts[0], parts[1], hull];
        }
        let Some((_, picture)) = baked(&mut scene, root, &named) else {
            return;
        };
        let mode = scene.world.mesh(picture).unwrap().cast_shadows;
        assert_eq!(mode.casts(), want, "listed {listed}, active {active}");
    }
}

#[test]
fn an_atlas_keeps_all_its_texels_through_the_import() {
    let named = Named::new("large");
    for (edge, kept) in [(4096, 4096), (1024, 2048)] {
        let [_, colour, normal] = files(&named.0, edge).unwrap();
        for map in [colour, normal] {
            let settings = rusty_asset::sidecar::texture(Path::new(&map));
            assert_eq!(settings.max_size, kept, "{map}");
        }
    }
}
