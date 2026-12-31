//! The atlas's size: what the lamps want, up to what the card can spare.

mod size;
mod slots;
mod textures;
mod want;

pub(crate) use size::{cell_bytes, AtlasSize};
pub(super) use textures::depth_textures;
pub(crate) use want::Want;

use std::time::{Duration, Instant};

use rusty_core::settings::quality::LampAtlas;

pub(super) const GROW: Duration = Duration::from_millis(500);
pub(super) const SHRINK: Duration = Duration::from_secs(5);
pub(super) const LONGEST: Duration = Duration::from_secs(80);

#[derive(Clone, Copy, Debug)]
pub(crate) struct Ask {
    pub wish: LampAtlas,
    /// The player's frames alone have one.
    pub want: Option<Want>,
    /// Bytes; `None` where the card cannot say.
    pub spare: Option<u64>,
    pub unmade: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Change {
    Anew(AtlasSize),
    /// Tiles that fit stay.
    Refit(AtlasSize),
}

#[derive(Clone, Copy, Debug)]
struct Turn {
    grows: bool,
    since: Instant,
    /// The nearest the present size since.
    to: AtlasSize,
}

#[derive(Debug)]
pub(crate) struct AtlasFit {
    size: AtlasSize,
    wish: LampAtlas,
    /// The next want is met at once.
    fresh: bool,
    turn: Option<Turn>,
    /// What shrinking waits, and growing back after a shortage. It doubles when the atlas grows
    /// after it shrank, so the two soon stop taking turns.
    patience: Duration,
    shrank: bool,
    short: bool,
    held_back: Option<AtlasSize>,
}

impl Default for AtlasFit {
    fn default() -> Self {
        Self {
            size: AtlasSize::UNSAID,
            wish: LampAtlas::Auto,
            fresh: true,
            turn: None,
            patience: SHRINK,
            shrank: false,
            short: false,
            held_back: None,
        }
    }
}

impl AtlasFit {
    pub(crate) fn size(&self) -> AtlasSize {
        self.size
    }

    /// The size where the card cannot say.
    pub(crate) fn fixed(wish: LampAtlas, spare: Option<u64>) -> Option<AtlasSize> {
        match (wish, spare) {
            (LampAtlas::Side(side), None) => Some(AtlasSize::of_side(side)),
            (LampAtlas::Auto, None) => Some(AtlasSize::UNSAID),
            (_, Some(_)) => None,
        }
    }

    pub(crate) fn begin(&mut self) {
        self.fresh = true;
    }

    pub(crate) fn growing(&self) -> bool {
        self.turn.is_some_and(|turn| turn.grows) && !self.short
    }

    /// `in_view` holds every lamp in view's tiles: only a shortage goes below.
    pub(crate) fn decide(&mut self, now: Instant, ask: &Ask, in_view: AtlasSize) -> Option<Change> {
        let was = self.size;
        self.fresh |= ask.unmade || std::mem::replace(&mut self.wish, ask.wish) != ask.wish;
        let limit = ask.spare.map_or(AtlasSize::MOST, AtlasSize::within);
        let [least, most] = match (Self::fixed(ask.wish, ask.spare), ask.wish, ask.want) {
            (Some(size), ..) => [size; 2],
            (None, LampAtlas::Side(side), _) => [AtlasSize::of_side(side); 2],
            (None, LampAtlas::Auto, Some(want)) => [want.now, want.kept].map(AtlasSize::holding),
            (None, LampAtlas::Auto, None) => return None,
        };
        let (least, most) = (least.min(limit), most.min(limit));
        if self.fresh {
            *self = Self {
                size: least,
                wish: ask.wish,
                fresh: false,
                ..Self::default()
            };
            return (least != was).then_some(Change::Anew(least));
        }
        if was > limit {
            (self.size, self.turn) = (limit, None);
            (self.shrank, self.short) = (true, true);
        } else if least > was {
            self.grow(now, least);
        } else if most < was {
            self.shrink(now, most, in_view);
        } else {
            self.turn = None;
        }
        (self.size != was).then_some(Change::Refit(self.size))
    }

    /// The size `in_view` just kept it from; idle tiles past it go.
    pub(crate) fn held_back(&mut self) -> Option<AtlasSize> {
        self.held_back.take()
    }

    fn grow(&mut self, now: Instant, to: AtlasSize) {
        let turn = self.turning(now, true, to);
        let wait = if self.short { self.patience } else { GROW };
        if now.saturating_duration_since(turn.since) < wait {
            return;
        }
        if self.shrank {
            self.patience = (self.patience * 2).min(LONGEST);
        }
        (self.size, self.turn) = (turn.to, None);
        (self.shrank, self.short) = (false, false);
    }

    fn shrink(&mut self, now: Instant, to: AtlasSize, in_view: AtlasSize) {
        let turn = self.turning(now, false, to);
        if now.saturating_duration_since(turn.since) < self.patience {
            return;
        }
        let to = turn.to.max(in_view);
        if to < self.size {
            (self.size, self.turn, self.shrank) = (to, None, true);
        } else {
            self.turn = Some(Turn { since: now, ..turn });
            self.held_back = Some(turn.to);
        }
    }

    fn turning(&mut self, now: Instant, grows: bool, to: AtlasSize) -> Turn {
        let turn = match self.turn.filter(|turn| turn.grows == grows) {
            Some(turn) if grows => Turn {
                to: turn.to.min(to),
                ..turn
            },
            Some(turn) => Turn {
                to: turn.to.max(to),
                ..turn
            },
            None => Turn {
                grows,
                since: now,
                to,
            },
        };
        self.turn = Some(turn);
        turn
    }
}

#[cfg(test)]
mod slots_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod time_tests;
