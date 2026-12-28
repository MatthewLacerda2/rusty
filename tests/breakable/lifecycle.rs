use super::model;
use crate::lifecycle::{Cell, Matrix};

/// The whole's state, its children, and each loose piece's age and place.
const STATE: &str = "local v = Scene.FindEntityByName('Vase')
    local out = { tostring(Breakable.IsBroken(v)), tostring(Mesh.GetSharedMesh(v) ~= nil),
        #Scene.GetChildren(v) }
    for n = 0, 9 do
        local p = Scene.FindEntityByName('Vase_BREAK' .. n)
        local x, y, z = Transform.GetPosition(p)
        out[#out + 1] = string.format('%s:%.3f,%.3f,%.3f', Component.Get(p, 'Breakable') and
            Component.Get(p, 'Breakable').loose, x, y, z)
    end
    return table.concat(out, ' ')";

fn place(cell: &mut Cell, reference: &str) {
    let line = format!("Scene.Instantiate({reference:?}, 0, 5, 0)");
    cell.run(&line).unwrap();
}

/// Both ways a model is placed: linked to its file, and by reference.
fn references() -> [String; 2] {
    let path = model("vase.glb");
    [path.clone(), format!("{path}::Vase")]
}

fn holds_as_set_up(matrix: Matrix) {
    let first = std::cell::RefCell::new(None);
    matrix
        .check("the whole and its pieces are as they were", move |cell| {
            let now = cell.eval(STATE)?;
            let mut first = first.borrow_mut();
            let was = first.get_or_insert_with(|| now.clone());
            match *was == now {
                true => Ok(()),
                false => Err(format!("{now}\nnot {was}")),
            }
        })
        .holds();
}

#[test]
fn stop_restores_a_whole_broken_in_play() {
    for reference in references() {
        let matrix = Matrix::new(move |cell| place(cell, &reference)).during_play(|cell| {
            cell.run("assert(Breakable.Break(Scene.FindEntityByName('Vase')))")?;
            cell.run("Time.Step(5)").map(drop)
        });
        holds_as_set_up(matrix);
    }
}

#[test]
fn a_document_written_in_play_keeps_the_pieces_where_they_lay_with_the_time_they_have_left() {
    for reference in references() {
        let matrix = Matrix::new(move |cell| {
            place(cell, &reference);
            for line in [
                "Time.Pause()",
                "Editor.EnterPlay()",
                "Time.Step(1)",
                "assert(Breakable.Break(Scene.FindEntityByName('Vase')))",
                "Time.Step(30)",
            ] {
                cell.run(line).unwrap();
            }
            let lying = cell.eval(STATE).unwrap();
            assert!(lying.starts_with("true false 0 30:"), "{lying}");
            // The document a save writes; `Scene.Save` itself refuses in Play.
            let document = rusty::edit::to_scene_data(&cell.scene().borrow());
            cell.run("Editor.ExitPlay()").unwrap();
            cell.run("Time.Resume()").unwrap();
            rusty::edit::apply_scene_data(&mut cell.scene().borrow_mut(), document);
            assert_eq!(cell.eval(STATE).unwrap(), lying);
        });
        holds_as_set_up(matrix);
    }
}
