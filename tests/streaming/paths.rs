//! The paths a script sees from a streamed world: project-relative, as the script wrote them,
//! so a piece the streamer holds is the same path a script names it by.

use glam::Vec3;

use super::city::cut;
use super::{City, FAR, NEAR};

#[test]
fn the_world_paths_a_script_sees_are_the_ones_it_wrote() {
    let dir = std::env::current_dir()
        .unwrap()
        .join("target/streaming-paths");
    cut(&dir);
    let city = City::closed(&dir, "paths");
    city.lua("Streaming.Open('target/streaming-paths/city.world.json')");
    city.step(1);
    assert_eq!(
        city.lua("tostring(Scene.GetActivePath())"),
        "target/streaming-paths/city_base.scene"
    );
    city.lua("Streaming.SetSource(Scene.FindEntityByName('Walker'))");
    city.lua(&format!("Streaming.SetRange({NEAR}, {FAR})"));
    city.walk_to(Vec3::new(5.0, 0.0, 5.0));
    city.step(5);
    assert_eq!(
        city.lua("table.concat(Streaming.GetLoaded(), ',')"),
        "target/streaming-paths/city_0_0_0.scene"
    );
}
