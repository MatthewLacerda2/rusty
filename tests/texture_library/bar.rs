use serde_json::{json, Value};

use super::maps::{maps_fail, seam};
use super::marks::unique_mark;
use super::surfaces::{name, row_fail, swatch};
use super::{bake, doc, OUTPUTS, QUICK, RES};

/// `(material, rule, why)`: excused by name with its reason, never by loosening a rule for all.
const EXCUSED: &[(&str, &str, &str)] = &[];

fn excused(path: &str, rule: &str) -> bool {
    EXCUSED
        .iter()
        .any(|(m, r, _)| *m == name(path) && *r == rule)
}

fn interface(d: &Value) -> (Vec<&'static str>, Vec<(&'static str, String)>) {
    let mut found = Vec::new();
    let wear = &d["params"]["wear"];
    if *wear != json!({ "type": "number", "default": 0.3, "min": 0, "max": 1 }) {
        let what = format!("`wear` must be a number 0–1, default 0.3: {wear}");
        found.push(("interface", what));
    }
    if !d["params"]["tint"].is_null() && d["params"]["tint"]["type"] != "color" {
        found.push(("interface", "`tint` must be a color".into()));
    }
    for size in ["tile_m", "depth_m", "mark_m"] {
        if d["params"][size]["type"] != "number" {
            found.push(("interface", format!("`{size}` must be a number of metres")));
        }
    }
    let mut names: Vec<&str> = OUTPUTS.to_vec();
    if d["outputs"].get("metallic").is_some() {
        names.push("metallic");
    }
    for name in &names {
        if d["outputs"].get(name).is_none() {
            found.push(("interface", format!("no `{name}` output")));
        }
    }
    (names, found)
}

pub fn material(path: &str) -> Vec<String> {
    let (names, mut found) = interface(&doc(path));
    if !found.is_empty() {
        return report(path, found);
    }
    let mut fail = |rule: &'static str, what: String| found.push((rule, what));
    let set = |wear: f32| {
        let (params, res) = swatch(path, json!({ "wear": wear }));
        bake(path, params, 0, &names, res)
    };
    // What only compares two bakes runs at the small size: equal or not, any size tells.
    let quick = |wear: f32, seed: u64| bake(path, json!({ "wear": wear }), seed, &names, QUICK);
    let first = quick(0.3, 0);
    if first != quick(0.3, 0) {
        fail("deterministic", "two bakes at wear 0.3 differ".into());
    }
    if first == quick(0.3, 7) {
        fail("seed", "the instance seed changes nothing".into());
    }
    let (new, typical, derelict) = (set(0.0), set(0.3), set(1.0));
    if new == derelict {
        fail("wear", "wear 0 and wear 1 bake alike".into());
    }
    for (wear, maps) in [(0.0, &new), (0.3, &typical), (1.0, &derelict)] {
        for (name, img) in names.iter().zip(maps.iter()) {
            if let Some(seam) = seam(img) {
                fail("tiles", format!("{name} at wear {wear}: {seam}"));
            }
        }
        let metal = names
            .iter()
            .position(|n| *n == "metallic")
            .map(|i| &maps[i]);
        for (rule, what) in maps_fail(maps, metal) {
            fail(rule, format!("at wear {wear}: {what}"));
        }
        for (rule, what) in row_fail(path, &maps[1], &maps[2]) {
            fail(rule, format!("at wear {wear}: {what}"));
        }
        // The whole tile at its own size.
        for seed in [0, 1] {
            let base = bake(path, json!({ "wear": wear }), seed, &["base_color"], RES);
            if let Some(what) = unique_mark(&base[0]) {
                fail(
                    "unique mark",
                    format!("at wear {wear}, seed {seed}: {what}"),
                );
            }
        }
    }
    report(path, found)
}

fn report(path: &str, found: Vec<(&str, String)>) -> Vec<String> {
    let kept = found.into_iter().filter(|(rule, _)| !excused(path, rule));
    kept.map(|(rule, what)| format!("{path}: [{rule}] {what}"))
        .collect()
}
