//! The solid path's group order, read from the layouts' own builders, and the
//! engine's WGSL `@group` of each binding held to the Rust layout at that index,
//! so a reorder on one side alone fails here.

use super::*;
use crate::gpu::bind_layouts as layouts;
use crate::passes::blended::Globals;
use crate::passes::particles::gpu::{draw_layout_entries, step_layout_entries};
use crate::passes::shadows::{caster_entries, light_entries};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Uniform,
    Storage,
    Texture,
    Sampler,
}

#[derive(Debug)]
struct Decl {
    group: u32,
    binding: u32,
    kind: Kind,
    name: String,
}

fn kind_of(ty: &wgpu::BindingType) -> Kind {
    match ty {
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            ..
        } => Kind::Uniform,
        wgpu::BindingType::Buffer { .. } => Kind::Storage,
        wgpu::BindingType::Sampler(_) => Kind::Sampler,
        _ => Kind::Texture,
    }
}

fn number(text: &str) -> u32 {
    let end = text.find(')').expect("a closing paren");
    text[..end].trim().parse().expect("a binding number")
}

fn declared(wgsl: &str) -> Vec<Decl> {
    let mut out = Vec::new();
    for piece in wgsl.split("@group(").skip(1) {
        let group = number(piece);
        let at = piece.find("@binding(").expect("a group's binding");
        let rest = &piece[at + "@binding(".len()..];
        let binding = number(rest);
        let var = &rest[rest.find("var").expect("a binding's var") + 3..];
        let (space, var) = match var.strip_prefix('<') {
            Some(v) => v.split_once('>').expect("a closed address space"),
            None => ("", var),
        };
        let (name, ty) = var.split_once(':').expect("a typed binding");
        let ty = ty.trim_start();
        let kind = match space {
            "uniform" => Kind::Uniform,
            s if s.starts_with("storage") => Kind::Storage,
            _ if ty.starts_with("sampler") => Kind::Sampler,
            _ => Kind::Texture,
        };
        let name = name.trim().to_string();
        out.push(Decl {
            group,
            binding,
            kind,
            name,
        });
    }
    out
}

fn engine_wgsl(path: &str) -> String {
    let dir = rusty_shadergen::engine_shader_dir();
    std::fs::read_to_string(format!("{dir}/{path}")).expect("an engine shader")
}

/// One side of each `#ifdef STATIC_RAYS`.
fn variant(wgsl: &str, traced: bool) -> String {
    let mut keep = true;
    let lines = wgsl.lines().filter(|line| {
        match line.trim() {
            "#ifdef STATIC_RAYS" => keep = traced,
            "#ifndef STATIC_RAYS" => keep = !traced,
            "#else" => keep = !keep,
            "#endif" => keep = true,
            _ => return keep,
        }
        false
    });
    lines.map(|line| format!("{line}\n")).collect()
}

fn assert_in_layout(decl: &Decl, groups: &[Option<&[wgpu::BindGroupLayoutEntry]>; COUNT]) {
    let layout = groups
        .get(decl.group as usize)
        .copied()
        .flatten()
        .unwrap_or_else(|| {
            panic!(
                "{} sits at group {}, a gap in its layout",
                decl.name, decl.group
            )
        });
    let entry = layout.iter().find(|e| e.binding == decl.binding);
    let found = entry.map(|e| kind_of(&e.ty));
    assert_eq!(
        found,
        Some(decl.kind),
        "`{}` (@group({}) @binding({})) is not what the Rust layout at that index holds: \
         read the index from `rusty_shadergen::groups` on both sides",
        decl.name,
        decl.group,
        decl.binding
    );
}

fn four<T>(global: T, scene: T, material: T, draw: T) -> Groups<T> {
    Groups {
        global,
        scene: Some(scene),
        material: Some(material),
        draw,
    }
}

fn caster<T>(global: T, draw: T, material: Option<T>) -> Groups<T> {
    Groups {
        global,
        scene: None,
        material,
        draw,
    }
}

fn authored() -> String {
    let mut wgsl = rusty_shadergen::params::uniform_decl();
    for slot in rusty_shadergen::textures::SLOTS {
        wgsl.push_str(&rusty_shadergen::textures::decl(slot));
    }
    wgsl
}

#[test]
fn the_indices_put_the_per_draw_group_last_and_the_scene_group_off_set_one() {
    assert_eq!(DRAW as usize, COUNT - 1);
    assert_eq!((MATERIAL, SCENE), (1, 2));
    let mut all = [GLOBAL, SCENE, MATERIAL, DRAW];
    all.sort_unstable();
    assert_eq!(all, [0, 1, 2, 3], "one index each");
}

#[test]
fn every_solid_layout_puts_its_draw_group_last_and_its_material_at_its_index() {
    let solid = [
        ("forward", four("global", "scene", "material", "draw")),
        ("particles", four("global", "depth", "material", "draw")),
        ("shadow clip", caster("light", "draw", Some("material"))),
    ];
    for (name, groups) in solid {
        let at = groups.ordered();
        assert_eq!(at[COUNT - 1], Some("draw"), "{name}: {at:?}");
        assert_eq!(at[MATERIAL as usize], Some("material"), "{name}: {at:?}");
    }
    let plain = caster("light", "draw", None).ordered();
    assert_eq!(plain, [Some("light"), None, None, Some("draw")]);
}

