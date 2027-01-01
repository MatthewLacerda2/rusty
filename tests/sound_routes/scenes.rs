use super::*;
use crate::lifecycle::{Cell, Matrix};

fn level(cell: &mut Cell) {
    cell.run(&(rooms(0.0, "Radio") + CAMERA + DOOR)).unwrap();
    let path = cell.dir().join("main.scene");
    let path = path.to_string_lossy();
    cell.run(&format!("Scene.Save('{path}') Audio.BakePaths()"))
        .unwrap();
}

fn holds(cell: &Cell, line: &str) -> Result<(), String> {
    match cell.eval(line)?.as_str() {
        "true" => Ok(()),
        got => Err(format!("`{line}` gave {got}")),
    }
}

const HEARD: &str = "local _, p, _, _, m, w = Audio.GetSpatial(Scene.FindEntityByName('Radio'))
    return p < -0.15 and w > 0.5 and m > 8";

/// Play finds the route whatever came before it; what else the event does then goes on.
fn heard_in_play(cell: &mut Cell) -> Result<(), String> {
    cell.run("Time.Step(1)")?;
    holds(cell, HEARD)?;
    cell.run("AudioPortal.SetOpen(Scene.FindEntityByName('Door'), false)")?;
    cell.run("Time.Step(20)")?;
    let shut = "return select(6, Audio.GetSpatial(Scene.FindEntityByName('Radio'))) == 0";
    holds(cell, shut)?;
    cell.run("AudioPortal.SetOpen(Scene.FindEntityByName('Door'), true)")?;
    cell.run("Time.Step(20)")?;
    holds(cell, HEARD)
}

#[test]
fn the_route_and_its_door_hold_through_every_event() {
    Matrix::new(level)
        .during_play(heard_in_play)
        .check("the door is open, its box as set", |cell| {
            holds(
                cell,
                "local d = Scene.FindEntityByName('Door') local _, y = AudioPortal.GetSize(d)
                 return AudioPortal.GetOpen(d) and math.abs(y - 2.6) < 1e-4",
            )
        })
        .holds();
}

#[test]
fn a_piece_that_comes_brings_its_routes_and_one_that_goes_takes_them() {
    let s = Session::new("").unwrap();
    s.eval(&rooms(40.0, "Far")).unwrap();
    let piece = save(&s, "piece");
    let mut s = play(&(rooms(0.0, "Radio") + CAMERA + DOOR), "base");
    step(&mut s, 1);
    let before = heard(&s, "Radio");
    s.command(&format!("Scene.Load('{piece}', 'Additive')"))
        .unwrap();
    step(&mut s, 30);
    assert_eq!(heard(&s, "Radio"), before, "the piece misses it");
    s.eval("Transform.SetPosition(Scene.FindEntityByName('Camera'), 41, 1.5, 5)")
        .unwrap();
    step(&mut s, 30);
    let [_, pan, metres, share] = heard(&s, "Far");
    assert!(
        pan < -0.15 && share > 0.5 && metres > 8.0,
        "the piece's own"
    );
    s.command(&format!("Scene.Unload('{piece}')")).unwrap();
    s.eval("Transform.SetPosition(Scene.FindEntityByName('Camera'), 1, 1.5, 5)")
        .unwrap();
    step(&mut s, 30);
    let after = heard(&s, "Radio");
    assert!((after[1] - before[1]).abs() < 1e-3, "{before:?} {after:?}");
}

#[test]
fn a_world_shifted_far_hears_the_same() {
    // Off the origin by a whole shift, so the near one and the far one are the same numbers.
    let run = |on: bool| {
        let build = rooms(0.0, "Radio") + CAMERA + DOOR;
        let mut s = play(&build, if on { "shifted" } else { "still" });
        {
            let mut app = s.world().resources.application.borrow_mut();
            let mut settings = app.settings();
            settings.floating_origin.enabled = on;
            app.run_with(settings);
        }
        step(&mut s, 2);
        s.eval(
            "local far = Scene.CreateEntity('Far') Transform.SetPosition(far, 10000, 0, 0)
             Scene.SetOriginFocus(far)",
        )
        .unwrap();
        step(&mut s, 30);
        let moved = s.eval("return Scene.GetOrigin() ~= 0").unwrap();
        assert_eq!(moved, on.to_string());
        heard(&s, "Radio")
    };
    let (still, shifted) = (run(false), run(true));
    for k in 0..4 {
        assert!(
            (still[k] - shifted[k]).abs() < 5e-3,
            "{still:?} {shifted:?}"
        );
    }
    assert!(shifted[3] > 0.5);
}

#[test]
fn a_piece_that_joins_is_never_heard_through_its_own_outer_wall() {
    let s = Session::new("").unwrap();
    s.eval(&rooms(11.0, "Inside")).unwrap();
    let building = save(&s, "building");
    // The street has no wall on the building's side: that one is in the building's scene.
    let street = rooms(0.0, "Radio").replace("box(10.25, 1.5, 3, 0.5, 3, 7)", "");
    let mut s = play(&(street + CAMERA), "street");
    s.eval("Transform.SetPosition(Scene.FindEntityByName('Camera'), 9, 1.5, 3)")
        .unwrap();
    step(&mut s, 1);
    s.command(&format!("Scene.Load('{building}', 'Additive')"))
        .unwrap();
    for _ in 0..40 {
        step(&mut s, 1);
        let [gain, _, metres, share] = heard(&s, "Inside");
        assert_eq!((metres, share), (0.0, 0.0), "gain {gain}");
    }
}
