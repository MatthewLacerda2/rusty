use serde_json::{json, Value};

use rusty_lighting::placement::{LightFit, Reach, ReflectionFit, Spread};

/// The stages the measure adds: the level traced and its points laid, then the probes judged.
pub const FIT_LEVEL: &str = "fit level";
pub const FIT: &str = "fit";

pub fn reflections(fit: &ReflectionFit) -> Value {
    json!({
        "reach": reach(&fit.reach),
        "error": spread(fit.error),
        "throughWalls": spread(fit.through_walls),
    })
}

pub fn light(fit: &LightFit) -> Value {
    json!({ "reach": reach(&fit.reach), "error": spread(fit.nearest) })
}

fn reach(r: &Reach) -> Value {
    json!({
        "points": r.points,
        "unreached": r.unreached.map(rounded),
        "surfaces": r.unreached_surfaces.map(rounded),
        "air": r.unreached_air.map(rounded),
    })
}

fn spread(s: Option<Spread>) -> Value {
    s.map_or(Value::Null, |s| {
        json!({ "median": rounded(s.median), "p95": rounded(s.p95), "worst": rounded(s.worst) })
    })
}

fn rounded(v: f32) -> f64 {
    (f64::from(v) * 1000.0).round() / 1000.0
}
