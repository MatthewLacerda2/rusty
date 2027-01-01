use crate::session::Session;

/// A floor and two rooms' walls with a door, saved.
fn level(name: &str) -> Session {
    let path = rusty_test_support::temp::lua_path(&format!("sound_{name}.scene"));
    let s = Session::new("").expect("an empty session boots");
    let build = format!(
        "local function box(x, y, z, sx, sy, sz)
           local id = Scene.CreateEntity('Wall', 'Box')
           Transform.SetPosition(id, x, y, z) Transform.SetLocalScale(id, sx, sy, sz)
           Scene.SetStatic(id, true)
         end
         box(5, -0.25, 3, 11, 0.5, 7) box(5, 3.25, 3, 11, 0.5, 7)
         box(-0.25, 1.5, 3, 0.5, 3, 7) box(10.25, 1.5, 3, 0.5, 3, 7)
         box(5, 1.5, -0.25, 10, 3, 0.5) box(5, 1.5, 6.25, 10, 3, 0.5)
         box(5, 1.5, 1.25, 0.5, 3, 2.5) box(5, 1.5, 4.75, 0.5, 3, 2.5)
         Scene.Save('{path}')"
    );
    s.eval(&build).unwrap();
    s
}

#[test]
fn a_bake_answers_its_counts_and_the_report_holds_them() {
    let s = level("bake");
    let read = "local r = Audio.BakePaths() local b = Audio.GetBakeReport()
        return r.openings .. ' ' .. tostring(r.zones == b.zones and r.points == b.points
            and r.links == b.links and r.bytes == b.outputBytes and r.bytes > 0)";
    assert_eq!(s.eval(read).unwrap(), "1 true");
}

#[test]
fn a_setting_is_kept_for_the_next_bake_and_a_wrong_one_changes_nothing() {
    let s = level("settings");
    let count =
        |s: &Session, call: &str| s.eval(&format!("return Audio.BakePaths({call}).openings"));
    assert_eq!(count(&s, "{ min_opening = 2 }").unwrap(), "0", "a 1 m door");
    assert_eq!(count(&s, "").unwrap(), "0", "as asked before");
    for bad in [
        "{ min_openings = 1 }",
        "{ min_zone = -1 }",
        "{ min_opening = 0/0 }",
    ] {
        let why = count(&s, bad).unwrap_err();
        assert!(why.contains("Audio.BakePaths"), "{why}");
    }
    assert_eq!(count(&s, "{ min_opening = 0.5 }").unwrap(), "1");
}

#[test]
fn drawing_them_draws_every_link_and_nothing_with_none() {
    let s = level("draw");
    assert_eq!(s.eval("return Debug.DrawSoundPaths()").unwrap(), "0");
    let drawn = "local r = Audio.BakePaths() local n = Debug.DrawSoundPaths(5)
        return n >= r.links + 12 * r.zones + 3 * r.points - 6 * r.openings";
    assert_eq!(s.eval(drawn).unwrap(), "true");
}

#[test]
fn a_scene_keeps_its_room_reverb_setting_and_the_report_says_how_each_zone_rings() {
    let s = level("rings");
    let read = "Audio.BakePaths() local z = Audio.GetBakeReport().mostPoints[1]
        return z.decayTime > 0.1 and z.wet > 0 and Audio.GetRoomReverb()";
    assert_eq!(s.eval(read).unwrap(), "true");
    let path = rusty_test_support::temp::lua_path("sound_rings.scene");
    let kept = format!(
        "Audio.SetRoomReverb(false) Scene.Save('{path}') Scene.New()
         local fresh = Audio.GetRoomReverb() Scene.Load('{path}')
         return tostring(fresh) .. ' ' .. tostring(Audio.GetRoomReverb())"
    );
    assert_eq!(s.eval(&kept).unwrap(), "true false");
}

#[test]
fn an_unsaved_scene_is_refused() {
    let s = Session::new("").expect("an empty session boots");
    let why = s.eval("Audio.BakePaths()").unwrap_err();
    assert!(why.contains("save the scene"), "{why}");
}
