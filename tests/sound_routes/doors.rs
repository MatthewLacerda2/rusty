use super::*;

#[test]
fn a_radio_in_the_next_room_is_heard_from_the_doorway_until_its_door_shuts() {
    let mut s = play(&(rooms(0.0, "Radio") + CAMERA + DOOR), "door");
    step(&mut s, 1);
    let [_, pan, metres, share] = heard(&s, "Radio");
    assert!(pan < -0.15 && share > 0.5, "{pan} {share}");
    assert!((metres - 8.94).abs() < 0.6, "by the doorway: {metres}");
    let drawn = "return Debug.DrawSoundPaths()";
    let count = |s: &Session| s.eval(drawn).unwrap().parse::<usize>().unwrap();
    let open = count(&s);
    s.eval("AudioPortal.SetOpen(Scene.FindEntityByName('Door'), false)")
        .unwrap();
    step(&mut s, 20);
    let [_, pan, metres, share] = heard(&s, "Radio");
    assert!(pan.abs() < 1e-3, "straight ahead, through the wall: {pan}");
    assert_eq!((metres, share), (0.0, 0.0));
    assert_eq!(open - count(&s), 2, "listener, doorway, radio");
    s.command("Editor.ExitPlay()").unwrap();
    let open = "return AudioPortal.GetOpen(Scene.FindEntityByName('Door'))";
    assert_eq!(s.eval(open).unwrap(), "true", "Stop undoes the script's");
    s.command("Editor.EnterPlay()").unwrap();
    step(&mut s, 1);
    assert!(heard(&s, "Radio")[1] < -0.15, "and the next Play hears it");
}

#[test]
fn a_swung_leaf_leaves_its_portal_in_the_doorway() {
    let mut s = play(&(rooms(0.0, "Radio") + CAMERA + DOOR), "leaf");
    step(&mut s, 1);
    s.eval("Transform.SetPosition(Scene.FindEntityByName('Door'), 2, 0, 1)")
        .unwrap();
    step(&mut s, 1);
    s.eval("AudioPortal.SetOpen(Scene.FindEntityByName('Door'), false)")
        .unwrap();
    step(&mut s, 20);
    assert_eq!(heard(&s, "Radio")[3], 0.0);
}

#[test]
fn a_portal_over_no_opening_is_warned_of_once() {
    rusty_logging::init_for_tests();
    let astray = "Transform.SetPosition(door, 5, 0, 0.4)";
    let s = Session::new("").unwrap();
    s.eval(&(rooms(0.0, "Radio") + CAMERA + DOOR + astray))
        .unwrap();
    save(&s, "astray");
    let mut s = s;
    s.take_warnings();
    s.command("Time.Pause()").unwrap();
    s.command("Editor.EnterPlay()").unwrap();
    step(&mut s, 5);
    let lines = s.take_warnings();
    let told = lines.iter().filter(|l| l.contains("over no opening"));
    assert_eq!(told.count(), 1, "{lines:?}");
    assert!(lines.iter().any(|l| l.contains("'Door'")), "{lines:?}");
}

#[test]
fn two_runs_hear_the_same_to_the_bit() {
    let trace = |s: &mut Session| {
        let mut trace = Vec::new();
        for k in 0..60 {
            let x = 1.0 + k as f32 * 0.1;
            s.eval(&format!(
                "Transform.SetPosition(Scene.FindEntityByName('Camera'), {x}, 1.5, 3.2)
                 AudioPortal.SetOpen(Scene.FindEntityByName('Door'), {})",
                !(20..30).contains(&k)
            ))
            .unwrap();
            step(s, 1);
            trace.push(heard(s, "Radio").map(f32::to_bits));
        }
        trace
    };
    let level = || rooms(0.0, "Radio") + CAMERA + DOOR;
    let mut one = play(&level(), "one");
    let first = trace(&mut one);
    let routed = first.iter().filter(|t| f32::from_bits(t[3]) > 0.0);
    assert!(routed.count() > 15, "heard along a route for a while");
    assert_eq!(first, trace(&mut play(&level(), "two")));
    one.command("Editor.ExitPlay()").unwrap();
    one.command("Editor.EnterPlay()").unwrap();
    assert_eq!(first, trace(&mut one), "the same session's next Play");
}
