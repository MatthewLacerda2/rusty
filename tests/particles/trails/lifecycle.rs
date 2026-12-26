//! Across Play/Stop, save/load, an additive scene and a shift: the settings hold, and no
//! recorded trail outlives Play.

use crate::lifecycle::Matrix;

#[test]
fn trail_settings_hold_and_no_recorded_trail_outlives_play() {
    Matrix::new(|cell| {
        cell.run(
            "local e = Scene.CreateEntity('Sparks'); Scene.AddComponent(e, 'Particles')
             Particles.SetTrails(e, 1, { time = 2 })",
        )
        .unwrap();
    })
    .check("the settings hold and nothing is recorded", |cell| {
        let scene = cell.scene().borrow();
        let id = scene
            .find_entity_by_name("Sparks")
            .ok_or("Sparks is gone")?;
        let e = scene.world.particles(id).ok_or("no emitter")?;
        if (e.trails.ratio, e.trails.time) != (1.0, 2.0) {
            return Err(format!("the settings are {:?}", e.trails));
        }
        if !e.runtime.trails.is_empty() {
            return Err(format!("{} trails in edit mode", e.runtime.trails.len()));
        }
        Ok(())
    })
    .holds();
}
