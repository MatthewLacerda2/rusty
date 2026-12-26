//! The *Mesh* shape's target is a reference: it survives a save, a prefab instance and every
//! lifecycle event, and births stay on it.

use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;
use mlua::Lua;
use rusty::components::particle::EmitShape;
use rusty::edit::authoring::particles::set_shape;
use rusty::scene::Scene;
use rusty::script::api::bind;

use super::mesh::{emit, scene};

#[test]
fn a_prefab_instance_names_its_own_copy_of_the_target() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let lua = Lua::new();
    rusty::script::api::particle::register(&lua, bind(&lua, &scene)).unwrap();
    let scene_path = Rc::new(RefCell::new(None));
    let at = bind(&lua, &scene_path);
    rusty::script::api::scene::register(&lua, bind(&lua, &scene), at).unwrap();
    let path = crate::temp::dir().join("mesh_target.prefab");
    let new: u32 = lua
        .load(format!(
            r#"local body = Scene.CreateEntity("Body", "Box")
               local fire = Scene.CreateEntity("Fire")
               Scene.SetParent(fire, body)
               Scene.AddComponent(fire, "Particles")
               Particles.SetShape(fire, "Mesh", {{ target = body }})
               Scene.SavePrefab(body, "{}")
               return Scene.Instantiate("{0}")"#,
            path.display()
        ))
        .eval()
        .unwrap();
    let scene = scene.borrow();
    let fire = scene.world.children(new)[0];
    let want = EmitShape::Mesh {
        target: Some(new),
        external: true,
    };
    assert_eq!(scene.world.particles(fire).unwrap().shape, want);
}

#[test]
fn a_sub_birth_is_offset_from_the_surface_and_set_shape_forgets_a_lost_mesh() {
    let surface = {
        let (mut scene, id, _) = scene();
        emit(&mut scene, id, 4)
    };
    let (mut scene, id, target) = scene();
    scene.world.particles_mut(id).unwrap().burst_count = 4;
    scene.emit_sub_particles(id, Vec3::Z * 3.0, Vec3::ZERO);
    let e = scene.world.particles(id).unwrap().clone();
    for (p, on) in e.runtime.particles.iter().zip(surface) {
        assert_eq!(p.position, on + Vec3::Z * 3.0);
    }
    scene.world.set_mesh(target, None);
    assert_eq!(emit(&mut scene, id, 2), []);
    let shape = e.shape;
    set_shape(&mut scene.world.particles_mut(id).unwrap(), shape);
    assert_eq!(emit(&mut scene, id, 2), [Vec3::ZERO; 2], "the point");
}

/// Every new birth lies on the box named `Body`, a unit cube where it now stands.
#[cfg(feature = "dev")]
#[test]
fn births_stay_on_the_named_target_through_the_lifecycle() {
    const BORN_ON_BODY: &str = r#"(function()
        local body, fire = Scene.FindEntityByName("Body"), Scene.FindEntityByName("Fire")
        Particles.Clear(fire)
        if Particles.Emit(fire, 24) ~= 24 then return "no births" end
        local x, y, z = Transform.GetPosition(body)
        for _, p in ipairs(Particles.GetParticles(fire)) do
            local far = math.max(math.abs(p.x - x), math.abs(p.y - y), math.abs(p.z - z))
            if math.abs(far - 0.5) > 1e-3 then return "born " .. far .. " from the centre" end
        end
        Particles.Clear(fire)
        return "on it"
    end)()"#;
    crate::lifecycle::Matrix::new(|cell| {
        cell.run(
            r#"local body = Scene.CreateEntity("Body", "Box")
               Transform.SetPosition(body, 3, 2, 1)
               local fire = Scene.CreateEntity("Fire")
               Scene.AddComponent(fire, "Particles")
               Component.Set(fire, "Particles", { rate = 0 })
               Particles.SetShape(fire, "Mesh", { target = body })"#,
        )
        .unwrap();
    })
    .check("births lie on Body", |cell| {
        match cell.eval(BORN_ON_BODY)?.as_str() {
            "on it" => Ok(()),
            other => Err(other.to_string()),
        }
    })
    .holds();
}
