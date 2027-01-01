mod ear;
mod heard;
mod voice;

use std::collections::BTreeMap;

use glam::Vec3;
use rusty_acoustics::net::{Net, Node};
use rusty_components::AudioSourceComponent;

use crate::backend::VoiceId;
use ear::Ear;
pub use heard::{Around, BEND_LOSS, BEND_OCTAVES};
pub(crate) use voice::VoiceRoute;

/// Whether anything static but an entity's own is between.
pub type Walls = Box<dyn Fn(Vec3, Vec3, Option<u32>) -> bool>;

/// Metres the listener or a voice moves before what it sees is looked for again.
const STEP: f32 = 1.0;
/// Voices whose route is chosen again in a tick.
const CHOICES: usize = 3;
/// Rays a tick spent on joining loaded scenes.
const JOIN_RAYS: usize = 8;

#[derive(Default)]
pub struct Routes {
    net: Net,
    walls: Option<Walls>,
    /// What an authored place is ahead of the World's.
    offset: Vec3,
    ear: Ear,
    voices: BTreeMap<VoiceId, VoiceRoute>,
    cursor: Option<VoiceId>,
}

/// In the World's places.
pub(crate) struct Muffled<'a> {
    pub at: Vec3,
    pub entity: Option<u32>,
    pub source: &'a AudioSourceComponent,
    /// Gain through the wall, distance included.
    pub through: f32,
    pub occlusion: f32,
}

#[derive(Default)]
struct Sees(BTreeMap<Node, bool>);

impl Routes {
    pub fn net_mut(&mut self) -> &mut Net {
        &mut self.net
    }

    pub fn is_empty(&self) -> bool {
        self.net.is_empty()
    }

    /// No paths, and no route still fading.
    pub(crate) fn is_idle(&self) -> bool {
        self.net.is_empty() && self.voices.is_empty()
    }

    pub(crate) fn set_walls(&mut self, walls: Walls) {
        self.walls = Some(walls);
    }

    pub fn set_offset(&mut self, offset: Vec3) {
        self.offset = offset;
    }

    pub(crate) fn shift_origin(&mut self, by: Vec3) {
        self.offset -= by;
    }

    /// A new Play hears as the first did.
    pub(crate) fn reset(&mut self) {
        *self = Self {
            walls: self.walls.take(),
            offset: self.offset,
            ..Self::default()
        };
    }

    pub(crate) fn track(&mut self, id: VoiceId, route: Option<VoiceRoute>) {
        if let Some(route) = route {
            self.voices.insert(id, route);
        }
    }

    pub(crate) fn start(&mut self, listener: Vec3, voice: &Muffled) -> Option<VoiceRoute> {
        if self.net.is_empty() || voice.occlusion <= 0.0 {
            return None;
        }
        self.listen_now(listener, voice.source.final_distance);
        let mut route = VoiceRoute::default();
        self.choose(&mut route, voice, listener);
        route.land();
        self.lean(&mut route, voice, listener, f32::INFINITY);
        Some(route)
    }

    pub(crate) fn tick(
        &mut self,
        listener: Vec3,
        dt: f32,
        muffled: &BTreeMap<VoiceId, Muffled>,
        paths: bool,
    ) {
        self.voices.retain(|id, _| muffled.contains_key(id));
        if !paths {
            self.forget(listener, muffled);
        }
        self.join();
        let reach = muffled.values().map(|m| m.source.final_distance);
        let Some(reach) = reach.max_by(f32::total_cmp) else {
            return;
        };
        if paths {
            self.choose_due(listener, reach, muffled);
        }
        let mut voices = std::mem::take(&mut self.voices);
        for (id, route) in &mut voices {
            route.step(dt);
            self.lean(route, &muffled[id], listener, dt);
        }
        if self.net.is_empty() {
            voices.retain(|_, route| !route.is_over());
        }
        self.voices = voices;
    }

    fn choose_due(&mut self, listener: Vec3, reach: f32, muffled: &BTreeMap<VoiceId, Muffled>) {
        self.listen(listener, reach);
        for id in self.due(muffled) {
            let mut route = self.voices.remove(&id).unwrap_or_default();
            self.choose(&mut route, &muffled[&id], listener);
            self.voices.insert(id, route);
            self.cursor = Some(id);
        }
    }

    fn forget(&mut self, listener: Vec3, muffled: &BTreeMap<VoiceId, Muffled>) {
        let from = listener + self.offset;
        for (id, route) in &mut self.voices {
            let voice = &muffled[id];
            route.fade_out(from, voice.at + self.offset, voice.source);
        }
        (self.net, self.ear, self.cursor) = (Net::default(), Ear::default(), None);
    }

    fn due(&self, muffled: &BTreeMap<VoiceId, Muffled>) -> Vec<VoiceId> {
        let stamp = self.stamp();
        let behind = !self.ear.search().holds(&self.net);
        let due = |(id, m): &(&VoiceId, &Muffled)| {
            let route = self.voices.get(id);
            // One whose door shut is heard by it until the search knows another way.
            let waits = route.and_then(VoiceRoute::route);
            let waits = behind && waits.is_some_and(|r| !r.is_open(&self.net));
            let stale = |r: &VoiceRoute| r.is_stale(stamp, m.at + self.offset);
            !waits && route.map_or(!self.net.is_empty(), stale)
        };
        let mut due: Vec<VoiceId> = muffled.iter().filter(due).map(|(&id, _)| id).collect();
        let next = due.partition_point(|id| Some(*id) <= self.cursor);
        due.rotate_left(next);
        due.truncate(CHOICES);
        due
    }

    pub(crate) fn route(&self, id: VoiceId) -> Option<&VoiceRoute> {
        self.voices.get(&id)
    }

    pub(crate) fn around_of(
        &self,
        route: &VoiceRoute,
        listener: Vec3,
        voice: &Muffled,
    ) -> Option<Around> {
        let (from, to) = (listener + self.offset, voice.at + self.offset);
        let mut around = route.around(from, to, voice)?;
        around.at -= self.offset;
        Some(around)
    }

    /// Every route now heard, listener to voice, in authored places.
    pub fn live(&self, listener: Vec3, at: impl Fn(VoiceId) -> Option<Vec3>) -> Vec<Vec<Vec3>> {
        let routes = self.voices.iter().filter_map(|(&id, v)| {
            let mut way = vec![listener + self.offset];
            way.extend(v.route()?.points());
            way.push(at(id)? + self.offset);
            Some(way)
        });
        routes.collect()
    }

    fn join(&mut self) {
        let offset = self.offset;
        if let Some(walls) = &self.walls {
            let clear = |a: Vec3, b: Vec3| !walls(a - offset, b - offset, None);
            self.net.join(&clear, JOIN_RAYS);
        }
    }
}

impl Sees {
    fn already(nodes: &[Node]) -> Self {
        Self(nodes.iter().map(|&n| (n, true)).collect())
    }

    fn look(&mut self, node: Node, clear: impl FnOnce() -> bool) -> bool {
        *self.0.entry(node).or_insert_with(clear)
    }
}

#[cfg(test)]
mod tests;
