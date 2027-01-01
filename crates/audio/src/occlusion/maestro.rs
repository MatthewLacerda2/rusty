use std::collections::BTreeMap;

use glam::Vec3;

use super::routes::{Muffled, Routes, VoiceRoute, Walls};
use super::{cast, Muffle, Occluder, OcclusionSettings, VoiceOcclusion};
use crate::backend::{VoiceId, VoiceMix};
use crate::maestro::{AudioMaestro, LiveVoice, OneShot};
use crate::mix::resolve_voice;
use crate::propagation::Propagation;
use crate::spatial::distance_rolloff;
use rusty_components::AudioSourceComponent;
use rusty_core::collections::Map;

/// Whether `source` is occluded at all: spatialized and not opted out.
pub fn eligible(source: &AudioSourceComponent) -> bool {
    source.occlusion_enabled && source.spatial_blend > 0.0
}

/// Voice, owning entity, position, and whether it is `eligible`.
type Candidate = (VoiceId, Option<u32>, Vec3, bool);

pub(crate) struct Started {
    pub occluded: Muffle,
    pub route: Option<VoiceRoute>,
    pub mix: VoiceMix,
}

fn muffled(
    source: &AudioSourceComponent,
    entity: Option<u32>,
    at: Vec3,
    listener: Vec3,
    occlusion: Muffle,
) -> Muffled<'_> {
    let rolloff = distance_rolloff(
        at.distance(listener),
        source.initial_distance,
        source.final_distance,
    );
    Muffled {
        at,
        entity,
        source,
        through: rolloff * occlusion.gain(),
        occlusion: occlusion.blocked,
    }
}

type Heard<'a> = (VoiceId, Option<u32>, &'a AudioSourceComponent, Vec3);

fn heard<'a>(
    entities: &'a Map<u32, LiveVoice>,
    shots: &'a BTreeMap<VoiceId, OneShot>,
) -> impl Iterator<Item = Heard<'a>> {
    let entities =
        (entities.iter()).map(|(&id, live)| (live.voice, Some(id), &live.source, live.position));
    entities.chain(
        shots
            .iter()
            .map(|(&id, s)| (id, None, &s.source, s.position)),
    )
}

impl AudioMaestro {
    pub fn set_occluder(&mut self, occluder: Occluder) {
        self.occlusion.occluder = Some(occluder);
    }

    pub fn occlusion_settings(&self) -> OcclusionSettings {
        self.occlusion.settings
    }

    /// Live voices pick the change up on their next cast.
    pub fn set_occlusion_settings(&mut self, settings: OcclusionSettings) {
        self.occlusion.settings = OcclusionSettings {
            strength: settings.strength.clamp(0.0, 1.0),
            voices_per_tick: settings.voices_per_tick.max(1),
            loss_per_metre: settings.loss_per_metre.max(0.0),
            ..settings
        };
    }

    pub fn source_occlusion(&self, id: u32) -> f32 {
        self.entity_voices
            .get(&id)
            .map_or(0.0, |live| self.occlusion.factor(live.voice))
    }

    /// The muffle a voice about to start at `at` gets: cast now, so its first
    /// sample is already muffled. None when it is not occluded or occlusion is off.
    pub(crate) fn cast_voice(
        &self,
        source: &AudioSourceComponent,
        entity: Option<u32>,
        at: Vec3,
    ) -> Muffle {
        let off = self.propagation() == Propagation::Off;
        if off || self.occlusion.settings.strength <= 0.0 || !eligible(source) {
            return Muffle::default();
        }
        self.cast_at(entity, at)
    }

    pub(crate) fn resolve_start(
        &mut self,
        source: &AudioSourceComponent,
        entity: Option<u32>,
        volume: f32,
        at: Vec3,
    ) -> Started {
        let occluded = self.cast_voice(source, entity, at);
        let applied = occluded.scaled(self.occlusion.settings.strength);
        let ear = self.occlusion.listener;
        let voice = muffled(source, entity, at, ear, applied);
        let paths = self.propagation() == Propagation::Paths;
        let routes = &mut self.occlusion.routes;
        let route = paths.then(|| routes.start(ear, &voice)).flatten();
        let listener = self.env.listener.position;
        let around = route.as_ref();
        let around = around.and_then(|r| routes.around_of(r, listener, &voice));
        Started {
            mix: resolve_voice(&self.env, source, volume, at, applied, around),
            occluded,
            route,
        }
    }

    pub(crate) fn track_occlusion(&mut self, voice: VoiceId, started: Started) {
        let at = VoiceOcclusion::at(started.occluded);
        self.occlusion.voices.insert(voice, at);
        self.occlusion.routes.track(voice, started.route);
    }

    pub fn set_walls(&mut self, walls: Walls) {
        self.occlusion.routes.set_walls(walls);
    }

    pub fn routes_mut(&mut self) -> &mut Routes {
        &mut self.occlusion.routes
    }

