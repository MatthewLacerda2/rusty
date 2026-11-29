use glam::Vec3;
use mlua::Lua;

use super::{put, Reg};
use crate::api::ApiCell;
use rusty_scene::Scene;

pub fn register(lua: &Lua, scene: ApiCell<Scene>) -> Reg {
    let table = lua.create_table().map_err(|e| e.to_string())?;

    register_placement(lua, &table, scene)?;
    register_manual(lua, &table, scene)?;
    register_fill(lua, &table, scene)?;
    register_query(lua, &table, scene)?;

    lua.globals().set("Probe", table).map_err(|e| e.to_string())
}

fn register_placement(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "Add",
        lua.create_function(move |lua, (x, y, z): (f32, f32, f32)| {
            let scene = &*scene.get(lua)?;
            let mut scene = scene.borrow_mut();
            let at = Vec3::new(x, y, z) + scene.loaded.origin.offset_f32();
            let i = scene.probes.add_probe(at);
            scene.probes.set_manual(i, true);
            Ok(i as u32)
        }),
    )?;

    put(
        table,
        "Move",
        lua.create_function(move |lua, (index, x, y, z): (u32, f32, f32, f32)| {
            let scene = &*scene.get(lua)?;
            let mut scene = scene.borrow_mut();
            let at = Vec3::new(x, y, z) + scene.loaded.origin.offset_f32();
            scene.probes.move_probe(index as usize, at);
            scene.probes.set_manual(index as usize, true);
            Ok(())
        }),
    )?;

    put(
        table,
        "Remove",
        lua.create_function(move |lua, index: u32| {
            let scene = &*scene.get(lua)?;
            let mut scene = scene.borrow_mut();
            scene.probes.remove_probe(index as usize);
            Ok(())
        }),
    )?;

    put(
        table,
        "Clear",
        lua.create_function(move |lua, ()| {
            scene.get(lua)?.borrow_mut().probes.clear();
            Ok(())
        }),
    )?;

    put(
        table,
        "Count",
        lua.create_function(move |lua, ()| {
            Ok(scene.get(lua)?.borrow().probes.probes().len() as u32)
        }),
    )
}

fn register_manual(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "SetManual",
        lua.create_function(move |lua, (index, manual): (u32, bool)| {
            scene
                .get(lua)?
                .borrow_mut()
                .probes
                .set_manual(index as usize, manual);
            Ok(())
        }),
    )?;

    put(
        table,
        "IsManual",
        lua.create_function(move |lua, index: u32| {
            let scene = &*scene.get(lua)?;
            let scene = scene.borrow();
            Ok(scene
                .probes
                .probes()
                .get(index as usize)
                .is_some_and(|p| p.manual))
        }),
    )
}

fn register_fill(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    type GridArgs = (f32, f32, f32, f32, f32, f32, f32);
    put(
        table,
        "FillGrid",
        lua.create_function(
            move |lua, (min_x, min_y, min_z, max_x, max_y, max_z, spacing): GridArgs| {
                let scene = &*scene.get(lua)?;
                let mut scene = scene.borrow_mut();
                // The script speaks World space; the probes keep authored space.
                let o = scene.loaded.origin.offset_f32();
                scene.probes.fill_grid(
                    Vec3::new(min_x, min_y, min_z) + o,
                    Vec3::new(max_x, max_y, max_z) + o,
                    spacing,
                );
                scene
                    .probes
                    .probes_mut()
                    .iter_mut()
                    .for_each(|p| p.manual = true);
                Ok(())
            },
        ),
    )?;

    put(
        table,
        "BakeAnalytic",
        lua.create_function(move |lua, ()| {
            let scene = &*scene.get(lua)?;
            let mut scene = scene.borrow_mut();
            rusty_scene::lighting::probe_fill::analytic_fill(&mut scene);
            Ok(())
        }),
    )
}

