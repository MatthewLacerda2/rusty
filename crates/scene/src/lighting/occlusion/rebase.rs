//! A root near authored zero loses low bits when shifted 1024 m, so `World + offset` misses
//! the placement the bake printed: a shift (or an additive join) keeps the authored position,
//! and `gather` prints from it.

use std::collections::BTreeMap;

use glam::{DVec3, Vec3};

/// Root → (authored position, the World position standing for it).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rebased(BTreeMap<u32, (Vec3, Vec3)>);

fn same(a: Vec3, b: Vec3) -> bool {
    a.to_array().map(f32::to_bits) == b.to_array().map(f32::to_bits)
}

fn folded(at: Vec3, offset: DVec3) -> Vec3 {
    (at.as_dvec3() + offset).as_vec3()
}

impl Rebased {
    /// The kept one while `root` is still at `at`, else `at + offset`.
    pub fn authored(&self, root: u32, at: Vec3, offset: DVec3) -> Vec3 {
        match self.0.get(&root) {
            Some(&(authored, live)) if same(live, at) => authored,
            _ => folded(at, offset),
        }
    }

    pub(crate) fn keep(&mut self, root: u32, authored: Vec3, at: Vec3, offset: DVec3) {
        match same(folded(at, offset), authored) {
            true => self.0.remove(&root),
            false => self.0.insert(root, (authored, at)),
        };
    }

    /// `(root, authored, at)` for every root: one gone or reparented is forgotten.
    pub(crate) fn rebuild(&mut self, moved: Vec<(u32, Vec3, Vec3)>, offset: DVec3) {
        let lossy = moved
            .into_iter()
            .filter(|&(_, a, at)| !same(folded(at, offset), a));
        self.0 = lossy.map(|(id, a, at)| (id, (a, at))).collect();
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
