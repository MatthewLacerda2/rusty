//! One surface's row of a style file.

use std::collections::BTreeMap;

use rusty_core::project::ContentRoots;
use rusty_snyder::graph::ParamType;
use rusty_snyder::recipe::color::from_hex;
use rusty_snyder::TextureRecipe;
use serde_json::{Map, Value};

use super::file::{Faces, Faults, Look, Row, Variants};
use super::marks::Marks;
use crate::authoring::material::read_graph;

const KEYS: [&str; 8] = [
    "graph", "faces", "units", "fit", "colors", "variants", "params", "marks",
];

/// The style works these out for each part.
const OWN: [&str; 5] = ["tile_m", "mark_m", "wear", "joints", "tint"];

const MOST_VARIANTS: u64 = 16;

pub(super) fn row(
    at: &str,
    value: &Value,
    roots: &ContentRoots,
    faults: &mut Faults,
) -> Option<Look> {
    if value.as_str() == Some("keep") {
        return Some(Look::Keep);
    }
    let Some(given) = value.as_object() else {
        faults.add(at, "takes an object with a `graph`, or \"keep\"");
        return None;
    };
    faults.unknown(&format!("{at}."), given, &KEYS);
    let Some(path) = given.get("graph").and_then(Value::as_str) else {
        faults.add(
            &format!("{at}.graph"),
            "takes the path of a .graph.json file",
        );
        return None;
    };
    let graph = match read_graph(path, roots) {
        Ok(graph) => graph,
        Err(e) => {
            faults.add(&format!("{at}.graph"), format!("can't read {path:?}: {e}"));
            return None;
        }
    };
    let faces = faces(at, given, faults);
    let marks = marks(at, given, faces, &graph, faults);
    let mut row = Row {
        path: path.to_string(),
        graph,
        faces,
        units: Vec::new(),
        fit: false,
        colors: Vec::new(),
        variants: Variants::Count(if faces == Faces::Floor { 2 } else { 4 }),
        params: BTreeMap::new(),
        marks,
    };
    if !row.takes("tile_m", ParamType::Number) {
        let what = format!("{path:?} has no number `tile_m`: its sizes are not in metres");
        faults.add(&format!("{at}.graph"), what);
    }
    params(at, given, &mut row, faults);
    units(at, given, &mut row, faults);
    colors(at, given, &mut row, faults);
    variants(at, given, &mut row, faults);
    Some(Look::Graph(Box::new(row)))
}

fn faces(at: &str, given: &Map<String, Value>, faults: &mut Faults) -> Faces {
    match given.get("faces").map(Value::as_str) {
        None | Some(Some("any")) => Faces::Any,
        Some(Some("wall")) => Faces::Wall,
        Some(Some("floor")) => Faces::Floor,
        _ => {
            faults.add(&format!("{at}.faces"), "is wall, floor or any");
            Faces::Any
        }
    }
}

fn marks(
    at: &str,
    given: &Map<String, Value>,
    faces: Faces,
    graph: &TextureRecipe,
    faults: &mut Faults,
) -> Option<Marks> {
    let Some(value) = given.get("marks") else {
        return Some(match faces {
            Faces::Floor => Marks::Ground,
            _ if graph.outputs.contains_key("metallic") => Marks::Metal,
            _ => Marks::Wall,
        });
    };
    let named = value.as_str().filter(|v| *v != "none");
    let marks = named.and_then(|v| Marks::ALL.into_iter().find(|m| m.name() == v));
    if marks.is_none() && value.as_str() != Some("none") {
        faults.add(&format!("{at}.marks"), "is wall, ground, metal or none");
    }
    marks
}

fn variants(at: &str, given: &Map<String, Value>, row: &mut Row, faults: &mut Faults) {
    match given.get("variants") {
        None => {}
        Some(v) if v.as_str() == Some("per_model") => row.variants = Variants::PerModel,
        Some(v) => match v.as_u64().filter(|n| (1..=MOST_VARIANTS).contains(n)) {
            Some(n) => row.variants = Variants::Count(n as u32),
            None => {
                let what = format!("takes a whole number, 1 to {MOST_VARIANTS}, or \"per_model\"");
                faults.add(&format!("{at}.variants"), what);
            }
        },
    }
}

fn params(at: &str, given: &Map<String, Value>, row: &mut Row, faults: &mut Faults) {
    let Some(value) = given.get("params") else {
        return;
    };
    let Some(params) = value.as_object() else {
        faults.add(&format!("{at}.params"), "takes an object");
        return;
    };
    for (name, value) in params {
        let key = format!("{at}.params.{name}");
        if OWN.contains(&name.as_str()) {
            faults.add(&key, "is worked out for each part, not set by a style");
            continue;
        }
        let Some(decl) = row.graph.params.get(name) else {
            let takes: Vec<&str> = row.graph.params.keys().map(String::as_str).collect();
            let what = format!(
                "{:?} has no such param; it takes {}",
                row.path,
                takes.join(", ")
            );
            faults.add(&key, what);
            continue;
        };
        match decl.check(name, value) {
            Ok(()) => {
                row.params.insert(name.clone(), value.clone());
            }
            Err(e) => faults.add(&key, e),
        }
    }
}

fn units(at: &str, given: &Map<String, Value>, row: &mut Row, faults: &mut Faults) {
    let key = format!("{at}.units");
    if let Some(value) = given.get("units") {
        let names = value.as_array().filter(|n| !n.is_empty());
        let Some(names) = names else {
            faults.add(
                &key,
                "takes a list of the graph's params that size its unit",
            );
            return;
        };
        for name in names {
            let sized = name.as_str().filter(|n| row.takes(n, ParamType::Number));
            match sized.map(|n| (n, row.value(n))) {
                Some((n, Some(size))) if size > 0.0 => row.units.push(n.to_string()),
                Some(_) => faults.add(&key, format!("{name} is not a size above 0")),
                None => faults.add(&key, format!("{name} is no number param of {:?}", row.path)),
            }
        }
        if !row.takes("joints", ParamType::Bool) {
            let what = format!("{:?} has no `joints` to leave out", row.path);
            faults.add(&key, what);
        }
    }
    match given.get("fit").map(Value::as_bool) {
        None => {}
        Some(Some(fit)) => row.fit = fit,
        Some(None) => faults.add(&format!("{at}.fit"), "takes true or false"),
    }
    if row.fit && (row.faces != Faces::Floor || row.units.len() != 1) {
        let what = "needs `faces` floor and one name in `units`: it lays that unit across a floor";
        faults.add(&format!("{at}.fit"), what);
    }
}

fn colors(at: &str, given: &Map<String, Value>, row: &mut Row, faults: &mut Faults) {
    let Some(value) = given.get("colors") else {
        return;
    };
    let key = format!("{at}.colors");
    let Some(colors) = value.as_array().filter(|c| !c.is_empty()) else {
        faults.add(&key, "takes a list of colors");
        return;
    };
    if !row.takes("tint", ParamType::Color) {
        faults.add(&key, format!("{:?} has no `tint`", row.path));
    }
    for color in colors {
        match color.as_str().and_then(from_hex) {
            Some(_) => row.colors.push(color.clone()),
            None => faults.add(&key, format!("{color} is not \"#rrggbb\"")),
        }
    }
}
