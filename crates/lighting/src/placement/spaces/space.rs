use glam::Vec3;

use super::air::{Air, STEPS};
use super::cut::NONE;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    /// The middle of its widest place.
    pub widest: Vec3,
    /// Metres between the walls there.
    pub width: f32,
    pub min: Vec3,
    pub max: Vec3,
    /// Cubic metres.
    pub volume: f32,
    /// Air near a surface with no walls around it: over a roof, a plain.
    pub open: bool,
}

/// Numbers the spaces as they are met.
pub(super) fn describe(air: &Air, label: &mut [u32]) -> Vec<Space> {
    let mut number = vec![NONE; label.len().min(1 + highest(label))];
    let (mut out, mut most): (Vec<Space>, Vec<u16>) = (Vec::new(), Vec::new());
    let cell = air.columns.frame.cell;
    for (c, l) in label.iter_mut().enumerate().filter(|l| *l.1 != NONE) {
        let (at, clear) = (air.centre(c), air.clearance(c));
        let to = &mut number[*l as usize];
        if *to == NONE {
            *to = out.len() as u32;
            most.push(0);
            out.push(Space {
                widest: at,
                width: 0.0,
                min: at,
                max: at,
                volume: 0.0,
                open: air.is_open(c),
            });
        }
        *l = *to;
        let (space, most) = (&mut out[*to as usize], &mut most[*to as usize]);
        if clear > *most {
            (*most, space.widest) = (clear, at);
            space.width = f32::from(clear) / STEPS * 2.0 * cell;
        }
        space.min = space.min.min(at - cell * 0.5);
        space.max = space.max.max(at + cell * 0.5);
        space.volume += 1.0;
        space.open |= air.is_open(c);
    }
    for s in &mut out {
        s.volume *= cell.powi(3);
    }
    out
}

fn highest(label: &[u32]) -> usize {
    let named = label.iter().filter(|&&l| l != NONE);
    named.max().map_or(0, |&l| l as usize)
}
