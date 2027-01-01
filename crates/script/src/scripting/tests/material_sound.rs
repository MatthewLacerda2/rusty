use super::collider::manager_with_collider;
use crate::test_temp::lua_path as asset;

#[test]
fn absorption_outlives_a_call_that_leaves_it_out() {
    let (m, _scene, id) = manager_with_collider();
    let felt = asset("felt.physmat");
    let set = |rest: &str| {
        m.eval(&format!(
            "Physics.SetPhysicsMaterial({id}, 0.5, 0{rest}) \
             return (select(5, Physics.GetPhysicsMaterial({id})))"
        ))
        .unwrap()
    };
    assert_eq!(set(", nil, nil, 0.75"), "0.75");
    assert_eq!(set(""), "0.75", "left out");
    m.eval(&format!(
        "Physics.CreateMaterialAsset('{felt}', {{sound_absorption = 0.5}})\n\
         Physics.SetMaterial({id}, '{felt}')"
    ))
    .unwrap();
    assert_eq!(set(""), "0.5", "the asset's, as it was in force");
}

#[test]
fn blocking_outlives_a_call_that_leaves_it_out_and_absorption_does_not_set_it() {
    let (m, _scene, id) = manager_with_collider();
    let glass = asset("glass.physmat");
    let set = |rest: &str| {
        m.eval(&format!(
            "Physics.SetPhysicsMaterial({id}, 0.5, 0{rest}) \
             return (select(6, Physics.GetPhysicsMaterial({id})))"
        ))
        .unwrap()
    };
    assert_eq!(set(""), "1", "the default");
    assert_eq!(set(", nil, nil, nil, 0.5"), "0.5");
    assert_eq!(set(", nil, nil, 0.75"), "0.5", "left out");
    assert!(m
        .eval(&format!(
            "Physics.SetPhysicsMaterial({id}, 0.5, 0, nil, nil, nil, 0/0)"
        ))
        .is_err());
    m.eval(&format!(
        "Physics.CreateMaterialAsset('{glass}', {{sound_blocking = 0.25}})\n\
         Physics.SetMaterial({id}, '{glass}')"
    ))
    .unwrap();
    assert_eq!(set(""), "0.25", "the asset's, as it was in force");
    let read = format!("return Physics.GetMaterialAsset('{glass}').sound_blocking");
    assert_eq!(m.eval(&read).unwrap(), "0.25");
}
