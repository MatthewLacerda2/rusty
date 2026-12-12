//! The recorded inputs against the scene now, and the console's line.

use std::collections::BTreeMap;

use super::{BakedInputs, Print, SceneInputs};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChangeKind {
    Mesh,
    Light,
    Setting,
    Environment,
}

impl ChangeKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Mesh => "mesh",
            Self::Light => "light",
            Self::Setting => "setting",
            Self::Environment => "environment",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub kind: ChangeKind,
    pub name: String,
    pub what: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutOfDate {
    pub changes: Vec<Change>,
}

pub struct Now<'a> {
    pub meshes: &'a BTreeMap<u32, Print>,
    pub lights: &'a BTreeMap<u32, Print>,
    pub scene: SceneInputs,
    /// Not with several scenes loaded: a new mesh may be an unbaked scene's.
    pub adds: bool,
}

pub fn compare(recorded: &BakedInputs, now: &Now<'_>, name: &dyn Fn(u32) -> String) -> OutOfDate {
    let Some(baked) = &recorded.scene else {
        return OutOfDate::default();
    };
    let mut changes = Vec::new();
    let mut entities = |kind, was: &BTreeMap<u32, Print>, is: &BTreeMap<u32, Print>| {
        for (&id, p) in was {
            let what = match is.get(&id) {
                None => "removed",
                Some(q) if q.shape != p.shape => "changed",
                Some(q) if q.pose != p.pose => "moved",
                Some(_) => continue,
            };
            changes.push(change(kind, name(id), what));
        }
        let added = is.keys().filter(|id| now.adds && !was.contains_key(id));
        changes.extend(added.map(|&id| change(kind, name(id), "added")));
    };
    entities(ChangeKind::Mesh, &recorded.meshes, now.meshes);
    entities(ChangeKind::Light, &recorded.lights, now.lights);
    for (setting, was, is) in settings(baked, &now.scene) {
        changes.push(change(
            ChangeKind::Setting,
            setting.into(),
            &format!("{was} → {is}"),
        ));
    }
    if baked.environment != now.scene.environment {
        changes.push(change(
            ChangeKind::Environment,
            "environment".into(),
            "changed",
        ));
    }
    OutOfDate { changes }
}

fn change(kind: ChangeKind, name: String, what: &str) -> Change {
    Change {
        kind,
        name,
        what: what.into(),
    }
}

/// `samplesPerPass` and `prioritizeView` only order the work.
fn settings(was: &SceneInputs, is: &SceneInputs) -> Vec<(&'static str, String, String)> {
    let rows = |s: &SceneInputs| {
        let b = &s.settings;
        [
            ("texelsPerUnit", b.texels_per_unit.to_string()),
            ("samples", b.samples.to_string()),
            ("directSamples", b.direct_samples.to_string()),
            ("bounces", b.bounces.to_string()),
            ("seed", b.seed.to_string()),
            ("maxLightmapSize", b.max_lightmap_size.to_string()),
            ("denoiser", b.denoiser.name().to_string()),
            ("directional", b.directional.to_string()),
            ("backfaceTolerance", b.backface_tolerance.to_string()),
            ("diffuseModel", s.diffuse_model.name().to_string()),
            (
                "mixedLightingMode",
                s.mixed_lighting_mode.name().to_string(),
            ),
        ]
    };
    let (was, is) = (rows(was), rows(is));
    let pairs = was.into_iter().zip(is);
    let changed = pairs.filter(|((_, a), (_, b))| a != b);
    changed.map(|((name, a), (_, b))| (name, a, b)).collect()
}

impl OutOfDate {
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    pub fn summary(&self) -> String {
        let mut counts: BTreeMap<(ChangeKind, &str), usize> = BTreeMap::new();
        let mut parts = Vec::new();
        for c in &self.changes {
            match c.kind {
                ChangeKind::Mesh | ChangeKind::Light => {
                    *counts.entry((c.kind, c.what.as_str())).or_default() += 1;
                }
                ChangeKind::Setting => parts.push(format!("{} {}", c.name, c.what)),
                ChangeKind::Environment => parts.push("environment changed".into()),
            }
        }
        let counted = counts.into_iter().map(|((kind, what), n)| {
            let noun = match (kind, n) {
                (ChangeKind::Mesh, 1) => "static mesh",
                (ChangeKind::Mesh, _) => "static meshes",
                (_, 1) => "light",
                _ => "lights",
            };
            format!("{n} {noun} {what}")
        });
        counted.chain(parts).collect::<Vec<_>>().join(", ")
    }

    pub fn line(&self, scene: &str) -> Option<String> {
        (!self.is_empty()).then(|| {
            format!(
                "{scene}: lighting is out of date ({}); run Lighting.Generate()",
                self.summary()
            )
        })
    }
}
