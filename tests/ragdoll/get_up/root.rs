//! Where the root goes and which clip plays: under the body, on the ground,
//! turned so the clip's first frame overlies the body, whatever way it fell.

use glam::Vec3;
use rusty::scene::skeleton::Lie;

use super::{get_up, lying, rig, CLIPS, FIRST_HIPS};

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z).normalize()
}

#[test]
fn the_root_lands_under_the_body_turned_so_the_first_frame_overlies_it() {
    for (yaw, face_up) in [(0.0, true), (1.2, true), (-2.5, false), (3.0, false)] {
        let at = Vec3::new(0.6, 0.0, -0.8);
        let (mut gw, rig) = lying(at, yaw, face_up);
        let (hips, head) = {
            let s = gw.scene().borrow();
            let at = |n: &str| s.world.world_position(rig::bone(&s, rig, n));
            (at("Hips"), at("Head"))
        };
        let want = if face_up { Lie::FaceUp } else { Lie::FaceDown };
        assert_eq!(get_up(&gw, rig), Some(want), "yaw {yaw}");
        crate::play::run(&mut gw, 1);
        let s = gw.scene().borrow();
        let root = s.world.world_position(rig);
        assert!(root.y.abs() < 1e-3, "yaw {yaw}: on the floor, at {root}");
        let turn = s.world.world_rotation(rig);
        assert!(
            (turn * Vec3::Y).abs_diff_eq(Vec3::Y, 1e-4),
            "it stays upright"
        );
        let first = s.world.transform_point(rig, FIRST_HIPS);
        let off = Vec3::new(first.x - hips.x, 0.0, first.z - hips.z);
        assert!(
            off.length() < 1e-3,
            "yaw {yaw}: the first frame's hips over the body's: {off}"
        );
        // The clip's first frame lies along -Z (on its back) or +Z (front).
        let lies = if face_up { -Vec3::Z } else { Vec3::Z };
        let angle = flat(turn * lies).angle_between(flat(head - hips));
        assert!(
            angle < 0.01,
            "yaw {yaw}: the clip's head toward the body's, {angle} rad off"
        );
    }
}

#[test]
fn get_up_needs_an_enabled_ragdoll() {
    let (gw, rig) = lying(Vec3::ZERO, 0.0, true);
    gw.scene()
        .borrow_mut()
        .set_ragdoll(rig, false, |_| None)
        .unwrap();
    let s = &mut gw.scene().borrow_mut();
    assert!(s.get_up(rig, CLIPS, 0.5).is_err(), "not enabled");
    let bare = s.add_entity("Bare".to_string());
    assert!(s.get_up(bare, CLIPS, 0.5).is_err(), "no ragdoll");
}

/// On tick 90 a script gets the fallen body up and writes what the calls
/// returned into a marker's position: `x` 1 for `"FaceUp"`, `y` 1 for a `nil`
/// from an entity with no ragdoll.
#[test]
fn ragdoll_get_up_in_lua_says_which_clip_and_nil_without_a_ragdoll() {
    let mut scene = rusty::scene::Scene::new();
    rig::floor(&mut scene);
    let rig = rig::character(&mut scene, Vec3::ZERO, false);
    super::lay(&mut scene, rig, Vec3::ZERO, 0.0, true);
    let marker = scene.add_entity("Marker".to_string());
    let src = format!(
        "local n = 0\n\
         local clips = {{ face_up = 'GetUpBack', face_down = 'GetUpFront', duration = 0.5 }}\n\
         return {{ Update = function(id)\n\
           n = n + 1\n\
           if n ~= 90 then return end\n\
           local bare = Ragdoll.GetUp({marker}, clips)\n\
           local lie = Ragdoll.GetUp(id, clips)\n\
           Transform.SetPosition({marker}, lie == 'FaceUp' and 1 or 0, bare == nil and 1 or 0, 0)\n\
         end }}"
    );
    crate::play::attach_script(&mut scene, rig, "rusty_2711_get_up.lua", &src);
    let mut gw = super::fallen(scene, rig);
    crate::play::run(&mut gw, 1);
    let s = gw.scene().borrow();
    assert_eq!(s.world.world_position(marker), Vec3::new(1.0, 1.0, 0.0));
    assert!(!s.ragdoll_enabled(rig), "it is getting up");
}

/// The ray down starts inside the trigger and passes through it.
#[test]
fn a_trigger_around_the_fallen_body_is_not_the_ground() {
    use rusty::components::{ColliderComponent, ColliderShape};
    let mut scene = rusty::scene::Scene::new();
    rig::floor(&mut scene);
    let zone = scene.add_entity("Zone".to_string());
    scene.world.transform_mut(zone).unwrap().position = Vec3::new(0.0, 1.0, 0.0);
    scene.world.set_static(zone, true);
    let size = Vec3::new(6.0, 2.0, 6.0);
    let collider = ColliderComponent {
        shape: ColliderShape::Box { size },
        is_trigger: true,
        ..rusty::edit::authoring::default_collider()
    };
    scene.world.set_collider(zone, Some(collider));
    let rig = rig::character(&mut scene, Vec3::ZERO, false);
    super::lay(&mut scene, rig, Vec3::ZERO, 0.0, true);
    let mut gw = super::fallen(scene, rig);
    assert!(get_up(&gw, rig).is_some());
    crate::play::run(&mut gw, 1);
    let root = gw.scene().borrow().world.world_position(rig);
    assert!(root.y.abs() < 1e-3, "on the floor, not the hips: at {root}");
}
