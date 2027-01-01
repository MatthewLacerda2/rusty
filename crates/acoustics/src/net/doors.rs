use glam::{Mat4, Vec3};

use super::{Net, Node};

/// A door's box where it stands: `center` and `size` under `placement`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DoorBox {
    pub center: Vec3,
    pub size: Vec3,
    pub placement: Mat4,
}

/// A link of a zone, by its seats.
#[derive(Clone, Copy)]
pub(super) struct Crossed {
    pub stamp: u32,
    zone: u32,
    seats: [u32; 2],
}

pub(super) struct Door {
    of: DoorBox,
    /// To the unit cube about the origin; `None` for a box with no volume.
    into: Option<Mat4>,
    bounds: [Vec3; 2],
    open: bool,
    pub crossed: Vec<Crossed>,
    judged: bool,
}

impl Door {
    fn new(of: DoorBox) -> Self {
        let cube = of.placement * Mat4::from_translation(of.center) * Mat4::from_scale(of.size);
        let solid = cube.is_finite() && cube.determinant().abs() > 1.0e-9;
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for k in 0..8 {
            let side = |bit: i32| if k & bit == 0 { -0.5 } else { 0.5 };
            let corner = cube.transform_point3(Vec3::new(side(1), side(2), side(4)));
            (lo, hi) = (lo.min(corner), hi.max(corner));
        }
        Self {
            of,
            into: solid.then(|| cube.inverse()),
            bounds: [lo, hi],
            open: true,
            crossed: Vec::new(),
            judged: false,
        }
    }

    fn touches(&self, lo: Vec3, hi: Vec3) -> bool {
        lo.cmple(self.bounds[1]).all() && hi.cmpge(self.bounds[0]).all()
    }

    fn crosses(&self, a: Vec3, b: Vec3) -> bool {
        let Some(into) = self.into.filter(|_| self.touches(a.min(b), a.max(b))) else {
            return false;
        };
        let (a, b) = (into.transform_point3(a), into.transform_point3(b));
        let (mut from, mut to) = (0.0_f32, 1.0_f32);
        for axis in 0..3 {
            let (start, way) = (a[axis], b[axis] - a[axis]);
            if way.abs() < 1.0e-9 {
                if start.abs() > 0.5 {
                    return false;
                }
                continue;
            }
            let (s, e) = ((-0.5 - start) / way, (0.5 - start) / way);
            (from, to) = (from.max(s.min(e)), to.min(s.max(e)));
        }
        from <= to
    }
}

impl Net {
    /// A door stays where `of` first put it; only its own box's centre and size are followed.
    pub fn set_door(
        &mut self,
        id: u32,
        open: bool,
        center: Vec3,
        size: Vec3,
        of: impl FnOnce() -> Mat4,
    ) {
        let held = self.doors.get(&id).map(|d| d.of);
        let same = held.is_some_and(|d| d.center == center && d.size == size);
        if !same {
            self.remove_door(id);
            let placement = held.map_or_else(of, |d| d.placement);
            let mut door = Door::new(DoorBox {
                center,
                size,
                placement,
            });
            for piece in &self.pieces {
                door.hang(piece);
            }
            self.doors.insert(id, door);
        }
        self.swing(id, open);
    }

    pub fn keep_doors(&mut self, keep: impl Fn(u32) -> bool) {
        let gone: Vec<u32> = self.doors.keys().copied().filter(|&id| !keep(id)).collect();
        gone.into_iter().for_each(|id| self.remove_door(id));
    }

    /// Every door is then taken where it stands next.
    pub fn forget_doors(&mut self) {
        self.keep_doors(|_| false);
    }

    /// The doors no link crosses, each told once, when the scenes are joined.
    pub fn idle_doors(&mut self) -> Vec<u32> {
        if self.pieces.is_empty() || !self.queue.is_done() || self.doors.values().all(|d| d.judged)
        {
            return Vec::new();
        }
        let over = |d: &Door| !d.crossed.is_empty() || self.joined().any(|(a, b)| d.crosses(a, b));
        let unjudged = self.doors.iter().filter(|(_, d)| !d.judged);
        let idle = unjudged
            .filter(|(_, d)| !over(d))
            .map(|(&id, _)| id)
            .collect();
        self.doors.values_mut().for_each(|d| d.judged = true);
        idle
    }

    /// Whether a shut door stands between two places.
    pub fn is_shut_between(&self, a: Vec3, b: Vec3) -> bool {
        self.doors.values().any(|d| !d.open && d.crosses(a, b))
    }

    pub(super) fn hang_doors(&mut self, stamp: u32) {
        let Some(slot) = self.slot(stamp) else {
            return;
        };
        for door in self.doors.values_mut() {
            let first = door.crossed.len();
            door.hang(&self.pieces[slot]);
            for c in door.crossed[first..].iter().filter(|_| !door.open) {
                let [a, b] = c.seats;
                self.pieces[slot].zones[c.zone as usize].set(a, b, false);
            }
        }
    }

    fn remove_door(&mut self, id: u32) {
        self.swing(id, true);
        self.doors.remove(&id);
    }

    fn swing(&mut self, id: u32, open: bool) {
        let Some(door) = self.doors.get_mut(&id).filter(|d| d.open != open) else {
            return;
        };
        door.open = open;
        let crossed = std::mem::take(&mut door.crossed);
        self.clock += 1;
        for c in &crossed {
            let Some(slot) = self.slot(c.stamp) else {
                continue;
            };
            let [a, b] = c.seats.map(|s| {
                let piece = &self.pieces[slot];
                piece.at[piece.zones[c.zone as usize].nodes[s as usize] as usize]
            });
            // Another door may stand in the same way.
            let free = open && !self.is_shut_between(a, b);
            let zone = &mut self.pieces[slot].zones[c.zone as usize];
            zone.stirred = self.clock;
            zone.set(c.seats[0], c.seats[1], free);
        }
        if let Some(door) = self.doors.get_mut(&id) {
            door.crossed = crossed;
        }
        self.swing_joins();
    }

    fn joined(&self) -> impl Iterator<Item = (Vec3, Vec3)> + '_ {
        let pairs = (self.joins.iter()).flat_map(|(&a, js)| js.iter().map(move |j| (a, j.to)));
        pairs.filter_map(|(a, b)| Some((self.at(a)?, self.at(b)?)))
    }

    fn swing_joins(&mut self) {
        let mut joins = std::mem::take(&mut self.joins);
        let mut turned: Vec<Node> = Vec::new();
        for (&from, joins) in &mut joins {
            for join in joins {
                let ends = self.at(from).zip(self.at(join.to));
                let shut = ends.is_some_and(|(a, b)| self.is_shut_between(a, b));
                if shut != join.shut {
                    join.shut = shut;
                    turned.push(from);
                }
            }
        }
        self.joins = joins;
        turned.into_iter().for_each(|node| self.stir(node));
    }
}

impl Door {
    fn hang(&mut self, piece: &super::Piece) {
        for (zone, from) in (0..).zip(&piece.paths.zones) {
            if !self.touches(from.min, from.max) {
                continue;
            }
            for link in &from.links {
                let seats = link.points;
                let [a, b] = seats.map(|s| from.points.get(s as usize).map(|p| p.at));
                if a.zip(b).is_some_and(|(a, b)| self.crosses(a, b)) {
                    let stamp = piece.stamp;
                    self.crossed.push(Crossed { stamp, zone, seats });
                }
            }
        }
    }
}
