//! The streamer on the lifecycle matrix: every Play of every cell streams the city, and no event
//! leaves a piece, a queued load or the streamer behind in edit mode.

use glam::Vec3;
use rusty::scene::streaming::Streaming;

use super::bake;
use super::city::cut;
use super::stand_ins::one_of_the_two;
use crate::lifecycle::{Cell, Matrix};

fn open_and_walk(cell: &mut Cell) -> Result<(), String> {
    let dir = cell.dir().to_path_buf();
    Streaming::open(&mut cell.scene().borrow_mut(), &dir, "city.world.json")?;
    cell.run("Time.Step(1)")?;
    let walker = cell
        .scene()
        .borrow()
        .find_entity_by_name("Walker")
        .ok_or("no Walker")?;
    {
        let mut scene = cell.scene().borrow_mut();
        Streaming::set_source(&mut scene, walker)?;
        Streaming::set_range(&mut scene, 6.0, 14.0)?;
        scene
            .world
            .transform_mut(walker)
            .ok_or("no Transform")?
            .position = Vec3::new(5.0, 0.0, 5.0);
    }
    cell.run("Time.Step(8)")?;
    match cell.scene().borrow().find_entity_by_name("Box0") {
        Some(_) => Ok(()),
        None => Err("the city did not stream".to_string()),
    }
}

fn nothing_left(cell: &Cell) -> Result<(), String> {
    let scene = cell.scene().borrow();
    if scene.loads.streaming.is_open() || scene.loads.has_pending() {
        return Err("the streamer or a load is still there".to_string());
    }
    match ["Box0", "Box1"]
        .into_iter()
        .find(|n| scene.find_entity_by_name(n).is_some())
    {
        Some(name) => Err(format!("{name} is left in the World")),
        None => Ok(()),
    }
}

#[test]
fn every_play_streams_and_no_event_leaves_a_piece_behind() {
    Matrix::new(|cell| cut(cell.dir()))
        .during_play(open_and_walk)
        .check("nothing of the streamer is left", nothing_left)
        .holds();
}

#[test]
fn every_play_shows_the_stand_ins_and_no_event_leaves_one_behind() {
    Matrix::new(|cell| {
        cut(cell.dir());
        bake(cell.dir());
    })
    .during_play(|cell| {
        open_and_walk(cell)?;
        one_of_the_two(&cell.scene().borrow())
    })
    .check("no stand-in is left", |cell| {
        match cell.scene().borrow().loads.streaming.stand_ins() {
            Some(files) => Err(format!("{files:?}")),
            None => Ok(()),
        }
    })
    .holds();
}
