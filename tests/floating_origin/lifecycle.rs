//! Edit mode is authored space: whatever Play shifted, a far camera is back where it was
//! authored and the origin at zero after every lifecycle event and pair of them.

use glam::Vec3;
use rusty::components::CameraComponent;

use crate::lifecycle::{Cell, Matrix};

const AT: Vec3 = Vec3::new(30_000.0, 0.0, 0.0);

fn far_camera(cell: &mut Cell) {
    let mut scene = cell.scene().borrow_mut();
    let cam = scene.add_entity("Camera".to_string());
    scene
        .world
        .set_camera(cam, Some(CameraComponent::default()));
    scene.world.transform_mut(cam).unwrap().position = AT;
}

fn camera_where_authored(cell: &Cell) -> Result<(), String> {
    let scene = cell.scene().borrow();
    let cam = scene.find_entity_by_name("Camera").ok_or("no Camera")?;
    let at = scene.world.transform(cam).ok_or("no Transform")?.position;
    match at == AT {
        true => Ok(()),
        false => Err(format!("it is at {at}")),
    }
}

fn origin_at_zero(cell: &Cell) -> Result<(), String> {
    match cell.scene().borrow().loaded.origin.is_zero() {
        true => Ok(()),
        false => Err("it is not".to_string()),
    }
}

#[test]
fn edit_mode_keeps_a_far_camera_where_it_was_authored() {
    Matrix::new(far_camera)
        .check("the camera is where it was authored", camera_where_authored)
        .check("the origin is zero", origin_at_zero)
        .holds();
}
