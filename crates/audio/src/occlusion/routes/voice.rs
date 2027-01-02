use glam::Vec3;
use rusty_acoustics::net::{cut_end, cut_start, Node, Route};
use rusty_components::AudioSourceComponent;

use super::heard::{Around, Heard};
use super::{Muffled, Routes, Sees, STEP};
use crate::mixer::settings::LOW_PASS_OFF;
use crate::occlusion::FADE_SECONDS;

/// Points a voice's routes may end at.
const ENDS: usize = 4;
/// Points looked for when a shut door hides some of those.
const PAST_DOOR: usize = 32;
/// How much louder another route must be to take over, so two as good never take turns.
const LOUDER: f32 = 1.1;

/// What a voice's choice was made from: the search and the net.
pub(super) type Stamp = (u64, u64);

#[derive(Default)]
pub(crate) struct VoiceRoute {
    at: Option<Vec3>,
    loads: u64,
    seen: Vec<Node>,
    sees: Sees,
    /// Looked for `PAST_DOOR` of them.
    wide: bool,
    chosen: Option<Stamp>,
    route: Option<Route>,
    was: Option<Heard>,
    part: f32,
    lead: f32,
}

impl VoiceRoute {
    pub fn route(&self) -> Option<&Route> {
        self.route.as_ref()
    }

    pub fn is_stale(&self, now: Stamp, at: Vec3) -> bool {
        self.chosen != Some(now) || !self.is_near(at)
    }

    fn is_near(&self, at: Vec3) -> bool {
        self.at.is_some_and(|was| was.distance(at) < STEP)
    }

    fn look(&mut self, seen: Vec<Node>, wide: bool) {
        self.sees = Sees::already(&seen);
        (self.seen, self.wide) = (seen, wide);
    }

    pub fn fade_out(&mut self, from: Vec3, to: Vec3, source: &AudioSourceComponent) {
        if self.route.is_some() {
            (self.was, self.part) = (self.heard(from, to, source), 0.0);
            self.route = None;
        }
        (self.at, self.chosen, self.wide) = (None, None, false);
        (self.seen, self.sees) = Default::default();
    }

    pub fn land(&mut self) {
        (self.was, self.part) = (None, 1.0);
    }

    pub fn step(&mut self, dt: f32) {
        self.part = (self.part + dt.max(0.0) / FADE_SECONDS).min(1.0);
        // The last route's cutoff is heard until the wall's has taken its place.
        if self.part >= 1.0 && (self.route.is_some() || self.lead <= 0.0) {
            self.was = None;
        }
    }

    pub fn is_over(&self) -> bool {
        self.route.is_none() && self.was.is_none()
    }

    fn heard(&self, from: Vec3, to: Vec3, source: &AudioSourceComponent) -> Option<Heard> {
        let now = self.route.as_ref();
        let now = now.map(|r| Heard::by(r, from, to, source));
        match (self.was, now) {
            (None, None) => None,
            (None, Some(now)) => Some(now.after(now.silent(), self.part)),
            (Some(was), now) => Some(now.unwrap_or(was.silent()).after(was, self.part)),
        }
    }

    pub fn around(&self, from: Vec3, to: Vec3, voice: &Muffled) -> Option<Around> {
        let heard = self.heard(from, to, voice.source)?;
        Some(Around {
            gain: heard.gain * voice.occlusion,
            at: heard.at,
            low_pass: LOW_PASS_OFF * (-heard.octaves * voice.occlusion).exp2(),
            lead: self.lead,
            length: heard.length,
        })
    }
}

impl Routes {
    pub(super) fn stamp(&self) -> Stamp {
        (self.ear.searches(), self.net.borrow().clock())
    }

    /// The loudest open route, the one it has unless another is clearly louder.
    pub(super) fn choose(&mut self, v: &mut VoiceRoute, voice: &Muffled, listener: Vec3) {
        let (from, to) = (listener + self.offset, voice.at + self.offset);
        if !v.is_near(to) || v.loads != self.net.borrow().loads() {
            (v.at, v.loads) = (Some(to), self.net.borrow().loads());
            v.look(self.seen_from(to, ENDS, voice.entity), false);
        }
        if !v.wide && v.seen.iter().any(|&end| self.is_shut(to, end)) {
            v.look(self.seen_from(to, PAST_DOOR, voice.entity), true);
        }
        v.chosen = Some(self.stamp());
        let heard = |r: &Route| Heard::by(r, from, to, voice.source);
        let kept = v.route.as_ref().filter(|r| r.is_open(&self.net.borrow()));
        let kept = kept.map(|r| r.nodes().to_vec());
        let kept = kept
            .filter(|n| self.ear_sees(n[0]) && self.voice_sees(v, n[n.len() - 1], voice.entity));
        let kept = kept.and_then(|n| self.tightened(v, n, voice.entity));
        let mut best = kept.map(|r| (heard(&r).gain * LOUDER, r));
        let mut ends = v.seen.clone();
        ends.retain(|&end| self.voice_sees(v, end, voice.entity));
        ends.truncate(ENDS);
        for &end in &ends {
            let way = self.ear.search().way_to(end);
            // By way of another of them, it is that one's.
            let way = way.filter(|w| !w[..w.len() - 1].iter().any(|n| ends.contains(n)));
            let route = way.and_then(|w| self.tightened(v, w, voice.entity));
            let Some(route) = route.filter(|r| r.is_open(&self.net.borrow())) else {
                continue;
            };
            let gain = heard(&route).gain;
            if gain > best.as_ref().map_or(0.0, |b| b.0) {
                best = Some((gain, route));
            }
        }
        let best = best.filter(|b| b.0 > 0.0).map(|b| b.1);
        if best != v.route {
            (v.was, v.part) = (v.heard(from, to, voice.source), 0.0);
            v.route = best;
        }
    }

    fn tightened(
        &mut self,
        v: &mut VoiceRoute,
        mut nodes: Vec<Node>,
        of: Option<u32>,
    ) -> Option<Route> {
        cut_start(&mut nodes, |n| self.ear_sees(n));
        cut_end(&mut nodes, |n| self.voice_sees(v, n, of));
        Route::new(&self.net.borrow(), nodes)
    }

    fn voice_sees(&self, v: &mut VoiceRoute, node: Node, of: Option<u32>) -> bool {
        let Some(at) = v.at else {
            return false;
        };
        v.sees.look(node, || self.is_clear(at, node, of)) && !self.is_shut(at, node)
    }

    /// Moves the cutoff's lead towards the louder of wall and route.
    pub(super) fn lean(&self, v: &mut VoiceRoute, voice: &Muffled, listener: Vec3, dt: f32) {
        let around = self.around_of(v, listener, voice).map_or(0.0, |a| a.gain);
        let to = if around > voice.through { 1.0 } else { 0.0 };
        let step = dt.max(0.0) / FADE_SECONDS;
        v.lead += (to - v.lead).clamp(-step, step);
    }
}
