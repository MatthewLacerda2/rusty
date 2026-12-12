//! Rotations come from the clip, lengths from the character (`docs/api/Animator.md`,
//! *Bone lengths*).

use std::borrow::Cow;
use std::collections::BTreeMap;

use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};

use super::root_chain;
use rusty_asset::mesh_data::{JointTransform, SkinData};

/// Model units.
const MIN_HEIGHT: f32 = 1e-4;

/// A bone at `1` has no entry, so none saves and poses as never set.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BoneLengths {
    factors: BTreeMap<String, f32>,
    /// Made when the factors or the skin change, not every tick.
    #[serde(skip)]
    resolved: Option<Lengthened>,
}

impl PartialEq for BoneLengths {
    fn eq(&self, other: &Self) -> bool {
        self.factors == other.factors
    }
}

impl BoneLengths {
    pub fn is_empty(&self) -> bool {
        self.factors.is_empty()
    }

    pub fn get(&self, bone: &str) -> f32 {
        self.factors.get(bone).copied().unwrap_or(1.0)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, f32)> {
        self.factors.iter().map(|(n, f)| (n.as_str(), *f))
    }

    pub fn set(&mut self, bone: &str, factor: f32) -> Result<(), String> {
        if !(factor.is_finite() && factor > 0.0) {
            return Err(format!(
                "bone length factor for '{bone}' must be finite and above 0, got {factor}"
            ));
        }
        match factor == 1.0 {
            true => self.factors.remove(bone),
            false => self.factors.insert(bone.to_string(), factor),
        };
        self.resolved = None;
        Ok(())
    }

    pub fn drop_missing(&mut self, skin: &SkinData) -> Vec<String> {
        let missing: Vec<String> = (self.factors.keys())
            .filter(|n| !skin.names.iter().any(|s| s == *n))
            .cloned()
            .collect();
        for name in &missing {
            self.factors.remove(name);
        }
        if !missing.is_empty() {
            self.resolved = None;
        }
        missing
    }

    pub fn resolve(&mut self, skin: &SkinData, root_bone: &str) {
        if self.is_empty() {
            return;
        }
        let stale = self
            .resolved
            .as_ref()
            .is_none_or(|r| !r.fits(skin, root_bone));
        if stale {
            self.resolved = Lengthened::of(self, skin, root_bone);
        }
    }

    /// `None` without a factor, so an animator with none does no extra work.
    pub fn lengthened(&self, skin: &SkinData, root_bone: &str) -> Option<Cow<'_, Lengthened>> {
        if self.is_empty() {
            return None;
        }
        match &self.resolved {
            Some(r) if r.fits(skin, root_bone) => Some(Cow::Borrowed(r)),
            _ => Lengthened::of(self, skin, root_bone).map(Cow::Owned),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lengthened {
    /// Per slot: its parent's factor.
    pub scale: Vec<f32>,
    /// A re-import replaces the skin in place, keeping names.
    measured: Measured,
    root_bone: String,
    pub hips: Option<Hips>,
}

#[derive(Clone, Debug, PartialEq)]
struct Measured {
    names: Vec<String>,
    parents: Vec<Option<usize>>,
    local_bind: Vec<JointTransform>,
    bind_global: Vec<Mat4>,
    mesh_inverse: Mat4,
}

impl Measured {
    fn of(skin: &SkinData) -> Self {
        Self {
            names: skin.names.clone(),
            parents: skin.parents.clone(),
            local_bind: skin.local_bind.clone(),
            bind_global: skin.bind_global.clone(),
            mesh_inverse: skin.mesh_inverse,
        }
    }

    fn matches(&self, skin: &SkinData) -> bool {
        self.names == skin.names
            && self.parents == skin.parents
            && self.local_bind == skin.local_bind
            && self.bind_global == skin.bind_global
            && self.mesh_inverse == skin.mesh_inverse
    }
}

/// `t' = rest + drop + (t - rest) * ratio`, in the parent's space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hips {
    pub slot: usize,
    pub ratio: f32,
    pub rest: Vec3,
    pub drop: Vec3,
}

impl Lengthened {
    fn of(lengths: &BoneLengths, skin: &SkinData, root_bone: &str) -> Option<Self> {
        let joints = skin.local_bind.len();
        let scale = (0..joints)
            .map(|s| match skin.parents.get(s).copied().flatten() {
                Some(p) if p < joints => lengths.get(&skin.name(p)),
                _ => 1.0,
            })
            .collect();
        let mut out = Self {
            scale,
            measured: Measured::of(skin),
            root_bone: root_bone.to_string(),
            hips: None,
        };
        out.hips = out.hips_of(skin);
        Some(out)
    }