/// `SampleIrradiance(x,y,z, nx,ny,nz)` — the interpolated probe irradiance for a
/// surface normal at a world position (what the shader reads: every loaded scene's
/// sets together), as linear RGB. Returns black when there are no probes.
fn register_query(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    type SampleArgs = (f32, f32, f32, f32, f32, f32);
    put(
        table,
        "SampleIrradiance",
        lua.create_function(move |lua, (x, y, z, nx, ny, nz): SampleArgs| {
            let scene = &*scene.get(lua)?;
            let scene = scene.borrow();
            let irradiance = scene
                .sample_probes(Vec3::new(x, y, z))
                .map(|sh| sh.eval(Vec3::new(nx, ny, nz)))
                .unwrap_or(Vec3::ZERO);
            Ok((irradiance.x, irradiance.y, irradiance.z))
        }),
    )
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    fn empty_scene() -> Rc<RefCell<Scene>> {
        Rc::new(RefCell::new(Scene::default()))
    }

    #[test]
    fn add_count_remove() {
        let scene = empty_scene();
        let lua = Lua::new();
        register(&lua, crate::api::bind(&lua, &scene)).unwrap();
        lua.load("Probe.Add(1, 2, 3)").exec().unwrap();
        lua.load("Probe.Add(4, 5, 6)").exec().unwrap();
        let n: u32 = lua.load("return Probe.Count()").eval().unwrap();
        assert_eq!(n, 2);
        lua.load("Probe.Remove(0)").exec().unwrap();
        let n: u32 = lua.load("return Probe.Count()").eval().unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn added_and_filled_probes_are_manual() {
        let scene = empty_scene();
        let lua = Lua::new();
        let run = || -> mlua::Result<()> {
            register(&lua, crate::api::bind(&lua, &scene)).unwrap();
            let manual: bool = lua
                .load("Probe.Add(1, 2, 3) return Probe.IsManual(0)")
                .eval()?;
            assert!(manual, "Add places by hand (#1737)");
            let after: bool = lua
                .load("Probe.SetManual(0, false) return Probe.IsManual(0)")
                .eval()?;
            assert!(!after);
            assert!(
                !lua.load("return Probe.IsManual(9)").eval::<bool>()?,
                "out of range"
            );
            let moved: bool = lua
                .load("Probe.Move(0, 4, 4, 4) return Probe.IsManual(0)")
                .eval()?;
            assert!(moved, "a hand move makes it manual");
            lua.load("Probe.FillGrid(0,0,0, 1,0,0, 1)").exec()?;
            Ok(())
        };
        run().unwrap();
        assert!(scene.borrow().probes.probes().iter().all(|p| p.manual));
    }

    /// The script speaks World space; the probes stay where they were authored.
    #[test]
    fn placers_take_world_positions_in_a_shifted_world() {
        let scene = empty_scene();
        let by = scene.borrow_mut().shift_origin(glam::IVec3::new(29, 0, 0));
        let lua = Lua::new();
        register(&lua, crate::api::bind(&lua, &scene)).unwrap();
        assert_eq!(by.x, -29_696.0, "304 m in the World is 30,000 authored");
        lua.load("Probe.Add(304, 1, 2) Probe.Add(0, 0, 0) Probe.Move(1, 305, 0, 0)")
            .exec()
            .unwrap();
        let s = scene.borrow();
        let xs: Vec<f32> = s.probes.probes().iter().map(|p| p.position.x).collect();
        assert_eq!(xs, [30_000.0, 30_001.0]);
        drop(s);
        lua.load("Probe.Clear() Probe.FillGrid(304,0,0, 305,0,0, 1)")
            .exec()
            .unwrap();
        let s = scene.borrow();
        let xs: Vec<f32> = s.probes.probes().iter().map(|p| p.position.x).collect();
        assert_eq!(xs, [30_000.0, 30_001.0]);
    }

    #[test]
    fn fill_bake_and_sample() {
        let scene = empty_scene();
        {
            let mut s = scene.borrow_mut();
            s.ambient_color = Vec3::new(0.3, 0.3, 0.3);
            s.ambient_intensity = 1.0;
        }
        let lua = Lua::new();
        register(&lua, crate::api::bind(&lua, &scene)).unwrap();
        lua.load("Probe.FillGrid(0,0,0, 2,2,2, 1)").exec().unwrap();
        lua.load("Probe.BakeAnalytic()").exec().unwrap();
        let (r, _g, _b): (f32, f32, f32) = lua
            .load("return Probe.SampleIrradiance(1,1,1, 0,1,0)")
            .eval()
            .unwrap();
        assert!(r > 0.0, "expected non-zero baked irradiance, got {r}");
    }

    /// A neighbour joined beside the active scene lights what stands among its probes, so the
    /// query reads the light an object drawn there gets, not the active scene's set alone.
    #[test]
    fn sample_reads_every_loaded_scenes_probes() {
        let lit = |level: f32, from: f32, to: f32| {
            let mut s = Scene::new();
            s.ambient_color = Vec3::splat(level);
            s.ambient_intensity = 1.0;
            s.probes
                .fill_grid(Vec3::new(from, 0.0, 0.0), Vec3::new(to, 0.0, 0.0), 1.0);
            rusty_scene::lighting::probe_fill::analytic_fill(&mut s);
            s
        };
        let scene = Rc::new(RefCell::new(lit(1.0, 0.0, 7.0)));
        let neighbour = lit(100.0, 20.0, 23.0);
        {
            let mut s = scene.borrow_mut();
            let settings = s.settings();
            let base = Some("base.scene".to_string());
            let b = s.join_loaded(base, "b.scene".into(), settings, &[], Default::default());
            let light = neighbour.probes.clone();
            let probes = rusty_scene::runtime::probe_sets::SceneBakes {
                light,
                ..Default::default()
            };
            s.park_bakes(b, probes);
        }
        let lua = Lua::new();
        register(&lua, crate::api::bind(&lua, &scene)).unwrap();
        let sample = |x: f32| -> f32 {
            let code = format!("return Probe.SampleIrradiance({x},0,0, 0,1,0)");
            lua.load(code).eval::<(f32, f32, f32)>().unwrap().0
        };
        assert!(sample(21.0) > 50.0 * sample(3.0), "b's probes light x=21");
    }
}
