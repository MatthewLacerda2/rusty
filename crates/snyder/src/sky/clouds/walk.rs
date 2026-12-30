use glam::{DVec3, Vec2, Vec3};

use super::deck::Deck;
use super::field::Hill;

/// Where a view enters and leaves a shell, in km.
#[derive(Clone, Copy)]
pub struct Ray {
    pub view: Vec3,
    pub level: Vec2,
    pub span: [f32; 2],
}

impl Ray {
    pub fn new(view: DVec3, span: [f64; 2]) -> Self {
        let view = view.as_vec3();
        Self {
            view,
            level: Vec2::new(view.x, view.z),
            span: span.map(|t| t as f32),
        }
    }
}

/// The steps of a view that are in cloud.
pub struct Walk<'a> {
    deck: &'a Deck<'a>,
    ray: &'a Ray,
    at: f32,
    /// The last place seen clear.
    clear: f32,
    /// Of a whole step; none outside.
    grown: Option<f32>,
}

pub struct Step {
    pub point: Vec3,
    pub distance: f32,
    pub length: f32,
    pub density: f32,
    pub hill: Hill,
}

/// The first step into a cloud; each after it is twice the last.
const FIRST: f32 = 0.25;

impl<'a> Walk<'a> {
    pub fn new(deck: &'a Deck<'a>, ray: &'a Ray) -> Self {
        let [start, _] = ray.span;
        Self {
            deck,
            ray,
            at: start,
            clear: start,
            grown: None,
        }
    }

    /// Where the view enters a cloud: on the steps' grid, its side would show ridges.
    fn surface(&self, mut cloudy: f32) -> f32 {
        let mut clear = self.clear;
        for _ in 0..5 {
            let middle = (clear + cloudy) / 2.0;
            let point = self.deck.at(self.ray, middle);
            let hill = self.deck.field.hills(point);
            match hill.is_some_and(|hill| self.deck.field.density(point, hill, true) > 0.0) {
                true => cloudy = middle,
                false => clear = middle,
            }
        }
        cloudy
    }
}

impl Iterator for Walk<'_> {
    type Item = Step;

    #[inline(always)]
    fn next(&mut self) -> Option<Step> {
        while self.at < self.ray.span[1] {
            let length = self.deck.step(self.ray, self.at) * self.grown.unwrap_or(1.0);
            let distance = self.at + length / 2.0;
            let point = self.deck.at(self.ray, distance);
            let hill = self.deck.field.hills(point);
            let density = hill.map_or(0.0, |hill| self.deck.field.density(point, hill, true));
            let Some(hill) = hill.filter(|_| density > 0.0) else {
                self.clear = distance;
                self.at += if hill.is_some() { length } else { 2.0 * length };
                self.grown = None;
                continue;
            };
            let Some(grown) = self.grown else {
                self.at = self.surface(distance);
                self.grown = Some(FIRST);
                continue;
            };
            self.grown = Some((grown * 2.0).min(1.0));
            self.at += length;
            return Some(Step {
                point,
                distance,
                length,
                density,
                hill,
            });
        }
        None
    }
}
