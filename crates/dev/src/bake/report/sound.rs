use serde_json::{json, Value};

use super::{point, Kind, Report, Stages, TOP};
use crate::bake::sound::SoundReport;
use rusty_acoustics::{SoundPaths, Zone};
use rusty_components::ReverbParams;
use rusty_core::hash::Content;
use rusty_scene::Scene;

pub fn report(scene: &Scene, r: &SoundReport, stages: &Stages) -> Report {
    let paths = scene.sound_paths.as_deref();
    let settings = paths.map_or(Value::Null, |p| {
        json!({
            "minOpening": p.from.settings.min_opening,
            "minZone": p.from.settings.min_zone,
        })
    });
    let read = paths.map_or(0, fingerprint);
    let mut zones: Vec<(usize, &Zone)> = (paths.iter())
        .flat_map(|p| p.zones.iter().enumerate())
        .collect();
    zones.sort_by_key(|(k, z)| (std::cmp::Reverse(z.points.len()), *k));
    let zone = |(k, z): &(usize, &Zone)| {
        let echo = ReverbParams::of_room(z.echo.length, z.echo.absorption);
        json!({
            "zone": k,
            "min": point(z.min),
            "max": point(z.max),
            "volume": z.volume.round(),
            "open": z.open,
            "byHand": z.by_hand,
            "decayTime": echo.decay_time,
            "wet": echo.wet,
            "points": z.points.len(),
            "links": z.links.len(),
        })
    };
    let largest: Vec<Value> = zones.iter().take(TOP).map(zone).collect();
    Report::new(Kind::SoundPaths, stages, settings, read, r.bytes).with(json!({
        "zones": r.zones,
        "openings": r.openings,
        "points": r.points,
        "links": r.links,
        "sealedZones": r.found.sealed,
        "navmesh": r.found.walked,
        "cellSize": r.cell,
        "mostPoints": largest,
    }))
}

fn fingerprint(paths: &SoundPaths) -> u64 {
    let mut hash = Content::default();
    let from = &paths.from;
    hash.write(&from.floor.to_le_bytes());
    for i in from.colliders.iter().chain(&from.hand_zones) {
        hash.write(&i.shape.to_le_bytes());
        hash.write(&i.pose.to_le_bytes());
        hash.write(&i.surface.to_le_bytes());
    }
    hash.finish()
}
