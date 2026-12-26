use crate::lod::LodSelection;
use crate::scene::{Casts, Near};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::passes::shadows) enum Sweep {
    Static,
    Dynamic,
    AtlasStatic,
    AtlasDynamic,
}

impl Sweep {
    pub(super) fn baked(self) -> bool {
        matches!(self, Sweep::Static | Sweep::AtlasStatic)
    }
}

/// What a sweep draws, and of which level.
#[derive(Clone, Copy)]
pub(in crate::passes::shadows) struct Gather<'a> {
    pub sweep: Sweep,
    /// The camera's pick.
    pub lod: &'a LodSelection,
    /// Whether it draws what is baked at LOD0.
    pub baked: bool,
    /// The statics of the camera's pick that the sun's static layers do not keep; `None`
    /// where no layer keeps any.
    pub unkept: Option<&'a [u32]>,
}

impl<'a> Gather<'a> {
    pub(in crate::passes::shadows) fn new(sweep: Sweep, lod: &'a LodSelection) -> Self {
        Self {
            sweep,
            lod,
            baked: sweep.baked(),
            unkept: None,
        }
    }

    pub(super) fn near(&self) -> Near<'a> {
        match (self.sweep.baked(), self.unkept) {
            (true, _) => Near::Statics,
            (false, None) => Near::PerFrame,
            (false, Some(unkept)) => Near::Listed(unkept),
        }
    }

    /// The fade it draws the caster with, `None` for one it leaves out. A bake outlives the
    /// frame, so it cannot follow the camera's LOD: `finest`.
    pub(super) fn level_of(&self, id: u32, casts: Casts, finest: &LodSelection) -> Option<u8> {
        let lod = match casts {
            Casts::Baked => finest,
            _ => self.lod,
        };
        let fade = lod.fade(id);
        (!lod.hides(id) && self.takes(casts, fade != 0)).then_some(fade)
    }

    fn takes(&self, casts: Casts, fading: bool) -> bool {
        match (self.sweep.baked(), casts) {
            (true, Casts::Baked) => self.baked,
            (true, Casts::ByView) => self.unkept.is_some() && !fading,
            (false, Casts::ByView) => self.unkept.is_none() || fading,
            (baked, _) => !baked && casts != Casts::Baked,
        }
    }
}
