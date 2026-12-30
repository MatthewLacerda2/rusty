use serde_json::{json, Value};

use super::tests::baked;
use super::*;
use crate::sky::{Body, TimeOfDay, Weather};
use rusty_core::naming::variant_case::decode;

const NAMES: [&str; 4] = ["morning", "afternoon", "evening", "night"];

fn options(json: Value) -> Options {
    decode(json).unwrap()
}

/// `docs/api/Texture.md`'s table and the place it states over it.
#[test]
fn the_docs_have_the_four_skies_as_they_are() {
    let docs = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/api/Texture.md");
    let docs = std::fs::read_to_string(docs).unwrap();
    let mut from = docs.split("| `sky` | `datetime` |");
    let before = from.next().unwrap();
    assert!(before.contains("`latitude = 35, longitude = 0`"));
    let table = from.next().expect("the table").lines().skip(2);
    let rows: Vec<_> = table.take_while(|line| line.starts_with('|')).collect();
    assert_eq!(rows.len(), NAMES.len());
    for (name, row) in NAMES.iter().zip(rows) {
        let cells: Vec<_> = row
            .split('|')
            .map(|cell| cell.trim().trim_matches('`'))
            .collect();
        assert_eq!(cells[1], *name);
        let got = options(json!({ "sky": name }));
        assert_eq!((got.latitude, got.longitude), (35.0, 0.0));
        assert_eq!(cells[2], got.datetime, "{row}");
        let written = serde_json::from_str(cells[4]).unwrap_or_else(|_| cells[4].into());
        let cloud_type: crate::sky::CloudType = serde_json::from_value(written).unwrap();
        assert_eq!(Some(cloud_type), got.cloud_type, "{row}");
        let numbers = [got.clouds, got.cloud_darkness, got.haze].map(Option::unwrap);
        for (cell, value) in [cells[3], cells[5], cells[6]].iter().zip(numbers) {
            assert_eq!(cell.parse::<f64>().unwrap(), value, "{row}");
        }
        assert_eq!(cells[7].parse::<u64>().unwrap(), got.seed, "{row}");
    }
}

#[test]
fn an_option_given_by_hand_wins_over_the_skys_the_weather_too() {
    let stormy = options(json!({ "sky": "Evening", "weather": "storm", "seed": 9 }));
    assert_eq!(stormy.settled(), Weather::Storm.values());
    assert_eq!((stormy.seed, stormy.latitude), (9, 35.0));
    let both = options(json!({ "sky": "night", "weather": "storm", "clouds": 0.6,
        "datetime": "2026-07-01T00:00:00Z", "latitude": -10 }));
    assert_eq!(both.settled().clouds, 0.6);
    assert_eq!(
        (both.datetime.as_str(), both.latitude),
        ("2026-07-01T00:00:00Z", -10.0)
    );
    let cleared = options(json!({ "sky": "evening", "clouds": 0 }));
    assert_eq!(cleared.settled().clouds, 0.0);
    assert_eq!(
        Some(cleared.settled().cloud_type),
        options(json!({ "sky": "evening" })).cloud_type
    );
    for bad in [
        json!({ "sky": "noon" }),
        json!({ "sky": "night", "wind": 1 }),
    ] {
        let error = serde_json::from_value::<Options>(bad.clone()).unwrap_err();
        let named = if bad.get("wind").is_some() {
            "wind"
        } else {
            "noon"
        };
        assert!(error.to_string().contains(named), "{error}");
    }
    let _: TimeOfDay = decode(json!("MORNING")).unwrap();
}

#[test]
fn the_four_have_their_sun_and_moon_where_they_say_and_no_cloud_over_the_one_that_lights() {
    let skies = NAMES.map(|name| {
        let size = [64, 32];
        let of = |clouds: Value| {
            let mut given = options(json!({ "sky": name }));
            given.size = size;
            given.clouds = clouds.as_f64().or(given.clouds);
            baked(given, "four.hdr").0
        };
        let (sky, clear) = (of(Value::Null), of(json!(0)));
        let left = sky.lit_by().intensity / clear.lit_by().intensity;
        assert!(left > 0.7, "{name}: the clouds leave {left} of its light");
        sky
    });
    let height = |toward: glam::Vec3| toward.y.asin().to_degrees();
    let [morning, afternoon, evening, night] = &skies;
    for (sky, want) in [(morning, 12.0), (afternoon, 55.0), (evening, 4.0)] {
        let got = height(sky.sun.toward);
        assert!((got - want).abs() < 1.0, "{got} for {want}");
        assert_eq!((sky.light, sky.gain), (Body::Sun, 1.0));
    }
    assert_eq!(night.light, Body::Moon);
    assert!(height(night.sun.toward) < -18.0 && height(night.moon.light.toward) > 30.0);
    assert!(night.moon.phase > 0.95 && night.gain > 1000.0, "{night:?}");
}

/// A panorama wraps left to right, and its top row is one point of the sky.
#[test]
fn every_one_of_them_meets_left_to_right_and_does_not_pinch_overhead() {
    for name in NAMES {
        let mut given =
            options(json!({ "sky": name, "stars": 0, "sun_disc": false, "moon_disc": false }));
        given.size = [256, 128];
        let (_, image) = baked(given, "seam.exr");
        let apart = |a: u32, b: u32| {
            let pair = |y| (image.get_pixel(a, y).0, image.get_pixel(b, y).0);
            let step =
                |(p, q): ([f32; 3], [f32; 3])| (0..3).map(|c| (p[c] - q[c]).abs()).sum::<f32>();
            (0..128).map(pair).map(step).sum::<f32>()
        };
        // Against the columns on either side of the wrap: a sunset's glow is steep there.
        let beside = (apart(254, 255) + apart(0, 1)) / 2.0;
        assert!(apart(255, 0) <= 1.5 * beside, "{name}: a seam");
        let top: Vec<f32> = (0..256).map(|x| image.get_pixel(x, 0).0[1]).collect();
        let mean = top.iter().sum::<f32>() / 256.0;
        let off = top.iter().map(|v| (v - mean).abs()).sum::<f32>() / 256.0;
        assert!(off < 0.1 * mean, "{name}: {off} of {mean} overhead");
    }
}
