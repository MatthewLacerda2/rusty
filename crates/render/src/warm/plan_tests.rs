use super::{Item, Warming};
use crate::gpu::textures::TextureKind;
use rusty_asset::MapRef;
use rusty_components::{MaterialComponent, MeshRevision, PostProcessingComponent, SsrTracing};
use rusty_core::settings::quality::EffectQuality;
use rusty_scene::create::{primitive_mesh_component, Primitive};
use rusty_scene::parse_scene_text;
use rusty_scene::serialize::SceneData;
use rusty_scene::{MaterialAsset, Scene};

fn scene() -> Scene {
    let mut scene = Scene::new();
    for primitive in [Primitive::Box, Primitive::Box, Primitive::Sphere] {
        let id = scene.add_entity("Prop".into());
        scene
            .world
            .set_mesh(id, primitive_mesh_component(primitive));
        scene
            .world
            .set_material(id, Some(MaterialComponent::new("mapped")));
    }
    scene.add_entity("Empty".into());
    let mapped = MaterialAsset {
        base_color_map: Some(MapRef::from("albedo.png")),
        normal_map: Some(MapRef::from("normal.png")),
        ..MaterialAsset::default()
    };
    scene.materials.insert("mapped".into(), mapped);
    scene.skybox_path = String::new();
    scene
}

const SPARSE: &str = r#"{"entities": [], "next_entity_id": 1, "selected_entity_id": null}"#;

fn document(scene: &Scene) -> SceneData {
    let mut data = parse_scene_text(SPARSE, "plan.scene").unwrap();
    data.entities = scene.world.collect_entities();
    data.materials = (*scene.materials).clone();
    data.skybox_path = scene.skybox_path.clone();
    data
}

fn data() -> SceneData {
    document(&scene())
}

#[test]
fn each_geometry_is_listed_once_by_its_newest_revision() {
    let mut data = data();
    data.entities[1].mesh.as_mut().unwrap().revision = MeshRevision::next();
    let warming = Warming::plan(&data);
    let meshes: Vec<usize> = (warming.items.iter())
        .filter_map(|i| match i {
            Item::Mesh(at) => Some(*at),
            _ => None,
        })
        .collect();
    assert_eq!(meshes.len(), 2, "one box, one sphere: {:?}", warming.items);
    assert_eq!(meshes[0], 1, "the box at its newest revision");
}

#[test]
fn each_map_is_listed_once_as_its_slot_reads_it_and_no_lightmaps_without_pages() {
    let warming = Warming::plan(&data());
    let maps: Vec<&Item> = (warming.items.iter())
        .filter(|i| matches!(i, Item::Texture(..)))
        .collect();
    let albedo = Item::Texture(MapRef::from("albedo.png"), TextureKind::Colour);
    let normal = Item::Texture(MapRef::from("normal.png"), TextureKind::Normal);
    assert_eq!(maps, [&albedo, &normal], "three wearers, two maps, no sky");
    assert!(!warming.items.contains(&Item::Lightmaps));
}

#[test]
fn a_sky_and_lightmap_pages_are_listed_and_progress_counts_what_is_made() {
    let mut data = data();
    data.skybox_path = "sky.hdr".into();
    data.lightmaps.pages = vec!["page_0.ktx2".into()];
    let mut warming = Warming::plan(&data);
    let sky = Item::Texture(MapRef::from("sky.hdr"), TextureKind::Colour);
    assert!(warming.items.contains(&sky), "as the panorama loads it");
    let at = |want: &Item| warming.items.iter().position(|i| i == want).unwrap();
    let group = Item::Material("mapped".into());
    assert!(at(&sky) < at(&Item::Lightmaps) && at(&Item::Lightmaps) < at(&group));
    assert_eq!((warming.progress(), warming.is_done()), (0.0, false));
    warming.next = warming.len() / 2;
    let half = warming.next as f32 / warming.len() as f32;
    assert_eq!(warming.progress(), half);
    warming.next = warming.len();
    assert_eq!((warming.progress(), warming.is_done()), (1.0, true));
}

