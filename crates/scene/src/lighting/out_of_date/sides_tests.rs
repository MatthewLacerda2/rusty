use super::watch_tests::{bake, baked, row, whats};
use super::ChangeKind;
use crate::create::default_light;
use rusty_components::mesh::Vertex;
use rusty_components::{
    BlendMode, LightComponent, LightMode, MaterialAsset, MeshComponent, RenderFace, RenderMode,
    UvMapping,
};

#[test]
fn a_render_face_changed_since_the_bake_reports_its_mesh_changed() {
    let (mut scene, _) = baked();
    for face in [RenderFace::Back, RenderFace::Both] {
        scene.materials.get_mut("stone").unwrap().render_face = face;
        assert_eq!(whats(&scene), [row(ChangeKind::Mesh, "Floor", "changed")]);
    }
    scene.materials.get_mut("stone").unwrap().render_face = RenderFace::Front;
    assert_eq!(whats(&scene), []);
}

/// They decide how much of its emission a Transparent surface casts; an opaque one reads neither.
#[test]
fn a_blend_changed_since_the_bake_reports_its_mesh_changed() {
    let (mut scene, _) = baked();
    let changed = [row(ChangeKind::Mesh, "Floor", "changed")];
    for opaque in [true, false] {
        let stone = |s: &mut crate::Scene, blend, preserve| {
            let m = s.materials.get_mut("stone").unwrap();
            (m.blend_mode, m.preserve_specular) = (blend, preserve);
        };
        if !opaque {
            scene.materials.get_mut("stone").unwrap().render_mode = RenderMode::Transparent;
            bake(&mut scene);
        }
        for (blend, preserve) in [(BlendMode::Premultiply, true), (BlendMode::Alpha, false)] {
            stone(&mut scene, blend, preserve);
            assert_eq!(whats(&scene).is_empty(), opaque, "{blend:?}");
            assert!(opaque || whats(&scene) == changed);
        }
        stone(&mut scene, BlendMode::Alpha, true);
        assert_eq!(whats(&scene), []);
    }
}

/// Its own light passes it and it takes no lightmap, though the bake reads no realtime light.
#[test]
fn a_light_put_on_a_baked_mesh_reports_it_changed() {
    let (mut scene, [floor, ..]) = baked();
    let light = LightComponent {
        mode: LightMode::Realtime,
        ..default_light()
    };
    scene.world.set_light(floor, Some(light));
    assert_eq!(whats(&scene), [row(ChangeKind::Mesh, "Floor", "changed")]);
}

fn remesh(scene: &mut crate::Scene, id: u32, vertices: &[Vertex]) {
    let indices = scene.world.mesh(id).unwrap().indices.to_vec();
    let mesh = MeshComponent::new("Block", vertices.to_vec(), indices);
    scene.world.set_mesh(id, Some(mesh));
}

/// An opaque surface reads none of them, a Transparent one only its vertices' alpha, where asked.
#[test]
fn a_cutouts_holes_moved_since_the_bake_report_its_mesh_changed() {
    let changed = [row(ChangeKind::Mesh, "Floor", "changed")];
    for mode in [
        RenderMode::Opaque,
        RenderMode::Transparent,
        RenderMode::Cutout,
    ] {
        let (mut scene, [floor, ..]) = baked();
        let stone = scene.materials.get_mut("stone").unwrap();
        (stone.render_mode, stone.vertex_colors) = (mode, true);
        assert_eq!(whats(&scene).is_empty(), mode == RenderMode::Opaque);
        bake(&mut scene);
        let cut = mode == RenderMode::Cutout;
        type Edit = fn(&mut MaterialAsset);
        let edits: [Edit; 4] = [
            |m| m.alpha_cutoff = 0.9,
            |m| m.tiling = [3.0, 1.0],
            |m| m.offset = [0.0, 0.5],
            |m| m.uv_mapping = UvMapping::Planar,
        ];
        for edit in edits {
            let was = scene.materials["stone"].clone();
            edit(scene.materials.get_mut("stone").unwrap());
            assert_eq!(whats(&scene) == changed, cut, "{mode:?}");
            *scene.materials.get_mut("stone").unwrap() = was;
        }
        let mut vertices = scene.world.mesh(floor).unwrap().vertices.to_vec();
        vertices[0].tex_coords[0] += 0.25;
        remesh(&mut scene, floor, &vertices);
        assert_eq!(whats(&scene) == changed, cut, "{mode:?} UV");
        bake(&mut scene);
        vertices[0].color[3] = 7;
        remesh(&mut scene, floor, &vertices);
        let read = mode != RenderMode::Opaque;
        assert_eq!(whats(&scene) == changed, read, "{mode:?} alpha");
    }
}

#[test]
fn a_surface_shader_changed_since_the_bake_reports_its_mesh_changed() {
    let (mut scene, [floor, ..]) = baked();
    let changed = [row(ChangeKind::Mesh, "Floor", "changed")];
    type Edit = fn(&mut MaterialAsset);
    let values: [Edit; 3] = [
        |m| drop(m.shader_params.insert("tint.color".into(), vec![1.0; 3])),
        |m| drop(m.shader_textures.insert("mask".into(), "m.png".into())),
        |m| m.tiling = [3.0, 1.0],
    ];
    for shader in [None, Some("neon".to_string())] {
        scene.materials.get_mut("stone").unwrap().shader = shader.clone();
        assert_eq!(whats(&scene) == changed, shader.is_some());
        bake(&mut scene);
        for edit in values {
            let was = scene.materials["stone"].clone();
            edit(scene.materials.get_mut("stone").unwrap());
            assert_eq!(whats(&scene) == changed, shader.is_some());
            *scene.materials.get_mut("stone").unwrap() = was;
        }
        let mut vertices = scene.world.mesh(floor).unwrap().vertices.to_vec();
        vertices[0].tex_coords[0] += 0.25;
        remesh(&mut scene, floor, &vertices);
        assert_eq!(whats(&scene) == changed, shader.is_some(), "UV");
    }
}
