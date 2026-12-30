//! stored-format: the `<name>.style.json` file, surfaces to texture graphs
//!
//! Read and checked whole: every fault is named at once, each with its key.

use std::collections::BTreeMap;
use std::path::Path;

use rusty_core::project::ContentRoots;
use rusty_snyder::graph::ParamType;
use rusty_snyder::TextureRecipe;
use serde_json::{Map, Value};

use super::key::is_name;
use super::marks::Marks;
use super::rows::row;

const EXTENSION: &str = ".style.json";

pub(super) struct Style {
    pub name: String,
    pub wear: f64,
    pub seed: u32,
    pub texels_per_m: f64,
    pub surfaces: BTreeMap<String, Look>,
    /// Material name to surface, for a model that says none.
    pub names: BTreeMap<String, String>,
}

pub(super) enum Look {
    /// The model's own material stays.
    Keep,
    Graph(Box<Row>),
}

pub(super) struct Row {
    pub path: String,
    pub graph: TextureRecipe,
    pub faces: Faces,
    pub units: Vec<String>,
    /// The one unit is laid to fit the width of the floor it is on.
    pub fit: bool,
    pub colors: Vec<Value>,
    pub variants: Variants,
    pub params: BTreeMap<String, Value>,
    pub marks: Option<Marks>,
}

impl Row {
    /// What the graph gets for `param`, before the style's own values.
    pub fn value(&self, param: &str) -> Option<f64> {
        let decl = || self.graph.params.get(param).map(|d| &d.default);
        self.params.get(param).or_else(decl)?.as_f64()
    }

    pub fn takes(&self, param: &str, ty: ParamType) -> bool {
        self.graph.params.get(param).is_some_and(|d| d.ty == ty)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Faces {
    Wall,
    Floor,
    Any,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Variants {
    Count(u32),
    PerModel,
}

/// The faults of a file, each under the key it is at.
#[derive(Default)]
pub(super) struct Faults(Vec<String>);

impl Faults {
    pub fn add(&mut self, key: &str, what: impl std::fmt::Display) {
        self.0.push(format!("{key}: {what}"));
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn unknown(&mut self, at: &str, given: &Map<String, Value>, known: &[&str]) {
        for key in given.keys().filter(|k| !known.contains(&k.as_str())) {
            let what = format!("unknown key; expected one of {}", known.join(", "));
            self.add(&format!("{at}{key}"), what);
        }
    }
}

pub(super) fn read(path: &str, roots: &ContentRoots) -> Result<Style, String> {
    let fail = |what: String| format!("style {path:?}: {what}");
    let file = Path::new(path).file_name().and_then(|n| n.to_str());
    let name = file.and_then(|n| n.strip_suffix(EXTENSION));
    let name = name.filter(|n| is_name(n)).ok_or_else(|| {
        fail(format!(
            "a style is a <name>{EXTENSION} file, its name letters, digits, `_` and `-`"
        ))
    })?;
    let text = std::fs::read_to_string(roots.file(path)).map_err(|e| fail(e.to_string()))?;
    let doc: Value = serde_json::from_str(&text).map_err(|e| fail(e.to_string()))?;
    crate::authoring::material::sources::warn_if_outside(roots, "style", path);
    let mut faults = Faults::default();
    let style = parse(name, &doc, roots, &mut faults);
    if faults.is_empty() {
        super::recipe::try_all(&style, roots, &mut faults);
    }
    match faults.is_empty() {
        true => Ok(style),
        false => Err(fail(format!("\n  {}", faults.0.join("\n  ")))),
    }
}

fn parse(name: &str, doc: &Value, roots: &ContentRoots, faults: &mut Faults) -> Style {
    let mut style = Style {
        name: name.to_string(),
        wear: 0.0,
        seed: 0,
        texels_per_m: 512.0,
        surfaces: BTreeMap::new(),
        names: BTreeMap::new(),
    };
    let Some(doc) = doc.as_object() else {
        faults.add("the file", "is not an object");
        return style;
    };
    let known = ["wear", "seed", "texels_per_m", "surfaces", "names"];
    faults.unknown("", doc, &known);
    numbers(doc, &mut style, faults);
    match doc.get("surfaces").and_then(Value::as_object) {
        Some(rows) if !rows.is_empty() => {
            for (surface, value) in rows {
                let at = format!("surfaces.{surface}");
                if !is_name(surface) {
                    faults.add(&at, "is no surface name (letters, digits, `_`, `-`)");
                } else if let Some(look) = row(&at, value, roots, faults) {
                    style.surfaces.insert(surface.clone(), look);
                }
            }
        }
        _ => faults.add("surfaces", "takes an object, one row per surface"),
    }
    names(doc, &mut style, faults);
    style
}

fn numbers(doc: &Map<String, Value>, style: &mut Style, faults: &mut Faults) {
    match doc.get("wear").map(Value::as_f64) {
        Some(Some(wear)) if (0.0..=1.0).contains(&wear) => style.wear = wear,
        _ => faults.add("wear", "takes a number, 0 (new) to 1 (derelict)"),
    }
    match doc
        .get("seed")
        .map(|s| s.as_u64().and_then(|s| u32::try_from(s).ok()))
    {
        None => {}
        Some(Some(seed)) => style.seed = seed,
        Some(None) => faults.add("seed", "takes a whole number from 0 to 4294967295"),
    }
    match doc.get("texels_per_m").map(Value::as_f64) {
        None => {}
        Some(Some(n)) if (16.0..=2048.0).contains(&n) => style.texels_per_m = n,
        Some(_) => faults.add("texels_per_m", "takes a number, 16 to 2048"),
    }
}

fn names(doc: &Map<String, Value>, style: &mut Style, faults: &mut Faults) {
    let names = doc.get("names").map(Value::as_object);
    if names == Some(None) {
        faults.add("names", "takes an object, material name to surface");
    }
    for (material, surface) in names.flatten().into_iter().flatten() {
        let listed = |s: &&str| doc.get("surfaces").is_some_and(|all| all.get(s).is_some());
        match surface.as_str().filter(listed) {
            Some(surface) => {
                style.names.insert(material.clone(), surface.to_string());
            }
            None => faults.add(
                &format!("names.{material}"),
                format!("{surface} is no surface of this style"),
            ),
        }
    }
}

#[cfg(test)]
#[path = "file_tests.rs"]
mod tests;