    fn fits(&self, skin: &SkinData, root_bone: &str) -> bool {
        self.root_bone == root_bone && self.measured.matches(skin)
    }

    pub fn ratio(&self) -> f32 {
        self.hips.map_or(1.0, |h| h.ratio)
    }

    fn hips_of(&self, skin: &SkinData) -> Option<Hips> {
        let slot = *root_chain(skin, &self.root_bone)?.last()?;
        let model = skin.mesh_to_model();
        let plain = globals(skin, model, |_| 1.0, slot);
        let long = globals(skin, model, |s| self.scale[s], slot);
        let height = |g: &[Mat4]| {
            let lowest = g.iter().map(|m| m.w_axis.y).fold(f32::INFINITY, f32::min);
            g[slot].w_axis.y - lowest
        };
        let (from, to) = (height(&plain), height(&long));
        let ratio = to / from;
        if from.abs() < MIN_HEIGHT || !(ratio.is_finite() && ratio > 0.0) {
            return None;
        }
        let parent = match skin.parents.get(slot).copied().flatten() {
            Some(p) => long[p],
            None => model * skin.root_offset(slot),
        };
        let down = Vec3::new(0.0, to - from, 0.0);
        let drop = parent.inverse().transform_vector3(down);
        let rest = skin.local_bind.get(slot)?.translation;
        drop.is_finite().then_some(Hips {
            slot,
            ratio,
            rest,
            drop,
        })
    }

    pub fn joint(&self, slot: usize, mut local: JointTransform) -> JointTransform {
        match self.hips.filter(|h| h.slot == slot) {
            Some(h) => local.translation = h.rest + h.drop + (local.translation - h.rest) * h.ratio,
            None => local.translation *= self.scale.get(slot).copied().unwrap_or(1.0),
        }
        local
    }

    pub fn apply(&self, pose: &mut [Option<JointTransform>]) {
        for (slot, local) in pose.iter_mut().enumerate() {
            if let Some(l) = local {
                *l = self.joint(slot, *l);
            }
        }
    }

    pub fn moves(&self, slot: usize) -> bool {
        self.scale.get(slot).is_some_and(|&s| s != 1.0) || self.hips.is_some_and(|h| h.slot == slot)
    }
}

/// Model-space rest globals; the root bone keeps its rest, as its height is what is measured.
fn globals(skin: &SkinData, model: Mat4, scale: impl Fn(usize) -> f32, root: usize) -> Vec<Mat4> {
    let mut out: Vec<Mat4> = Vec::with_capacity(skin.local_bind.len());
    for (slot, local) in skin.local_bind.iter().enumerate() {
        let g = match skin
            .parents
            .get(slot)
            .copied()
            .flatten()
            .filter(|&p| p < slot)
        {
            Some(p) => {
                let mut local = *local;
                if slot != root {
                    local.translation *= scale(slot);
                }
                out[p] * local.matrix()
            }
            None => {
                model
                    * skin
                        .bind_global
                        .get(slot)
                        .copied()
                        .unwrap_or(Mat4::IDENTITY)
            }
        };
        out.push(g);
    }
    out
}