#[test]
fn what_binds_maps_and_shaders_is_listed_once_after_them() {
    let mut scene = scene();
    let emitter = scene.add_entity("Sparks".into());
    let mut sparks = rusty_components::particle::ParticleEmitterComponent {
        texture: Some(MapRef::from("spark.png")),
        ..Default::default()
    };
    sparks.render.material = Some("debris".into());
    scene.world.set_particles(emitter, Some(sparks));
    for name in ["A", "B"] {
        let icon = scene.add_entity(name.into());
        let image = rusty_components::ImageComponent {
            texture: Some(MapRef::from("icon.png")),
            ..Default::default()
        };
        scene.world.set_image(icon, Some(image));
    }
    for (name, active) in [("map", true), ("off", false)] {
        let camera = scene.add_entity(name.into());
        let target = rusty_components::RenderTarget::new(name, 128, 64);
        let to_texture = rusty_components::CameraComponent {
            target_texture: Some(target),
            ..Default::default()
        };
        scene.world.set_camera(camera, Some(to_texture));
        scene.world.set_active(camera, active);
    }
    let debris = MaterialAsset {
        base_color_map: Some(MapRef::from("rubble.png")),
        shader: Some("scorched".into()),
        ..MaterialAsset::default()
    };
    scene.materials.insert("debris".into(), debris);
    let items = Warming::plan(&document(&scene)).items;
    let colour = |path: &str| Item::Texture(MapRef::from(path), TextureKind::Colour);
    let last_map = (items.iter().rposition(|i| matches!(i, Item::Texture(..)))).unwrap();
    for map in ["spark.png", "icon.png", "rubble.png", "albedo.png"] {
        assert!(items.contains(&colour(map)), "{map}: {items:?}");
    }
    let records = Item::Records {
        objects: 3,
        materials: 2,
    };
    let want = [
        Item::Shader("scorched".into()),
        Item::UiTexture(MapRef::from("icon.png")),
        Item::Material("mapped".into()),
        Item::RenderTexture("rt:map".into(), (128, 64)),
        records,
    ];
    assert_eq!(items[last_map + 1..], want, "each once, no inactive camera");
}

#[test]
fn a_scene_with_nothing_to_draw_is_warm_at_once() {
    let mut empty = Scene::new();
    empty.skybox_path = String::new();
    let warming = Warming::plan(&document(&empty));
    assert!(warming.is_empty() && warming.is_done());
    assert_eq!(warming.progress(), 1.0);
}

#[test]
fn a_volume_tracing_rays_lists_its_static_and_rigid_moving_meshes_trees() {
    let mut scene = scene();
    let ids = scene.world.ids_with_mesh();
    scene.world.set_static(ids[0], true);
    let skinned = scene.add_entity("Skinned".into());
    let mut mesh = primitive_mesh_component(Primitive::Capsule).unwrap();
    mesh.skin = Some(Default::default());
    scene.world.set_mesh(skinned, Some(mesh));
    let camera = scene.add_entity("Camera".into());
    let mut trees = |tune: fn(&mut PostProcessingComponent)| {
        let mut volume = PostProcessingComponent::default();
        tune(&mut volume);
        scene.world.set_post_processing(camera, Some(volume));
        let data = document(&scene);
        let items = Warming::plan(&data).items.into_iter();
        let trees = items.filter_map(|i| match i {
            Item::RayMesh(at) => Some(data.entities[at].id),
            _ => None,
        });
        trees.collect::<Vec<u32>>()
    };
    assert_eq!(trees(|_| {}), [0; 0], "no volume traces");
    let mixed = |v: &mut PostProcessingComponent| v.ssr.tracing = SsrTracing::Mixed;
    assert_eq!(trees(mixed), [ids[0], ids[2]], "no skinned capsule");
    let off = |v: &mut PostProcessingComponent| {
        let s = &mut v.ssr;
        (s.tracing, s.quality) = (SsrTracing::Mixed, EffectQuality::Custom);
        s.trace_dynamic_objects = false;
    };
    assert_eq!(trees(off), [ids[0]], "the static box");
    let cache = |v: &mut PostProcessingComponent| v.surface_cache.active = true;
    assert_eq!(trees(cache), [ids[0], ids[2]], "the surface cache's hits");
    let emitter = scene.add_entity("Sparks".into());
    let sparks = rusty_components::ParticleEmitterComponent {
        simulation: rusty_components::ParticleSimulation::Gpu,
        collision: rusty_components::CollisionResponse::Bounce,
        collision_source: rusty_components::particle::CollisionSource::Static,
        ..Default::default()
    };
    scene.world.set_particles(emitter, Some(sparks));
    let volume = PostProcessingComponent::default();
    scene.world.set_post_processing(camera, Some(volume));
    let items = Warming::plan(&document(&scene)).items;
    let planned = items.iter().filter(|i| matches!(i, Item::RayMesh(_)));
    assert_eq!(planned.count(), 1, "a Static emitter's static meshes");
}

