use super::super::super::session::Session;

#[test]
fn what_a_script_can_get_wrong_is_an_error() {
    let mut s = Session::new("").expect("an empty session boots");
    s.command("box = Scene.CreateEntity('Box', 'Box')").unwrap();
    s.command("empty = Scene.CreateEntity('Empty')").unwrap();
    for (arguments, why) in [
        ("box, 'no name'", "the name"),
        ("9999, 'oak'", "no entity"),
        ("empty, 'oak'", "shows no mesh"),
        ("box, 'oak', {fill = 0}", "fill must be"),
        ("box, 'oak', {fill = 1.5}", "fill must be"),
        ("box, 'oak', {fill = 0/0}", "fill must be"),
        ("box, 'oak', {fill = 'half'}", "fill must be"),
        ("box, 'oak', {fil = 1}", "unknown option"),
    ] {
        let line = format!("Editor.BakeRayMesh({arguments})");
        let refused = s.command(&line).unwrap_err();
        assert!(
            refused.contains("Editor.BakeRayMesh") && refused.contains(why),
            "{arguments}: {refused}"
        );
    }
}
