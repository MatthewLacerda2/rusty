use glam::Vec3;

use super::super::lighting::{start_lighting, LightingBakeParams};
use super::super::probe::bake_scene_probes;
use super::super::progress::BakeLog;
use super::Stage;
use rusty_scene::Scene;

pub(super) fn probed(name: &str, light: usize, reflection: usize) -> (Scene, String) {
    let dir = rusty_test_support::temp::dir().join(format!("rusty_1602_{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("level.scene").to_string_lossy().into_owned();
    let mut scene = Scene::new();
    for i in 0..light {
        let i = scene.probes.add_probe(Vec3::new(i as f32, 1.0, 0.0));
        scene.probes.set_manual(i, true);
    }
    for i in 0..reflection {
        let at = Vec3::new(i as f32 * 4.0, 1.0, 0.0);
        let i = scene.reflection_probes.add(at, Vec3::splat(2.0));
        scene.reflection_probes.edit(i, |p| p.manual = true);
    }
    scene.lighting_settings.reflections.resolution = 16;
    (scene, path)
}

#[test]
fn gpu_the_light_probes_trace_then_each_step_bakes_a_reflection_probe() {
    let (mut scene, path) = probed("steps", 6, 3);
    let params = LightingBakeParams::default();
    let mut job = start_lighting(&scene, Some(&path), None, params).unwrap();
    if !job.report().ran_reflection_bake {
        return;
    }
    let mut lines = Vec::new();
    let mut last = job.stage();
    while !job.step(&mut scene, &mut |l| lines.push(l)).unwrap() {
        let now = job.stage();
        match (last, now) {
            (Stage::Light { done: a, .. }, Stage::Light { done: b, .. }) => {
                assert!(a <= b && b <= 6, "{last:?} → {now:?}")
            }
            (Stage::Reflection { done: a, .. }, Stage::Reflection { done: b, .. }) => {
                assert_eq!(b, a + 1, "one reflection probe a step")
            }
            (Stage::Reflection { .. }, Stage::Light { .. }) => panic!("{last:?} → {now:?}"),
            _ => {}
        }
        last = now;
    }
    job.commit(&mut scene).unwrap();
    for i in 1..=3 {
        let line = format!("Baking reflection probe {i} of 3");
        assert!(lines.contains(&line), "{line} in {lines:?}");
    }
    let light = "Baking light probes: 6 probe(s)";
    let said = lines.iter().filter(|l| *l == light).count();
    assert_eq!(said, 1, "{lines:?}");
    let baked = &scene.reflection_probes.probes;
    assert!(
        baked.iter().all(|p| !p.cubemap_path.is_empty()),
        "every probe baked"
    );
    assert_eq!(job.stage(), Stage::Done);
}

#[test]
fn stepping_bakes_what_one_call_bakes() {
    let (mut stepped, path) = probed("same", 3, 0);
    let (mut whole, _) = probed("same", 3, 0);
    bake_scene_probes(&mut whole, &mut BakeLog::off()).unwrap();
    let params = LightingBakeParams::default();
    let mut job = start_lighting(&stepped, Some(&path), None, params).unwrap();
    while !job.step(&mut stepped, &mut |_| {}).unwrap() {}
    job.commit(&mut stepped).unwrap();
    let sh = |s: &Scene| s.probes.probes().iter().map(|p| p.sh).collect::<Vec<_>>();
    assert_eq!(sh(&stepped), sh(&whole));
}

#[test]
fn unsaved_reflections_refuse_up_front() {
    let (scene, _) = probed("unsaved", 2, 1);
    let params = LightingBakeParams::default();
    let Err(err) = start_lighting(&scene, None, None, params) else {
        panic!("started with no scene path");
    };
    assert!(err.contains("save the scene"), "{err}");
}
