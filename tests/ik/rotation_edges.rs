//! The rotation goal's edges: an aim chain refuses it, a weight without a goal does nothing, a
//! dynamic tip is left to physics, the weight is saved and runs repeat exactly.

use glam::Vec3;
use rusty::components::{AnimatorComponent, IkChain, IkConstraint, RigidBodyComponent};

use super::rotation::{local, run, GOAL};
use super::{play, rig_with};

#[test]
fn an_aim_chain_refuses_the_calls_and_a_goalless_weight_leaves_the_tip() {
    let lua = "return { Start = function(id)\n\
      Animator.AddAimIK(id, 'Look', { 'head' })\n\
      local a = Animator.SetIKRotation(id, 'Look', 0, 90, 0) and 1 or 0\n\
      local b = Animator.SetIKRotationWeight(id, 'Look', 1) and 1 or 0\n\
      Transform.SetPosition(Scene.FindEntityByName('Sink'), a, b, 0)\nend }";
    let (scene, _) = rig_with(lua, |s, _| {
        s.add_entity("Sink".to_string());
    });
    let gw = play(scene, 1);
    let s = gw.scene().borrow();
    let sink = s.find_entity_by_name("Sink").unwrap();
    assert_eq!(s.world.transform(sink).unwrap().position, Vec3::ZERO);
    drop(s);
    let (gw, rig) = run("Animator.SetIKRotationWeight(id, 'Arm', 1)\n", 3);
    let (base, _) = run("", 3);
    assert_eq!(local(&gw, rig, "finger"), local(&base, rig, "finger"));
}

#[test]
fn the_rotation_weight_is_saved_and_runs_repeat_exactly() {
    let mut anim = AnimatorComponent::default();
    let chain = IkChain::TwoBone {
        root: "a".into(),
        mid: "b".into(),
        tip: "c".into(),
    };
    let mut c = IkConstraint::new("Arm", chain);
    c.rotation_weight = 0.4;
    anim.set_ik(c.clone());
    let back: AnimatorComponent =
        serde_json::from_str(&serde_json::to_string(&anim).unwrap()).unwrap();
    assert_eq!(back.ik[0].rotation_weight, 0.4);
    let body = format!("{GOAL}Animator.SetIKRotationWeight(id, 'Arm', 0.7)\n");
    let (a, rig) = run(&body, 10);
    let (b, _) = run(&body, 10);
    assert_eq!(local(&a, rig, "finger"), local(&b, rig, "finger"));
}

#[test]
fn a_tip_on_a_dynamic_body_is_left_to_physics() {
    let body = RigidBodyComponent {
        is_kinematic: false,
        use_gravity: false,
        ..rusty::edit::authoring::default_rigidbody()
    };
    let lua = format!(
        "{}",
        super::rotation::script(&format!(
            "{GOAL}Animator.SetIKRotationWeight(id, 'Arm', 1)\n"
        ))
    );
    let (scene, rig) = rig_with(&lua, |s, rig| {
        let tip = s.find_bone(rig, "finger").unwrap();
        s.world.set_rigidbody(tip, Some(body));
    });
    let gw = play(scene, 3);
    let (base, _) = run("", 3);
    assert_eq!(local(&gw, rig, "finger"), local(&base, rig, "finger"));
}
