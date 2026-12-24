//! A leaving piece is drawn as it stood: at one level of its LOD Group, under its own lightmap.

use super::fade::{face, leave, town};
use super::*;
use rusty_components::{LodGroupComponent, LodLevel};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::lighting::lightmap_set::{LightmapEntry, LightmapSet};

fn a_box(scene: &mut Scene, at: Vec3) -> u32 {
    let id = create_entity(scene, "Box", Some(Primitive::Box));
    let mut t = scene.world.transform_mut(id).expect("placed");
    (t.position, t.scale) = (at, Vec3::splat(2.0));
    id
}

fn join(town: &mut Town, piece: usize, roots: &[u32]) -> u32 {
    let path = town.path(&format!("{piece}.scene"));
    let settings = town.scene.settings();
    (town.scene).join_loaded(None, path, settings, roots, Default::default())
}

#[test]
fn gpu_a_leaving_lod_group_is_drawn_at_one_level() {
    let Some(mut r) = renderer() else { return };
    let mut town = town();
    face(&mut r, &mut town, 1.0);
    let group = create_entity(&mut town.scene, "Group", None);
    town.scene
        .world
        .transform_mut(group)
        .expect("placed")
        .position = AHEAD;
    let levels = [0.9, 0.0].map(|screen_height| {
        let id = a_box(&mut town.scene, AHEAD);
        LodLevel {
            screen_height,
            renderers: vec![id],
            ..Default::default()
        }
    });
    let roots = [group, levels[0].renderers[0], levels[1].renderers[0]];
    let lod = LodGroupComponent {
        levels: levels.to_vec(),
        size: 1.0,
        ..Default::default()
    };
    town.scene.world.set_lod_group(group, Some(lod));
    let handle = join(&mut town, 0, &roots);
    face(&mut r, &mut town, 1.25);
    face(&mut r, &mut town, 1.8);
    let whole = shot(&mut r, &town.scene, &eye()).1;
    leave(&mut town, handle);
    town.scene.shader_time = 1.9;
    let fading = shot(&mut r, &town.scene, &eye()).1;
    // The stand-in is the one draw more.
    assert_eq!(fading.draw_calls, whole.draw_calls + 1);
    assert_eq!(fading.triangles, whole.triangles + 12);
}

/// A piece's box lit by a page of one colour and nothing else.
fn lit(town: &mut Town, piece: usize, at: Vec3, rgb: [u8; 3]) -> u32 {
    lit_pages(town, piece, at, rgb, 1)
}

fn lit_pages(town: &mut Town, piece: usize, at: Vec3, rgb: [u8; 3], pages: usize) -> u32 {
    let path = town.dir.join(format!("page{piece}.png"));
    let [red, green, blue] = rgb;
    let texel = image::Rgba([red, green, blue, 255]);
    let page = image::RgbaImage::from_pixel(4, 4, texel);
    page.save(&path).expect("saved");
    let id = a_box(&mut town.scene, at);
    let handle = join(town, piece, &[id]);
    let mut set = LightmapSet::default();
    set.pages = vec![path.to_string_lossy().into_owned(); pages];
    set.insert(LightmapEntry {
        entity: id,
        page: 0,
        scale_offset: [1.0, 1.0, 0.0, 0.0],
    });
    town.scene.join_lightmaps(handle, set);
    handle
}

#[test]
fn gpu_a_ghost_reads_its_own_lightmap_past_the_unload() {
    let Some(mut r) = renderer() else { return };
    let behind = Vec3::new(0.0, 0.0, 30.0);
    let mut town = Town::spoilt(dark(), &[block(AHEAD), block(behind)], |_| {});
    let white = rusty_components::MaterialAsset {
        roughness: 1.0,
        ..Default::default()
    };
    town.scene.materials.insert("Default".into(), white);
    shot(&mut r, &town.scene, &eye());
    let green = lit(&mut town, 0, AHEAD, [0, 128, 0]);
    lit(&mut town, 1, behind, [128, 0, 0]);
    for at in [1.25, 1.8] {
        town.scene.shader_time = at;
        shot(&mut r, &town.scene, &eye());
    }
    leave(&mut town, green);
    town.scene.shader_time = 1.9;
    let px = shot(&mut r, &town.scene, &eye()).0;
    let [red, green, _] = centre_sum(&px);
    assert!(green > 640 && red < green / 4, "red {red}, green {green}");
}

#[test]
fn gpu_a_leaving_piece_s_pages_never_unbind_the_loaded_ones() {
    let Some(mut r) = renderer() else { return };
    let behind = Vec3::new(0.0, 0.0, 30.0);
    let mut town = Town::new(&[block(AHEAD), block(behind)]);
    shot(&mut r, &town.scene, &eye());
    let layers = r.device.limits().max_texture_array_layers as usize;
    // Each piece within the array's layers, the two together past them.
    let pages = layers / 2 + 1;
    let gone = lit_pages(&mut town, 0, AHEAD, [0, 128, 0], pages);
    for at in [1.25, 1.8] {
        town.scene.shader_time = at;
        shot(&mut r, &town.scene, &eye());
    }
    leave(&mut town, gone);
    lit_pages(&mut town, 1, behind, [128, 0, 0], pages);
    town.scene.shader_time = 1.9;
    shot(&mut r, &town.scene, &eye());
    assert!(r.lightmaps.page(0).is_some(), "the loaded piece is lit");
    assert!(
        r.lightmaps.page(pages as u32).is_none(),
        "no room for the ghost's"
    );
}

fn centre_sum(px: &[u8]) -> [i32; 3] {
    let mut sum = [0; 3];
    for y in RES / 2 - 4..RES / 2 + 4 {
        for x in RES / 2 - 4..RES / 2 + 4 {
            let p = &px[((y * RES + x) * 4) as usize..];
            (0..3).for_each(|c| sum[c] += i32::from(p[c]));
        }
    }
    sum
}