#[test]
fn the_forward_wgsl_declares_each_binding_in_its_rust_group() {
    let (g, d, m, s) = (
        layouts::camera_lighting_entries(),
        layouts::entity_bones_entries(),
        layouts::material_entries(),
        layouts::shadow_entries(),
    );
    let groups = four(&g[..], &s[..], &m[..], &d[..]).ordered();
    let mut wgsl = engine_wgsl("forward/bindings.wgsl");
    wgsl.push_str(&engine_wgsl("forward/skin.wgsl"));
    let decls = declared(&wgsl);
    assert!(decls.len() > 40, "parsed {} bindings", decls.len());
    for decl in &decls {
        assert_in_layout(decl, &groups);
    }
    for decl in &declared(&authored()) {
        assert_eq!(decl.group, MATERIAL, "{decl:?}");
        assert_in_layout(decl, &groups);
    }
}

#[test]
fn a_dissolves_births_declare_each_binding_beside_the_scene_groups() {
    let scene = crate::passes::particles::gpu::dust::dust_entries();
    let groups = four(&[][..], &scene[..], &[][..], &[][..]).ordered();
    let decls = declared(&engine_wgsl("forward/dust.wgsl"));
    assert_eq!(decls.len(), 3);
    for decl in &decls {
        assert_in_layout(decl, &groups);
    }
}

#[test]
fn the_shadow_stage_declares_each_caster_binding_at_its_rust_group() {
    let (light, casters, material) = (
        light_entries(),
        caster_entries(),
        layouts::material_entries(),
    );
    let groups = caster(&light[..], &casters[..], Some(&material[..])).ordered();
    let mut wgsl = engine_wgsl("forward/bindings.wgsl");
    wgsl.push_str(&engine_wgsl("forward/skin.wgsl"));
    wgsl.push_str(&engine_wgsl("forward/shadow_caster.wgsl"));
    wgsl.push_str(&authored());
    let decls = declared(&wgsl);
    for (index, entries) in groups.iter().enumerate() {
        for entry in entries.iter().flat_map(|e| e.iter()) {
            let found = decls
                .iter()
                .find(|d| d.group as usize == index && d.binding == entry.binding);
            assert_eq!(
                found.map(|d| d.kind),
                Some(kind_of(&entry.ty)),
                "the shadow layout's group {index} binding {} has no WGSL twin there",
                entry.binding
            );
        }
    }
}

#[test]
fn the_particle_wgsl_declares_each_binding_in_its_rust_group() {
    let (global, depth, sprite) = (
        layouts::camera_lighting_entries(),
        layouts::scene_depth_entries(),
        crate::gpu::layout_entries::texture_entries(),
    );
    let (globals, draw, step) = (
        Globals::entries(),
        draw_layout_entries(),
        step_layout_entries(),
    );
    let cpu = four(&global[..], &depth[..], &sprite[..], &globals[..]).ordered();
    let gpu = four(&global[..], &depth[..], &sprite[..], &draw[..]).ordered();
    let shared = engine_wgsl("particles/gpu.wgsl");
    let emitter = declared(&variant(&shared, false));
    let drawn = declared(&engine_wgsl("particles.wgsl"));
    assert!(drawn.len() > 10, "parsed {} bindings", drawn.len());
    for decl in drawn.iter().chain(&emitter) {
        let groups = if decl.name.starts_with("gpu_") {
            &gpu
        } else {
            &cpu
        };
        assert_in_layout(decl, groups);
        if decl.group == DRAW && !decl.name.starts_with("gpu_") {
            assert_in_layout(decl, &gpu);
        }
    }
    // The traced step's emitter sits at `GLOBAL`: the ray tree takes `DRAW`'s index.
    let mut traced = draw_only(&step[..]);
    traced.swap(GLOBAL as usize, DRAW as usize);
    let step_file = engine_wgsl("particles_step.wgsl");
    for (side, stepped) in [(false, draw_only(&step[..])), (true, traced)] {
        for wgsl in [&step_file, &shared] {
            for decl in &declared(&variant(wgsl, side)) {
                assert_in_layout(decl, &stepped);
            }
        }
    }
}

#[test]
fn a_swapped_group_is_caught() {
    let (g, d, m, s) = (
        layouts::camera_lighting_entries(),
        layouts::entity_bones_entries(),
        layouts::material_entries(),
        layouts::shadow_entries(),
    );
    let groups = four(&g[..], &d[..], &m[..], &s[..]).ordered();
    let mut wgsl = engine_wgsl("forward/bindings.wgsl");
    wgsl.push_str(&engine_wgsl("forward/skin.wgsl"));
    let decls = declared(&wgsl);
    let caught = std::panic::catch_unwind(|| {
        for decl in &decls {
            assert_in_layout(decl, &groups);
        }
    });
    assert!(caught.is_err(), "a swap must fail the agreement check");
}
