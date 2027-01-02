//! A sound heard through a baked level's doorways, in Play: doors, scenes, lifecycle.

mod doors;
mod enemies;
mod enemy_walls;
mod modes;
mod scenes;

use rusty::dev::session::Session;

/// Two rooms with a doorway at z = 3 in the wall between them at x = `x0` + 5; the listener
/// looks along +x at a radio behind the wall, so the doorway is to its left.
fn rooms(x0: f32, name: &str) -> String {
    format!(
        "local function box(x, y, z, sx, sy, sz)
           local id = Scene.CreateEntity('Wall', 'Box')
           Transform.SetPosition(id, {x0} + x, y, z) Transform.SetLocalScale(id, sx, sy, sz)
           Scene.SetStatic(id, true)
         end
         Audio.SetScenePropagation('Paths')
         box(5, -0.25, 3, 11, 0.5, 7) box(5, 3.25, 3, 11, 0.5, 7)
         box(-0.25, 1.5, 3, 0.5, 3, 7) box(10.25, 1.5, 3, 0.5, 3, 7)
         box(5, 1.5, -0.25, 10, 3, 0.5) box(5, 1.5, 6.25, 10, 3, 0.5)
         box(5, 1.5, 1.25, 0.5, 3, 2.5) box(5, 1.5, 4.75, 0.5, 3, 2.5)
         local radio = Scene.CreateEntity('{name}')
         Transform.SetPosition(radio, {x0} + 9, 1.5, 5)
         Scene.AddComponent(radio, 'AudioSource')
         Component.Set(radio, 'AudioSource', {{ clip = 'radio.ogg', loop = true,
           play_on_start = true, spatial_blend = 1, final_distance = 60 }})\n"
    )
}

const CAMERA: &str = "local cam = Scene.CreateEntity('Camera')
    Scene.AddComponent(cam, 'Camera') Transform.SetPosition(cam, 1, 1.5, 5)
    Transform.SetRotation(cam, 0, -90, 0)\n";

const DOOR: &str = "local door = Scene.CreateEntity('Door')
    Transform.SetPosition(door, 5, 0, 3) Scene.AddComponent(door, 'AudioPortal')
    AudioPortal.SetSize(door, 0.8, 2.6, 1.4)\n";

fn save(s: &Session, name: &str) -> String {
    let path = crate::temp::dir().join(format!("routes_{name}.scene"));
    let path = path.to_string_lossy().into_owned();
    let bake = format!("Scene.Save('{path}') Audio.BakePaths() Scene.Save('{path}')");
    s.eval(&bake).unwrap();
    path
}

fn play(build: &str, name: &str) -> Session {
    let mut s = Session::new("").expect("an empty session boots");
    s.eval(build).unwrap();
    save(&s, name);
    s.command("Time.Pause()").unwrap();
    s.command("Editor.EnterPlay()").unwrap();
    s
}

/// Gain, pan, and the route's metres and share of the gain.
fn heard(s: &Session, name: &str) -> [f32; 4] {
    let line = format!(
        "local g, p, _, _, m, w = Audio.GetSpatial(Scene.FindEntityByName('{name}'))
         return g .. ' ' .. p .. ' ' .. m .. ' ' .. w"
    );
    let out = s.eval(&line).unwrap();
    let mut numbers = out.split(' ').map(|n| n.parse().unwrap());
    std::array::from_fn(|_| numbers.next().unwrap())
}

fn step(s: &mut Session, ticks: u32) {
    s.command(&format!("Time.Step({ticks})")).unwrap();
}
