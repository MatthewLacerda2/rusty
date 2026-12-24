use super::super::super::session::Session;

#[test]
fn what_a_script_can_get_wrong_is_an_error() {
    let mut s = Session::new("").expect("an empty session boots");
    s.command("box = Scene.CreateEntity('Box', 'Box')").unwrap();
    for (arguments, why) in [
        ("box, 'no name'", "the name"),
        ("9999, 'oak'", "no entity"),
        ("box, 'oak', {atlas = 64}", "atlas must be"),
        ("box, 'oak', {atlas = 8192}", "atlas must be"),
        ("box, 'oak', {atlas = 200.5}", "atlas must be"),
        ("box, 'oak', {height = 0}", "height must be"),
        ("box, 'oak', {height = 2}", "height must be"),
        ("box, 'oak', {height = 0/0}", "height must be"),
        ("box, 'oak', {height = 'far'}", "height must be"),
        ("box, 'oak', {atlsa = 512}", "unknown option"),
    ] {
        let line = format!("Editor.BakeImpostor({arguments})");
        let refused = s.command(&line).unwrap_err();
        assert!(
            refused.contains("Editor.BakeImpostor") && refused.contains(why),
            "{arguments}: {refused}"
        );
    }
}

#[test]
fn the_options_are_the_bake_s_settings() {
    let lua = mlua::Lua::new();
    let options = lua.load("return {atlas = 300, height = 0.2}").eval();
    let set = super::settings_of(Some(options.unwrap())).unwrap();
    assert_eq!((set.atlas, set.height), (512, Some(0.2)));
    assert_eq!(super::settings_of(None).unwrap(), Default::default());
}
