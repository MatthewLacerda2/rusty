//! The lifecycle events, one row each. An event drives the headless session through the
//! same Lua the MCP sends, then confirms what it can of it, so a green cell is not an
//! event that silently did nothing.

use super::Cell;

/// One lifecycle event: its name, as a failure prints it, and how to drive it.
pub struct Event {
    pub name: &'static str,
    pub run: fn(&mut Cell) -> Result<(), String>,
}

/// Every event the matrix runs, alone and in each ordered pair. Adding an event is adding
/// a row here: every matrix picks it up.
pub const EVENTS: &[Event] = &[
    Event {
        name: "Play, then Stop",
        run: play_stop,
    },
    Event {
        name: "Save, then load the saved file",
        run: save_load,
    },
    Event {
        name: "an additive scene loaded, then unloaded",
        run: additive,
    },
    Event {
        name: "a floating-origin shift in Play, then Stop",
        run: origin_shift,
    },
    Event {
        name: "reloaded from disk without saving",
        run: reload,
    },
];

fn play_stop(cell: &mut Cell) -> Result<(), String> {
    cell.play(|cell| cell.run("Time.Step(2)").map(drop))
}

fn save_load(cell: &mut Cell) -> Result<(), String> {
    let path = cell.lua_path();
    cell.run(&format!("Scene.Save({path})"))?;
    cell.run(&format!("Scene.Load({path})"))?;
    Ok(())
}

fn additive(cell: &mut Cell) -> Result<(), String> {
    let path = cell.additive_path();
    cell.run(&format!("Scene.Load({path}, 'Additive')"))?;
    cell.expect("#Scene.GetLoaded()", "2", "the additive scene joined")?;
    cell.run(&format!("Scene.Unload({path})"))?;
    cell.expect("#Scene.GetLoaded()", "1", "the additive scene left")
}

fn origin_shift(cell: &mut Cell) -> Result<(), String> {
    let was = cell.floating_origin(true);
    let shifted = cell.play(|cell| {
        cell.run("local far = Scene.CreateEntity('lifecycle far focus'); Transform.SetPosition(far, 10000, 0, 0); Scene.SetOriginFocus(far)")?;
        cell.run("Time.Step(1)")?;
        cell.expect("Scene.GetOrigin() ~= 0", "true", "the World shifted")
    });
    cell.floating_origin(was);
    shifted
}

fn reload(cell: &mut Cell) -> Result<(), String> {
    let path = cell.lua_path();
    cell.run("Scene.CreateEntity('lifecycle thrown away')")?;
    cell.run(&format!("Scene.Load({path})"))?;
    let gone = "Scene.FindEntityByName('lifecycle thrown away') == nil";
    cell.expect(gone, "true", "the unsaved edit was thrown away")
}
