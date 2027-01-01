use super::*;
use crate::gpu::pipelines::winding::is_mirrored;
use glam::{Mat4, Vec3};

fn cut(cutoff: f32) -> super::super::clips::Cutout {
    super::super::clips::Cutout {
        cutoff,
        textured: true,
        vertex_colors: false,
        mapping: Default::default(),
    }
}

fn batched(
    casters: &[(CasterKey, CasterData)],
    instancing: bool,
) -> (Vec<CasterData>, Vec<CasterBatch>) {
    let mut packed = Vec::new();
    let casters = casters.iter().map(|(k, c)| (k, c)).collect();
    let batches = batch_casters(casters, instancing, &mut packed);
    (packed, batches)
}

fn at(x: f32, bone_base: u32) -> CasterData {
    CasterData::new(Mat4::from_translation(Vec3::X * x), [bone_base, 0])
}

fn mesh(m: &str, n: u32) -> CasterKey {
    let names = ["Box", "Card", "Pillar", "Rig"];
    let handle = names
        .iter()
        .position(|&name| name == m)
        .expect("a test mesh");
    CasterKey {
        facing: Facing::Ccw,
        clip: None,
        mesh: crate::scene::MeshHandle(handle as u32),
        indices: (0..n).into(),
    }
}

#[test]
fn casters_of_one_mesh_become_one_instanced_draw() {
    let casters = vec![
        (mesh("Box", 36), at(0.0, 0)),
        (mesh("Pillar", 96), at(1.0, 0)),
        (mesh("Box", 36), at(2.0, 0)),
    ];
    let (packed, batches) = batched(&casters, true);
    let counts: Vec<_> = batches.iter().map(CasterBatch::counts).collect();
    assert_eq!(counts, [(36, 2), (96, 1)]);
    let xs: Vec<f32> = packed.iter().map(|c| c.model[12]).collect();
    assert_eq!(xs, [0.0, 2.0, 1.0], "a run keeps scene order");
    let (_, solo) = batched(&casters, false);
    assert_eq!(solo.len(), 3, "instancing off: one draw per caster");
}

#[test]
fn skinned_copies_of_one_mesh_share_a_draw_with_their_own_palettes() {
    let casters = vec![
        (mesh("Rig", 900), at(0.0, 1)),
        (mesh("Rig", 900), at(4.0, 31)),
    ];
    let (packed, batches) = batched(&casters, true);
    let counts: Vec<_> = batches.iter().map(CasterBatch::counts).collect();
    assert_eq!(counts, [(900, 2)]);
    let bases: Vec<u32> = packed.iter().map(|c| c.bone_base).collect();
    assert_eq!(bases, [1, 31]);
}

#[test]
fn a_clipped_caster_draws_apart_from_plain_copies_of_its_mesh() {
    let clip = Clip::of(1, 3);
    let clipped = CasterKey {
        clip: Some(clip),
        ..mesh("Box", 36)
    };
    let casters = vec![
        (clipped.clone(), at(0.0, 0).cutout(cut(0.5))),
        (mesh("Box", 36), at(1.0, 0)),
        (clipped, at(2.0, 0)),
    ];
    let (packed, batches) = batched(&casters, true);
    let keys: Vec<_> = batches.iter().map(|b| b.key.clip).collect();
    assert_eq!(keys, [None, Some(clip)]);
    assert_eq!(packed[1].alpha_cutoff, 0.5, "the cutout rides its instance");
}

#[test]
fn a_mirrored_caster_draws_apart_from_unmirrored_copies() {
    let flip = Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
    assert!(is_mirrored(flip) && !is_mirrored(Mat4::IDENTITY));
    let twice = Mat4::from_scale(Vec3::new(-1.0, -1.0, 1.0));
    assert!(!is_mirrored(twice), "two flips are a turn");
    let mirrored = CasterKey {
        facing: Facing::Cw,
        ..mesh("Box", 36)
    };
    let casters = vec![
        (mirrored.clone(), at(0.0, 0)),
        (mesh("Box", 36), at(1.0, 0)),
        (mirrored, at(2.0, 0)),
    ];
    let (_, batches) = batched(&casters, true);
    let runs: Vec<_> = batches.iter().map(|b| (b.key.facing, b.counts())).collect();
    assert_eq!(runs, [(Facing::Ccw, (36, 1)), (Facing::Cw, (36, 2))]);
}

#[test]
fn mirrored_runs_sort_before_the_clip_material() {
    let key = |mirrored: bool, material| CasterKey {
        facing: [Facing::Ccw, Facing::Cw][usize::from(mirrored)],
        clip: Some(Clip::of(1, material)),
        ..mesh("Box", 36)
    };
    let casters = [(true, 3), (false, 4), (true, 4), (false, 3)]
        .map(|(m, mat)| (key(m, mat), at(0.0, 0)))
        .to_vec();
    let (_, batches) = batched(&casters, true);
    let order: Vec<_> = batches
        .iter()
        .map(|b| (b.key.facing, b.key.clip.unwrap().material))
        .collect();
    let (f, m) = (Facing::Ccw, Facing::Cw);
    assert_eq!(order, [(f, 3), (f, 4), (m, 3), (m, 4)]);
}

#[test]
fn a_two_sided_caster_draws_apart_whatever_its_winding() {
    let flip = Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
    use rusty_components::RenderFace::{Back, Both, Front};
    assert_eq!(super::caster_facing(flip, true, Front), Facing::Both);
    assert_eq!(
        super::caster_facing(Mat4::IDENTITY, true, Back),
        Facing::Both
    );
    assert_eq!(super::caster_facing(flip, false, Front), Facing::Cw);
    assert_eq!(
        super::caster_facing(Mat4::IDENTITY, false, Back),
        Facing::Cw
    );
    assert_eq!(
        super::caster_facing(Mat4::IDENTITY, false, Both),
        Facing::Both
    );
    assert_eq!(Facing::Both.cull_mode(), None);
    let both = CasterKey {
        facing: Facing::Both,
        ..mesh("Card", 6)
    };
    let casters = vec![(both, at(0.0, 0)), (mesh("Card", 6), at(1.0, 0))];
    let (_, batches) = batched(&casters, true);
    let facings: Vec<_> = batches.iter().map(|b| b.key.facing).collect();
    assert_eq!(facings, [Facing::Ccw, Facing::Both]);
}
