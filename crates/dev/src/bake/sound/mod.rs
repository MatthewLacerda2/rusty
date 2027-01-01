//! `Audio.BakePaths()`: a level's open air as zones, joined at their openings, with points in
//! them and which see each other.

mod cover;
mod echo;
mod gather;
mod heard;
mod links;
mod mouths;
mod run;

use std::sync::Mutex;

pub use gather::SoundInput;
pub use run::{bake_sound_paths, last_asked, rebake, stale, SoundBakeJob, SoundReport};

use echo::{Room, Surfaces};
use mouths::Spot;
use rusty_acoustics::{Echo, Gate, Opening, Point, SoundPaths, Zone};
use rusty_lighting::placement::spaces::{Cut, Space, Spaces, CELL};

/// What was found, for the report and the console.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Found {
    /// Whether a navmesh told where one can stand.
    pub walked: bool,
    /// Zones no opening leads to.
    pub sealed: usize,
}

impl SoundInput {
    /// `None` with no static collider.
    pub fn bake(self) -> Option<(SoundPaths, Found)> {
        let settings = self.from.settings;
        let cut = Cut {
            least_opening: settings.min_opening,
            least_space: settings.min_zone,
            by_hand: &self.by_hand,
            ..Cut::of(CELL)
        };
        let spaces = Spaces::cut(&self.solids, &cut)?;
        let least = settings.min_opening;
        let heard = heard::heard(&spaces, self.floor.as_ref(), least);
        let mut number = vec![None; heard.kept.len()];
        let kept: Vec<usize> = (0..number.len()).filter(|&s| heard.kept[s]).collect();
        (kept.iter().enumerate()).for_each(|(k, &s)| number[s] = Some(k as u32));
        let (openings, gates) = join(&spaces, &number, (kept.len(), least));
        let work = kept.iter().zip(&gates).map(|(&s, gates)| {
            let cells = &heard.cells[s][..];
            (s, cells, &gates[..])
        });
        let surfaces = Surfaces::of(&self.solids, self.absorbs);
        let starts = echo::starts(&spaces);
        let mut zones = each(work.collect(), |(space, cells, gates)| {
            let room = Room {
                spaces: &spaces,
                space,
                zones: &number,
            };
            Zone {
                echo: room.echo(&surfaces, &starts[space]),
                ..zone(&spaces, &spaces.spaces[space], cells, gates)
            }
        });
        for p in zones.iter_mut().flat_map(|z| &mut z.points) {
            if let Some(g) = p.gate {
                p.at = openings[g.opening as usize].spots[g.spot as usize];
            }
        }
        zones.iter_mut().for_each(measure);
        let sealed = gates.iter().filter(|g| g.is_empty()).count();
        let mut from = self.from;
        from.cell = spaces.cell();
        let paths = SoundPaths {
            from,
            zones,
            openings,
        };
        let walked = heard.reached;
        Some((paths, Found { walked, sealed }))
    }
}

/// Per zone, the cells of its points in openings.
type Gates = Vec<Vec<(usize, Gate)>>;

/// The openings between kept spaces, by the zones' numbers.
fn join(
    spaces: &Spaces,
    number: &[Option<u32>],
    (zones, least): (usize, f32),
) -> (Vec<Opening>, Gates) {
    let mut openings = Vec::new();
    let mut gates: Gates = vec![Vec::new(); zones];
    for (o, opening) in spaces.openings.iter().enumerate() {
        let [Some(a), Some(b)] = opening.spaces.map(|s| number[s]) else {
            continue;
        };
        if !mouths::is_wide(spaces, o, least) {
            continue;
        }
        let spots: Vec<Spot> = mouths::spots(spaces, o);
        for (spot, cells) in spots.iter().enumerate() {
            let gate = Gate {
                opening: openings.len() as u32,
                spot: spot as u32,
            };
            gates[a as usize].push((cells[0], gate));
            gates[b as usize].push((cells[1], gate));
        }
        let ([min, max], way) = mouths::extent(spaces, o);
        openings.push(Opening {
            zones: [a, b],
            width: opening.width,
            min,
            max,
            way,
            spots: (spots.iter().map(|s| mouths::between(spaces, s))).collect(),
        });
    }
    (openings, gates)
}

fn zone(spaces: &Spaces, space: &Space, cells: &[u32], gates: &[(usize, Gate)]) -> Zone {
    let mut points: Vec<usize> = gates.iter().map(|g| g.0).collect();
    cover::cover(spaces, cells, &mut points);
    if points.is_empty() {
        // Too thin for a head anywhere.
        points.extend(spaces.cell_at(space.widest));
    }
    let links = links::links(spaces, &mut points);
    let point = |(k, &cell): (usize, &usize)| Point {
        at: spaces.centre(cell),
        gate: gates.get(k).map(|g| g.1),
    };
    let mut zone = Zone {
        min: space.min,
        max: space.max,
        volume: space.volume,
        open: space.open,
        by_hand: space.by_hand.is_some(),
        echo: Echo::default(),
        points: points.iter().enumerate().map(point).collect(),
        links: Vec::new(),
    };
    let links = links.iter().filter_map(|&[a, b]| zone.link(a, b));
    zone.links = links.collect();
    zone
}

/// Once each point in an opening stands in its middle.
fn measure(zone: &mut Zone) {
    let links = (zone.links.iter()).filter_map(|l| zone.link(l.points[0], l.points[1]));
    zone.links = links.collect();
}

/// On every core, in the order given.
fn each<T: Send, R: Send>(work: Vec<T>, f: impl Fn(T) -> R + Sync) -> Vec<R> {
    let out: Mutex<Vec<(usize, R)>> = Mutex::new(Vec::with_capacity(work.len()));
    let work = Mutex::new(work.into_iter().enumerate());
    let next = || work.lock().unwrap_or_else(|e| e.into_inner()).next();
    std::thread::scope(|s| {
        for _ in 0..super::report::threads() {
            s.spawn(|| {
                while let Some((k, item)) = next() {
                    let made = f(item);
                    out.lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push((k, made));
                }
            });
        }
    });
    let mut out = out.into_inner().unwrap_or_else(|e| e.into_inner());
    out.sort_by_key(|o| o.0);
    out.into_iter().map(|o| o.1).collect()
}

#[cfg(test)]
mod tests;
