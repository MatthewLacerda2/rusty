use glam::{Mat4, Vec3};

use super::{track, wanted, HistoryKey, MotionHistory};
use crate::postfx::params::PostSource;
use crate::InstanceData;
use rusty_components::CameraComponent;
use rusty_core::settings::graphics_options::GraphicsOption;
use rusty_core::settings::GraphicsSettings;
use rusty_scene::SceneId;

pub(super) fn key(scene: SceneId, base: Option<u32>) -> HistoryKey {
    HistoryKey {
        scene,
        base,
        playing: false,
        cuts: 0,
        origin: Vec3::ZERO,
    }
}

pub(super) fn one(m: Mat4) -> [(Option<u32>, Mat4); 1] {
    [(Some(1), m)]
}

fn at(x: f32) -> Mat4 {
    Mat4::from_translation(Vec3::X * x)
}

#[test]
fn a_camera_reprojects_through_last_frame_and_a_cut_forgets_it() {
    let (scene, mut h) = (SceneId::next(), MotionHistory::default());
    assert_eq!(
        h.begin(key(scene, Some(1)), &one(at(1.0))),
        [at(1.0)],
        "first frame"
    );
    h.end();
    assert_eq!(h.begin(key(scene, Some(1)), &one(at(2.0))), [at(1.0)]);
    h.end();
    assert_eq!(h.begin(key(scene, Some(2)), &one(at(3.0))), [at(3.0)]);
    h.end();
    assert_eq!(
        h.begin(key(SceneId::next(), Some(2)), &one(at(4.0))),
        [at(4.0)]
    );
}

#[test]
fn an_entity_has_last_frames_pose_only_if_it_was_drawn_then() {
    let (k, mut h) = (key(SceneId::next(), None), MotionHistory::default());
    h.begin(k, &one(Mat4::IDENTITY));
    h.record((7, 7), at(1.0), &[]);
    assert!(
        h.pose((7, 7)).is_none(),
        "this frame's pose is next frame's history"
    );
    h.end();
    h.begin(k, &one(Mat4::IDENTITY));
    assert_eq!(h.pose((7, 7)).map(|p| p.0), Some(at(1.0)));
    h.end();
    h.begin(k, &one(Mat4::IDENTITY));
    assert!(h.pose((7, 7)).is_none(), "not drawn last frame: no history");
    h.clear();
    assert!(h.pose((7, 7)).is_none());
}

#[test]
fn track_gives_an_instance_its_last_pose_and_palette() {
    let (k, mut h) = (key(SceneId::next(), None), MotionHistory::default());
    let (mut joints, mut first) = (Vec::new(), InstanceData::IDENTITY);
    let rig = [at(1.0), at(2.0)];
    h.begin(k, &one(Mat4::IDENTITY));
    track(&mut h, (3, 3), (at(5.0), &rig), &mut joints, &mut first);
    assert_eq!(first.motion, 0, "a first draw moves with the camera only");
    assert!(joints.is_empty(), "and appends nothing");
    h.end();

    h.begin(k, &one(Mat4::IDENTITY));
    let (mut joints, mut second) = (vec![[0.0; 16]; 2], InstanceData::IDENTITY);
    track(&mut h, (3, 3), (at(6.0), &rig), &mut joints, &mut second);
    assert_eq!(
        second.motion, 3,
        "after this frame's palette and the identity"
    );
    assert_eq!(joints[2], at(5.0).to_cols_array(), "last frame's matrix");
    assert_eq!(joints[3..], [at(1.0), at(2.0)].map(|m| m.to_cols_array()));
    h.end();

    h.begin(k, &one(Mat4::IDENTITY));
    let (mut joints, mut third) = (Vec::new(), InstanceData::IDENTITY);
    track(
        &mut h,
        (3, 3),
        (at(7.0), &rig[..1]),
        &mut joints,
        &mut third,
    );
    assert_eq!(third.motion, 1);
    assert_eq!(joints, [at(6.0), at(1.0)].map(|m| m.to_cols_array()));
    h.end();

    h.begin(k, &one(Mat4::IDENTITY));
    let mut joints = Vec::new();
    track(&mut h, (3, 3), (at(8.0), &[]), &mut joints, &mut third);
    assert_eq!(joints, [at(7.0).to_cols_array()]);
}

#[test]
fn velocity_is_written_only_where_motion_blur_runs() {
    fn post(camera: &CameraComponent) -> PostSource<'_> {
        PostSource {
            camera: Some(camera),
            volume: None,
        }
    }
    let mut cam = CameraComponent {
        motion_blur_active: true,
        ..CameraComponent::default()
    };
    assert!(wanted(post(&cam), Default::default(), true, false));
    assert!(
        !wanted(post(&cam), Default::default(), false, false),
        "no full post-FX"
    );
    let high = GraphicsSettings::default();
    assert!(!wanted(PostSource::default(), high, true, false));
    assert!(
        !wanted(post(&cam), high, true, true),
        "the Scene view never blurs"
    );
    let mut off = GraphicsSettings::default();
    off.options.set(GraphicsOption::MotionBlur, false);
    assert!(
        !wanted(post(&cam), off, true, false),
        "the player turned it off"
    );
    cam.motion_blur_active = false;
    assert!(!wanted(post(&cam), Default::default(), true, false));
}

#[test]
fn an_instance_is_16_bytes_its_history_in_the_joints() {
    assert_eq!(std::mem::size_of::<InstanceData>(), 16);
}

#[test]
fn a_still_object_keeps_no_joint_and_a_reused_slot_starts_with_no_pose() {
    let (k, mut h) = (key(SceneId::next(), None), MotionHistory::default());
    let mut frame = |h: &mut MotionHistory, (slot, id), model| {
        let (mut joints, mut instance) = (Vec::new(), InstanceData::IDENTITY);
        h.begin(k, &one(Mat4::IDENTITY));
        track(h, (slot, id), (model, &[]), &mut joints, &mut instance);
        h.end();
        (instance.motion, joints.len())
    };
    assert_eq!(frame(&mut h, (2, 9), at(1.0)), (0, 0), "first drawn");
    assert_eq!(
        frame(&mut h, (2, 9), at(1.0)),
        (0, 0),
        "still: its matrix is last frame's"
    );
    assert_eq!(
        frame(&mut h, (2, 9), at(2.0)),
        (1, 1),
        "moved: last frame's matrix"
    );
    assert_eq!(
        frame(&mut h, (2, 4), at(5.0)),
        (0, 0),
        "slot 2 now holds entity 4"
    );
    assert_eq!(frame(&mut h, (2, 4), at(6.0)), (1, 1));
}
