use super::tests::{baked, options};
use super::*;
use crate::sky::Weather;

const NAMES: [&str; 7] = [
    "clear", "fair", "cloudy", "overcast", "rain", "storm", "fog",
];

fn named(name: &str) -> Weather {
    serde_json::from_value(name.into()).unwrap()
}

/// The rows of `docs/api/Texture.md`'s table: every value as the option takes it.
#[test]
fn the_docs_have_the_presets_as_they_are() {
    let docs = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/api/Texture.md");
    let docs = std::fs::read_to_string(docs).unwrap();
    let from = docs
        .split("| `weather` | `clouds` |")
        .nth(1)
        .expect("the table");
    let rows: Vec<_> = from
        .lines()
        .skip(2)
        .take_while(|line| line.starts_with('|'))
        .collect();
    assert_eq!(rows.len(), NAMES.len());
    for (name, row) in NAMES.iter().zip(rows) {
        let cells: Vec<_> = row
            .split('|')
            .map(|cell| cell.trim().trim_matches('`'))
            .collect();
        assert_eq!(cells[1], *name);
        let values = named(name).values();
        let shares = values.cloud_type.shares().unwrap();
        let written = serde_json::from_str(cells[3]).unwrap_or_else(|_| cells[3].into());
        let cloud_type: crate::sky::CloudType = serde_json::from_value(written).unwrap();
        assert_eq!(cloud_type.shares().unwrap(), shares, "{row}");
        let numbers = [values.clouds, values.cloud_darkness, values.haze];
        for (cell, value) in [cells[2], cells[4], cells[5]].iter().zip(numbers) {
            assert_eq!(cell.parse::<f64>().unwrap(), value, "{row}");
        }
    }
}

#[test]
fn every_preset_bakes_and_only_a_fair_one_leaves_the_sun() {
    let shares = NAMES.map(|name| {
        let base = options("2026-06-21T12:00:00Z", 32);
        let (sky, _) = baked(
            Options {
                weather: named(name),
                ..base
            },
            "preset.exr",
        );
        assert!(sky.horizon.min_element() > 0.01, "{name}: {sky:?}");
        sky.sun.intensity / 1.4
    });
    let [clear, _, _, overcast, rain, storm, fog] = shares;
    assert!((clear - 1.0).abs() < 0.05, "{shares:?}");
    assert!(
        overcast.max(rain).max(storm) < 1e-3 && fog < 0.1,
        "{shares:?}"
    );
}

#[test]
fn an_option_given_by_hand_wins_over_the_presets() {
    let given = serde_json::json!({ "weather": "storm", "clouds": 0.6, "haze": 2,
        "cloud_type": { "cumulus": 3, "cirrus": 1 } });
    let settled = serde_json::from_value::<Options>(given).unwrap().settled();
    let storm = Weather::Storm.values();
    assert_eq!((settled.clouds, settled.haze), (0.6, 2.0));
    assert_eq!(settled.cloud_type.shares(), Ok([0.0, 0.75, 0.25]));
    assert_eq!(settled.cloud_darkness, storm.cloud_darkness);
    let none = serde_json::from_value::<Options>(serde_json::json!({})).unwrap();
    assert_eq!(none.settled(), Weather::Fair.values());
}
