//! The matrix's own test: an invariant Stop breaks is caught and named by its cell.

use super::Matrix;

/// A Lua global the setup writes: each Play and each Stop builds a fresh VM, so Stop
/// does not restore it.
fn a_global_stop_forgets() -> Matrix {
    Matrix::new(|cell| {
        cell.run("_G.lifecycle_marker = 7").unwrap();
    })
    .check("the marker global is 7", |cell| {
        match cell.eval("lifecycle_marker").as_deref() {
            Ok("7") => Ok(()),
            got => Err(format!("it reads {got:?}")),
        }
    })
}

#[test]
fn a_broken_invariant_is_caught_and_named_by_event() {
    let failures = a_global_stop_forgets().failures();
    let line = "after Play, then Stop: the marker global is 7: it reads Ok(\"nil\")";
    assert!(failures.iter().any(|f| f == line), "{failures:#?}");
    assert!(
        !failures.iter().any(|f| f.starts_with("after the setup")),
        "the setup's own cell holds: {failures:#?}"
    );
    assert!(
        !failures.iter().any(|f| f.contains("the event failed")),
        "every event ran: {failures:#?}"
    );
}

#[test]
fn a_held_invariant_passes_every_cell() {
    Matrix::new(|cell| {
        cell.scene().borrow_mut().add_entity("Kept".to_string());
    })
    .check("the Kept entity is there", |cell| {
        match cell
            .eval("Scene.FindEntityByName('Kept') ~= nil")
            .as_deref()
        {
            Ok("true") => Ok(()),
            got => Err(format!("found: {got:?}")),
        }
    })
    .holds();
}
