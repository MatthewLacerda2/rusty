//! The recorded inputs against the scene now, and the console's line.

use std::collections::BTreeMap;

use super::{Print, SceneInputs};
use crate::lighting::settings::Denoiser;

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

/// Per entity, how it differs from the bake.
pub type Diff = BTreeMap<u32, &'static str>;

pub fn judge(was: Option<&Print>, is: Option<&Print>, adds: bool) -> Option<&'static str> {
    match (was, is) {
        (Some(_), None) => Some("removed"),
        (None, Some(_)) => adds.then_some("added"),
        (Some(p), Some(q)) if q.shape != p.shape => Some("changed"),
        (Some(p), Some(q)) if q.pose != p.pose => Some("moved"),
        _ => None,
    }
}

pub fn diff(was: &BTreeMap<u32, Print>, is: &BTreeMap<u32, Print>, adds: bool) -> Diff {
    let ids: std::collections::BTreeSet<u32> = was.keys().chain(is.keys()).copied().collect();
    let judged = ids
        .into_iter()
        .map(|id| (id, judge(was.get(&id), is.get(&id), adds)));
    judged.filter_map(|(id, what)| Some((id, what?))).collect()
}

/// `baked`: `None` when the active scene recorded nothing, so only other scenes' rows count.
pub fn report(
    (baked, now): (Option<&SceneInputs>, &SceneInputs),
    [meshes, lights]: [&Diff; 2],
    name: &dyn Fn(u32) -> String,
) -> OutOfDate {
    let rows = |kind, diff: &Diff| {
        let rows = diff.iter().map(move |(&id, what)| (kind, id, *what));
        rows.collect::<Vec<_>>()
    };
    let entities = rows(ChangeKind::Mesh, meshes).into_iter();
    let entities = entities.chain(rows(ChangeKind::Light, lights));
    let mut changes: Vec<_> = entities
        .map(|(kind, id, what)| change(kind, name(id), what))
        .collect();
    let Some(baked) = baked else {
        return OutOfDate { changes };
    };
    for (setting, was, is) in settings(baked, now) {
        let what = format!("{was} → {is}");
        changes.push(change(ChangeKind::Setting, setting.into(), &what));
    }
    if baked.environment != now.environment {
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

/// `samplesPerPass` and `prioritizeView` only order the work, `lightProbeSampleMultiplier` is the
/// light probes' alone, and every `lightmapper` bakes the same light within noise; `filterRadius`
/// counts unless both bakes' denoiser is `None`, the one that ignores it (the Gaussian also runs
/// after OIDN).
fn settings(was: &SceneInputs, is: &SceneInputs) -> Vec<(&'static str, String, String)> {
    let filtered = [was, is]
        .iter()
        .any(|s| s.settings.denoiser != Denoiser::None);
    let rows = |s: &SceneInputs| {
        let b = &s.settings;
        let radius = filtered.then(|| ("filterRadius", b.filter_radius.to_string()));
        let rows = [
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
        ];
        rows.into_iter().chain(radius).collect::<Vec<_>>()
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
