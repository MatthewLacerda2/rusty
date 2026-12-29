//! What stands for a node's value inside a graph: a param (`{ param = "age" }`) or a formula
//! over the params (`{ calc = "round(tile_m / brick_w_m)" }`), Substance's function on a
//! parameter: how a graph turns sizes in metres into whole counts and tile fractions.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::ops::expression::constant;

pub(super) type Values = BTreeMap<String, Value>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Placeholder {
    Param(String),
    Calc(String),
}

impl Placeholder {
    pub fn read(value: &Value) -> Option<Self> {
        let map = value.as_object()?;
        match map.iter().next()? {
            _ if map.len() != 1 => None,
            (k, Value::String(s)) if k == "param" => Some(Self::Param(s.clone())),
            (k, Value::String(s)) if k == "calc" => Some(Self::Calc(s.clone())),
            _ => None,
        }
    }

    pub fn written(&self) -> Value {
        match self {
            Self::Param(name) => json!({ "param": name }),
            Self::Calc(formula) => json!({ "calc": formula }),
        }
    }

    /// `of` says whose params they are, in the error.
    pub fn value(&self, values: &Values, of: &str) -> Result<Value, String> {
        match self {
            Self::Param(name) => values.get(name).cloned().ok_or_else(|| {
                format!(
                    "{{ param = {name:?} }} names no param of the {of}; it declares [{}]",
                    declared(values)
                )
            }),
            Self::Calc(formula) => calc(formula, values),
        }
    }
}

fn calc(formula: &str, values: &Values) -> Result<Value, String> {
    let number = |name: &str| match values.get(name)? {
        Value::Bool(b) => Some(f32::from(u8::from(*b))),
        v => v.as_f64().map(|n| n as f32),
    };
    let fail = |what: String| format!("{{ calc = {formula:?} }}: {what}");
    let n = constant(formula, &number).map_err(|e| {
        let at = e
            .column
            .map_or(String::new(), |c| format!(" at column {c}"));
        fail(format!("{}{at}; {}", e.what, e.fix))
    })?;
    if !n.is_finite() {
        return Err(fail(format!("comes to {n}, not a finite number")));
    }
    // A whole result is written as an integer, which a count or a seed parses.
    Ok(match n.fract() == 0.0 && n.abs() < 1e9 {
        true => json!(n as i64),
        // Through its short decimal: widened, 0.1 is over a param's `max` of 0.1.
        false => json!(n.to_string().parse::<f64>().unwrap_or(f64::from(n))),
    })
}

fn declared(values: &Values) -> String {
    let names: Vec<&str> = values.keys().map(String::as_str).collect();
    names.join(", ")
}
