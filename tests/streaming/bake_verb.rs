//! `Editor.BakeStandIns` on the cut city: the world it rewrote opens with a stand-in a piece.

use std::path::Path;

use rusty::scene::streaming::{Streaming, WorldManifest};

use super::city::cut;
use super::City;

#[test]
fn a_baked_city_opens_with_a_stand_in_for_each_piece() {
    // Under `target/`: a script's manifest is read inside the project.
    let dir = std::env::current_dir()
        .unwrap()
        .join("target/streaming-bake");
    cut(&dir);
    let mut city = City::closed(&dir, "baked");
    let written = city.lua("Editor.BakeStandIns('target/streaming-bake/city.world.json')");
    let text = std::fs::read_to_string(dir.join("city.world.json")).unwrap();
    let world: WorldManifest = serde_json::from_str(&text).unwrap();
    assert_eq!(written, world.pieces.len().to_string());
    assert!(world.pieces.iter().all(|p| p.stand_in.is_some()), "{text}");

    city.start();
    let listed = city.with(|s| s.loads.streaming.stand_ins().unwrap().len());
    assert_eq!(listed, world.pieces.len());
    let shown = city.with(|s| Streaming::stand_ins_shown(s));
    assert!(
        shown.iter().filter(|shown| **shown).count() > 0,
        "{shown:?}"
    );
    assert!(Path::new(&dir.join("city_0_0_0.scene.hlod")).is_file());
}
