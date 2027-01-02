//! A bake's lights as `rt/bake_light.wgsl`'s `BakeLamp`s.

use rusty_lighting::lightmap::{BakeLight, LightShape};

/// `rt::bake_light`'s `LAMP_*` kinds and flags.
const DIRECTIONAL: u32 = 0;
const POINT: u32 = 1;
const SPOT: u32 = 2;
const AREA: u32 = 3;
const BAKES_DIRECT: u32 = 1;
const GLOBAL: u32 = 2;
const NO_MASK: u32 = u32::MAX;

/// `position` is an Area light's centre and `direction` its `forward`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Lamp {
    pub kind: u32,
    pub flags: u32,
    pub mask: u32,
    pub pad: u32,
    pub radiance: [f32; 3],
    pub range: f32,
    pub position: [f32; 3],
    pub cos_inner: f32,
    pub direction: [f32; 3],
    pub cos_outer: f32,
    pub right: [f32; 3],
    pub pad_a: f32,
    pub up: [f32; 3],
    pub pad_b: f32,
}

impl Lamp {
    /// `global`: `lightmap::SourceTable::lamps_global`'s.
    pub fn of(light: &BakeLight, global: bool) -> Self {
        let mut lamp = Lamp {
            flags: (u32::from(light.bakes_direct) * BAKES_DIRECT) | (u32::from(global) * GLOBAL),
            mask: light.mask_channel.map_or(NO_MASK, u32::from),
            radiance: light.radiance.to_array(),
            ..Default::default()
        };
        match light.shape {
            LightShape::Directional { direction } => {
                lamp.kind = DIRECTIONAL;
                lamp.direction = direction.to_array();
            }
            LightShape::Point { position, range } => {
                (lamp.kind, lamp.range) = (POINT, range);
                lamp.position = position.to_array();
            }
            LightShape::Spot {
                position,
                direction,
                range,
                cos_inner,
                cos_outer,
            } => {
                (lamp.kind, lamp.range) = (SPOT, range);
                (lamp.position, lamp.direction) = (position.to_array(), direction.to_array());
                (lamp.cos_inner, lamp.cos_outer) = (cos_inner, cos_outer);
            }
            LightShape::Area(area) => {
                (lamp.kind, lamp.range) = (AREA, area.range);
                (lamp.position, lamp.direction) = (area.center.to_array(), area.forward.to_array());
                (lamp.right, lamp.up) = (area.right.to_array(), area.up.to_array());
            }
        }
        lamp
    }

    /// Shadow rays one texel casts toward it, at most: the chunk's cost.
    pub fn rays(&self, strata: u32) -> u64 {
        let own = match (self.flags & BAKES_DIRECT != 0, self.kind == AREA) {
            (false, _) => 0,
            (true, true) => 2 * u64::from(strata * strata),
            (true, false) => 1,
        };
        own + u64::from(self.mask != NO_MASK)
    }
}