#[test]
fn a_glass_that_traces_lists_what_its_rays_can_hit() {
    let trees = |ray_traced_refraction: bool| {
        let mut scene = scene();
        let glass = MaterialAsset {
            render_mode: rusty_components::RenderMode::Transparent,
            refraction_model: rusty_components::RefractionModel::Sphere,
            ray_traced_refraction,
            ..MaterialAsset::default()
        };
        scene.materials.insert("glass".into(), glass);
        let listed = |scene: &Scene| {
            let items = Warming::plan(&document(scene)).items.into_iter();
            items.filter(|i| matches!(i, Item::RayMesh(_))).count()
        };
        assert_eq!(listed(&scene), 0, "nothing wears it");
        let id = scene.world.ids_with_mesh()[0];
        let worn = MaterialComponent::new("glass");
        scene.world.set_material(id, Some(worn));
        listed(&scene)
    };
    assert_eq!((trees(false), trees(true)), (0, 2), "each geometry once");
}

#[test]
fn a_clump_of_grass_has_its_maps_and_shader_made_ahead() {
    let mut scene = scene();
    let ground = scene.add_entity("Ground".into());
    let grass = rusty_components::GrassRendererComponent {
        material: Some("blades".into()),
        ..Default::default()
    };
    scene.world.set_grass_renderer(ground, Some(grass));
    let blades = MaterialAsset {
        base_color_map: Some(MapRef::from("blades.png")),
        shader: Some("wind".into()),
        ..MaterialAsset::default()
    };
    scene.materials.insert("blades".into(), blades);
    let items = Warming::plan(&document(&scene)).items;
    let map = Item::Texture(MapRef::from("blades.png"), TextureKind::Colour);
    assert!(items.contains(&map), "{items:?}");
    assert!(items.contains(&Item::Shader("wind".into())), "{items:?}");
}

#[test]
fn a_ray_mesh_has_its_own_tree_made_ahead_in_its_meshs_place() {
    let mut scene = scene();
    let ids = scene.world.ids_with_mesh();
    for &id in &ids {
        scene.world.set_static(id, true);
        scene.world.mesh_mut(id).unwrap().ray_mesh = Some("blob".into());
    }
    scene.world.mesh_mut(ids[2]).unwrap().ray_mesh = None;
    let camera = scene.add_entity("Camera".into());
    let mut volume = PostProcessingComponent::default();
    volume.surface_cache.active = true;
    scene.world.set_post_processing(camera, Some(volume));
    let items = Warming::plan(&document(&scene)).items.into_iter();
    let trees: Vec<Item> = items
        .filter(|i| matches!(i, Item::RayMesh(_) | Item::RayShape(_)))
        .collect();
    assert_eq!(trees, [Item::RayMesh(2), Item::RayShape("blob".into())]);
}

#[test]
fn a_particle_trails_texture_is_made_ahead_and_counted_as_used() {
    let mut scene = scene();
    let emitter = scene.add_entity("Sparks".into());
    let mut sparks = rusty_components::particle::ParticleEmitterComponent::default();
    sparks.trails.style.texture = Some(MapRef::from("streak.png"));
    scene.world.set_particles(emitter, Some(sparks));
    let streak = MapRef::from("streak.png");
    let used: Vec<MapRef> = crate::scene::residency::scene_maps(&scene).collect();
    assert!(used.contains(&streak), "{used:?}");
    let items = Warming::plan(&document(&scene)).items;
    let item = Item::Texture(streak, TextureKind::Colour);
    assert!(items.contains(&item), "{items:?}");
}