    pub fn listen_from(&mut self, listener: Vec3) {
        self.occlusion.listener = listener;
    }

    /// Listener to voice, in authored places.
    pub fn live_routes(&self) -> Vec<Vec<Vec3>> {
        let lives = self.entity_voices.values();
        let at = |id| {
            let live = lives.clone().find(|l| l.voice == id).map(|l| l.position);
            live.or_else(|| self.oneshots.get(&id).map(|s| s.position))
        };
        self.occlusion.routes.live(self.occlusion.listener, at)
    }

    fn cast_at(&self, entity: Option<u32>, at: Vec3) -> Muffle {
        let Some(occluder) = self.occlusion.occluder.as_ref() else {
            return Muffle::default();
        };
        let OcclusionSettings {
            layer_mask,
            loss_per_metre,
            ..
        } = self.occlusion.settings;
        cast(self.occlusion.listener, at, loss_per_metre, |from, to| {
            occluder(from, to, entity, layer_mask)
        })
    }

    pub fn occlude(
        &mut self,
        listener: Vec3,
        dt: f32,
        lookup: impl Fn(u32) -> Option<(AudioSourceComponent, Vec3)>,
    ) {
        self.occlusion.listener = listener;
        let candidates = self.candidates(lookup);
        let mode = self.propagation();
        self.recast(&candidates, mode);
        let occlusion = &mut self.occlusion;
        for v in occlusion.voices.values_mut() {
            v.step(dt);
        }
        let strength = occlusion.settings.strength;
        let voices = &occlusion.voices;
        let heard = heard(&self.entity_voices, &self.oneshots);
        let muffled = heard.filter_map(|(id, entity, source, at)| {
            let v = voices
                .get(&id)
                .filter(|v| v.value.blocked.max(v.target.blocked) > 0.0)?;
            Some((
                id,
                muffled(source, entity, at, listener, v.value.scaled(strength)),
            ))
        });
        let muffled = match occlusion.routes.is_idle(mode == Propagation::Paths) {
            true => BTreeMap::new(),
            false => muffled.collect(),
        };
        occlusion
            .routes
            .tick(listener, dt, &muffled, mode == Propagation::Paths);
    }

    fn recast(&mut self, candidates: &[Candidate], mode: Propagation) {
        let off = self.occlusion.settings.strength <= 0.0;
        let voices = &mut self.occlusion.voices;
        voices.retain(|id, _| candidates.binary_search_by_key(id, |c| c.0).is_ok());
        for c in candidates.iter().filter(|c| off || !c.3) {
            voices.insert(c.0, VoiceOcclusion::default());
        }
        let deaf = mode == Propagation::Off;
        if deaf {
            voices
                .values_mut()
                .for_each(|v| v.target = Muffle::default());
        }
        let picks = if off || deaf {
            Vec::new()
        } else {
            self.picks(candidates)
        };
        let casts: Vec<_> = picks
            .iter()
            .map(|&(id, entity, at)| (id, self.cast_at(entity, at)))
            .collect();
        let occlusion = &mut self.occlusion;
        for (id, value) in casts {
            match occlusion.voices.get_mut(&id) {
                Some(v) => {
                    v.target = value;
                    occlusion.cursor = Some(id);
                }
                None => {
                    occlusion.voices.insert(id, VoiceOcclusion::at(value));
                }
            }
        }
    }

    fn candidates(
        &mut self,
        lookup: impl Fn(u32) -> Option<(AudioSourceComponent, Vec3)>,
    ) -> Vec<Candidate> {
        for (&id, live) in self.entity_voices.iter_mut() {
            if let Some((source, position)) = lookup(id) {
                live.source = source;
                live.position = position;
            }
        }
        let entities = self
            .entity_voices
            .iter()
            .map(|(&id, live)| (live.voice, Some(id), live.position, eligible(&live.source)));
        let shots =
            (self.oneshots.iter()).map(|(&v, s)| (v, None, s.position, eligible(&s.source)));
        let mut all: Vec<Candidate> = entities.chain(shots).collect();
        all.sort_by_key(|c| c.0);
        all
    }

    /// This tick's casts: eligible voices never cast yet, then the round-robin
    /// resuming after the cursor, up to the budget.
    fn picks(&self, candidates: &[Candidate]) -> Vec<(VoiceId, Option<u32>, Vec3)> {
        let occ = &self.occlusion;
        let (fresh, known): (Vec<&Candidate>, Vec<&Candidate>) = candidates
            .iter()
            .filter(|c| c.3)
            .partition(|c| !occ.voices.contains_key(&c.0));
        let start = known
            .iter()
            .position(|c| Some(c.0) > occ.cursor)
            .unwrap_or(0);
        let rotation = known.iter().cycle().skip(start).take(known.len());
        fresh
            .iter()
            .chain(rotation)
            .take(occ.settings.voices_per_tick as usize)
            .map(|c| (c.0, c.1, c.2))
            .collect()
    }
}
