//! How much of the sky the clouds cover, and how much light they let down.

use std::f64::consts::PI;

use glam::DVec3;

use super::deck::{diffused, Deck};
use super::lit::Left;
use super::walk::Ray;
use crate::sky::Air;

/// The depth that hides a tenth of what is behind.
const HIDDEN: f32 = 0.105_36;

const VIEWS: usize = 900;
const HALVINGS: usize = 10;

/// Evenly over the sky higher than an `up`.
pub fn spiral(count: usize, up: f64) -> impl Iterator<Item = DVec3> {
    let golden = PI * (3.0 - 5.0_f64.sqrt());
    (0..count).map(move |i| {
        let y = 1.0 - (1.0 - up) * (i as f64 + 0.5) / count as f64;
        let (sin, cos) = (golden * i as f64).sin_cos();
        let level = (1.0 - y * y).sqrt();
        DVec3::new(level * cos, y, level * sin)
    })
}

/// Over the upper half of the dome by its area, 30 degrees up and more, the decks come to cover
/// `clouds` of the sky: each its share of that, and the one with the most what the others leave.
pub fn set(air: &Air, decks: &mut [(Deck<'_>, f64)], clouds: f64) {
    let views: Vec<_> = spiral(VIEWS, 0.5).collect();
    let mut covered = vec![false; VIEWS];
    let mut order: Vec<_> = decks.iter_mut().collect();
    order.sort_by(|a, b| a.1.total_cmp(&b.1));
    let last = order.len().saturating_sub(1);
    for (i, (deck, share)) in order.into_iter().enumerate() {
        let is_last = i == last;
        let wanted = if is_last { clouds } else { clouds * *share };
        let [mut none, mut full] = deck.field.extremes();
        deck.field.bias = full;
        if wanted >= 1.0 {
            continue;
        }
        let rays: Vec<_> = views.iter().map(|view| ray(air, deck, *view)).collect();
        let hides = |deck: &Deck, i: usize| rays[i].is_some_and(|ray| deck.depth(&ray) > HIDDEN);
        for _ in 0..HALVINGS {
            deck.field.bias = (none + full) / 2.0;
            let hidden = |i: usize| (is_last && covered[i]) || hides(deck, i);
            let count = (0..VIEWS).filter(|&i| hidden(i)).count();
            if (count as f64) < wanted * VIEWS as f64 {
                none = deck.field.bias;
            } else {
                full = deck.field.bias;
            }
        }
        for (i, covered) in covered.iter_mut().enumerate() {
            *covered |= hides(deck, i);
        }
    }
}

pub fn ray(air: &Air, deck: &Deck, view: DVec3) -> Option<Ray> {
    let [near, far] = [deck.base, deck.top()].map(|height| air.reach(view.y, height.into()));
    Some(Ray::new(view, [near?, far?]))
}

/// Of a sky's light, what one deck lets down to level ground.
pub fn let_down(air: &Air, deck: &Deck) -> Left {
    let (mut light, mut straight, mut whole) = (0.0, 0.0, 0.0);
    for view in spiral(400, 0.2) {
        let depth = ray(air, deck, view).map_or(0.0, |ray| deck.depth(&ray));
        light += view.y * f64::from(diffused(depth * view.y as f32));
        straight += view.y * f64::from((-depth).exp());
        whole += view.y;
    }
    Left {
        whole: light / whole,
        straight: straight / whole,
    }
}
