use serde::Serialize;

use crate::lighting::probe::ProbeVolume;
use crate::lighting::reflection_probe::ReflectionProbeSet;
use crate::Scene;

macro_rules! scene_level {
    (authored { $($field:ident: $ty:ty => $same:ident;)* }) => {
        /// The authored scene settings, compared field by field as an edit sees them.
        #[derive(Clone, Debug)]
        pub(super) struct SceneLevel {
            $($field: $ty,)*
        }

        impl SceneLevel {
            pub(super) fn capture(scene: &Scene) -> Self {
                Self { $($field: scene.$field.clone(),)* }
            }

            pub(super) fn matches(&self, scene: &Scene) -> bool {
                true $(&& $same(&self.$field, &scene.$field))*
            }
        }
    };
}

crate::state::inventory::authored_fields!(scene_level {});

fn eq<T: PartialEq>(a: &T, b: &T) -> bool {
    a == b
}

/// `==` first, as serializing the material library on every edit frame is dear; on a
/// mismatch the saved form decides, so a NaN is no edit.
fn eq_or_bytes<T: PartialEq + Serialize>(a: &T, b: &T) -> bool {
    a == b || same_bytes(a, b)
}

fn same_bytes<T: Serialize>(a: &T, b: &T) -> bool {
    serde_json::to_vec(a).ok() == serde_json::to_vec(b).ok()
}

/// Placement only: a bake's SH and occlusion are no edit.
fn same_probes(a: &ProbeVolume, b: &ProbeVolume) -> bool {
    a.grid() == b.grid()
        && a.probes().len() == b.probes().len()
        && a.probes()
            .iter()
            .zip(b.probes())
            .all(|(p, q)| eq_or_bytes(&p.position, &q.position) && p.manual == q.manual)
}

/// Placement only: a bake's cubemap and irradiance are no edit.
fn same_reflections(a: &ReflectionProbeSet, b: &ReflectionProbeSet) -> bool {
    a.probes.len() == b.probes.len()
        && a.probes.iter().zip(&b.probes).all(|(p, q)| {
            let unbaked = |r: &crate::lighting::reflection_probe::ReflectionProbe| {
                let mut r = r.clone();
                r.cubemap_path.clear();
                r.irradiance = None;
                r
            };
            p == q || eq_or_bytes(&unbaked(p), &unbaked(q))
        })
}
