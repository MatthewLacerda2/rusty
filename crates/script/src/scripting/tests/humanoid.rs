use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;

use super::assets::manager;
use rusty_edit::asset_instance::instantiate_asset;
use rusty_scene::Scene;
use rusty_test_support::models::anim::{animated_buffer, ANIMATED_GLTF};

fn model(
    dir: &std::path::Path,
    name: &str,
    clip: &str,
    from: &[&std::path::Path],
) -> std::path::PathBuf {
    let bin = animated_buffer();
    rusty_edit::asset_instance::humanoid_fixture::write(
        dir,
        name,
        clip,
        from,
        (ANIMATED_GLTF, &bin),
    )
    .unwrap()
}

#[test]
fn the_assets_api_reads_the_map_and_borrows_clips_into_the_scene() {
    let dir = rusty_test_support::temp::dir().join("rusty_humanoid_api");
    let a = model(&dir, "a.gltf", "Wave", &[]);
    let b = model(&dir, "b.gltf", "Idle", &[]);
    let (a, b) = (a.to_string_lossy(), b.to_string_lossy());
    let mut raw = Scene::new();
    let id = instantiate_asset(&mut raw, &format!("{b}::Animated"), None, Vec3::ZERO).unwrap();
    let scene = Rc::new(RefCell::new(raw));
    let lua = format!(
        "local a, b = {a:?}, {b:?}
         local h = Assets.GetHumanoid(b)
         assert(h.bones.Hips == 'Joint0' and h.bones.Spine == 'Joint1', 'the sidecar map')
         assert(#h.clipsFrom == 0 and h.problems[1]:find('Head'), tostring(h.problems[1]))
         assert(Assets.SetHumanoid(b, {{ clipsFrom = {{ a }} }}) == 1)
         assert(Assets.GetHumanoid(b).clipsFrom[1] == a)
         assert(Assets.SetHumanoid(b, {{ clipsFrom = {{ a }} }}) == 0, 'unchanged')
         local ok, err = pcall(Assets.SetHumanoid, b, {{ bones = {{ Tail = 'x' }} }})
         assert(not ok and tostring(err):find('Tail'), tostring(err))
         Assets.SetHumanoid(b, {{ bones = {{ Spine = false }} }})
         assert(Assets.GetHumanoid(b).bones.Spine == nil, 'back to the guess, which finds none')"
    );
    manager(&scene).exec(&lua).unwrap();
    let scene = scene.borrow();
    let clips: Vec<_> = (scene.world.mesh(id).unwrap().clips.iter())
        .map(|c| c.name.clone())
        .collect();
    assert_eq!(clips, ["Idle", "Wave"]);
}

#[test]
fn a_misspelled_humanoid_key_is_refused() {
    let dir = rusty_test_support::temp::dir().join("rusty_humanoid_unknown_key");
    let b = model(&dir, "b.gltf", "Idle", &[]);
    let b = b.to_string_lossy();
    let mut raw = Scene::new();
    instantiate_asset(&mut raw, &format!("{b}::Animated"), None, Vec3::ZERO).unwrap();
    let scene = Rc::new(RefCell::new(raw));
    let lua = format!(
        "local ok, err = pcall(Assets.SetHumanoid, {b:?}, {{ clipFrom = {{}} }})
         assert(not ok and tostring(err):find('unknown key \"clipFrom\"'), tostring(err))
         local h = Assets.GetHumanoid({b:?})
         assert(Assets.SetHumanoid({b:?}, h) == 0, 'a Get table goes back unchanged')"
    );
    manager(&scene).exec(&lua).unwrap();
}
