//! The *Lights* module's invariant across the lifecycle matrix (`docs/testing.md`): the settings
//! survive every event, no light outlives its particle, and edit mode has none left from Play.

use rusty::components::ParticleEmitterComponent;

use crate::lifecycle::{Cell, Matrix};

fn emitter(cell: &Cell) -> Result<ParticleEmitterComponent, String> {
    let scene = cell.scene().borrow();
    let id = scene.find_entity_by_name("Embers").ok_or("no Embers")?;
    let held = scene.world.particles(id).ok_or("no emitter")?;
    Ok((*held).clone())
}

#[test]
fn particle_lights_last_no_longer_than_their_particles() {
    Matrix::new(|cell| {
        cell.run(
            "local e = Scene.CreateEntity('Embers'); Scene.AddComponent(e, 'Particles'); \
             Particles.SetLights(e, true, { max_lights = 3 })",
        )
        .expect("an emitter with lights");
    })
    .during_play(|cell| {
        cell.run("Particles.Emit(Scene.FindEntityByName('Embers'), 10)")?;
        match emitter(cell)?.particle_lights().count() {
            3 => Ok(()),
            n => Err(format!("{n} lights in Play, not 3")),
        }
    })
    .check("the settings are kept", |cell| {
        let l = emitter(cell)?.lights;
        match (l.enabled, l.max_lights) {
            (true, 3) => Ok(()),
            got => Err(format!("{got:?}")),
        }
    })
    .check("no light is left in edit mode", |cell| {
        match emitter(cell)?.particle_lights().count() {
            0 => Ok(()),
            n => Err(format!("{n} lights outlived Play")),
        }
    })
    .holds();
}
