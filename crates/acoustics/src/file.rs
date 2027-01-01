//! stored-format: the `<scene>.soundpaths` file
//!
//! Little-endian, read whole. Each zone is a block of its own, after its length.

use glam::Vec3;

use crate::{BakedFrom, Echo, Face, Gate, Input, Opening, Point, Settings, SoundPaths, Zone};

const MAGIC: &[u8; 4] = b"RSND";
const VERSION: u32 = 3;
const NONE: u32 = u32::MAX;
const OPEN: u32 = 1;
const BY_HAND: u32 = 2;

pub fn encode(paths: &SoundPaths) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    put(&mut out, VERSION);
    let from = &paths.from;
    let floats = [from.settings.min_opening, from.settings.min_zone, from.cell];
    floats.iter().for_each(|&f| put_f32(&mut out, f));
    put(&mut out, from.floor);
    for inputs in [&from.colliders, &from.hand_zones] {
        put(&mut out, inputs.len() as u32);
        for i in inputs {
            put(&mut out, i.shape);
            put(&mut out, i.pose);
            put(&mut out, i.surface);
        }
    }
    put(&mut out, paths.openings.len() as u32);
    for o in &paths.openings {
        o.zones.iter().for_each(|&z| put(&mut out, z));
        put_f32(&mut out, o.width);
        put(&mut out, o.faces.len() as u32);
        for f in &o.faces {
            [f.min, f.max, f.way]
                .iter()
                .for_each(|&v| put_vec(&mut out, v));
        }
        put(&mut out, o.spots.len() as u32);
        o.spots.iter().for_each(|&s| put_vec(&mut out, s));
    }
    put(&mut out, paths.zones.len() as u32);
    for zone in &paths.zones {
        let block = zone_block(zone);
        put(&mut out, block.len() as u32);
        out.extend(block);
    }
    out
}

fn zone_block(zone: &Zone) -> Vec<u8> {
    let mut out = Vec::new();
    put_vec(&mut out, zone.min);
    put_vec(&mut out, zone.max);
    put_f32(&mut out, zone.volume);
    let flag = |on: bool, bit: u32| if on { bit } else { 0 };
    put(
        &mut out,
        flag(zone.open, OPEN) | flag(zone.by_hand, BY_HAND),
    );
    put_f32(&mut out, zone.echo.length);
    put_f32(&mut out, zone.echo.absorption);
    put(&mut out, zone.points.len() as u32);
    for p in &zone.points {
        put_vec(&mut out, p.at);
        put(&mut out, p.gate.map_or(NONE, |g| g.opening));
        put(&mut out, p.gate.map_or(0, |g| g.spot));
    }
    put(&mut out, zone.links.len() as u32);
    for link in &zone.links {
        link.points.iter().for_each(|&p| put(&mut out, p));
    }
    out
}

pub fn decode(bytes: &[u8]) -> Result<SoundPaths, String> {
    let mut r = Reader(bytes);
    if r.take(4)? != MAGIC {
        return Err("not a sound paths file".into());
    }
    let version = r.u32()?;
    if version != VERSION {
        return Err(format!(
            "sound paths version {version}, this build reads {VERSION}"
        ));
    }
    let settings = Settings {
        min_opening: r.size()?,
        min_zone: r.size()?,
    };
    let from = BakedFrom {
        settings,
        cell: r.size()?,
        floor: r.u32()?,
        colliders: r.list(12, input)?,
        hand_zones: r.list(12, input)?,
    };
    let openings = r.list(56, opening)?;
    let zones = r.list(4, |r| {
        let len = r.u32()? as usize;
        let mut block = Reader(r.take(len)?);
        let zone = zone(&mut block, &openings)?;
        block.end()?;
        Ok(zone)
    })?;
    r.end()?;
    let there = |o: &Opening| o.zones[0] < o.zones[1] && (o.zones[1] as usize) < zones.len();
    if !openings.iter().all(there) {
        return Err("an opening between zones the file has not".into());
    }
    Ok(SoundPaths {
        from,
        zones,
        openings,
    })
}

fn input(r: &mut Reader) -> Result<Input, String> {
    Ok(Input {
        shape: r.u32()?,
        pose: r.u32()?,
        surface: r.u32()?,
    })
}

fn opening(r: &mut Reader) -> Result<Opening, String> {
    let zones = [r.u32()?, r.u32()?];
    let width = r.size()?;
    let faces = r.list(36, face)?;
    if faces.is_empty() {
        return Err("an opening with no face".into());
    }
    Ok(Opening {
        zones,
        width,
        faces,
        spots: r.list(12, Reader::vec)?,
    })
}

fn face(r: &mut Reader) -> Result<Face, String> {
    let (min, max, way) = (r.vec()?, r.vec()?, r.vec()?);
    if !min.cmple(max).all() {
        return Err("an opening's box inside out".into());
    }
    Ok(Face { min, max, way })
}

fn zone(r: &mut Reader, openings: &[Opening]) -> Result<Zone, String> {
    let (min, max, volume) = (r.vec()?, r.vec()?, r.size()?);
    let flags = r.u32()?;
    if flags & !(OPEN | BY_HAND) != 0 {
        return Err(format!("zone flags {flags:#x}"));
    }
    let echo = Echo {
        length: r.size()?,
        absorption: r.size()?,
    };
    if echo.absorption > 1.0 {
        return Err("a zone that absorbs more than all".into());
    }
    let points = r.list(20, |r| {
        let (at, opening, spot) = (r.vec()?, r.u32()?, r.u32()?);
        let gate = (opening != NONE).then_some(Gate { opening, spot });
        let spots = |g: Gate| {
            openings
                .get(g.opening as usize)
                .map_or(0, |o| o.spots.len())
        };
        if gate.is_some_and(|g| g.spot as usize >= spots(g)) {
            return Err("a point in an opening the file has not".into());
        }
        Ok(Point { at, gate })
    })?;
    let mut zone = Zone {
        min,
        max,
        volume,
        open: flags & OPEN != 0,
        by_hand: flags & BY_HAND != 0,
        echo,
        points,
        links: Vec::new(),
    };
    let links = r.list(8, |r| {
        let link = zone.link(r.u32()?, r.u32()?);
        link.ok_or_else(|| "a link between points the zone has not".to_string())
    })?;
    zone.links = links;
    Ok(zone)
}

fn put(out: &mut Vec<u8>, v: u32) {
    out.extend(v.to_le_bytes());
}

fn put_f32(out: &mut Vec<u8>, v: f32) {
    out.extend(v.to_le_bytes());
}

fn put_vec(out: &mut Vec<u8>, v: Vec3) {
    v.to_array().iter().for_each(|&f| put_f32(out, f));
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.0.len() < n {
            return Err("truncated".into());
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }

    fn word(&mut self) -> Result<[u8; 4], String> {
        let mut out = [0; 4];
        out.copy_from_slice(self.take(4)?);
        Ok(out)
    }

    fn u32(&mut self) -> Result<u32, String> {
        self.word().map(u32::from_le_bytes)
    }

    fn f32(&mut self) -> Result<f32, String> {
        let v = self.word().map(f32::from_le_bytes)?;
        match v.is_finite() {
            true => Ok(v),
            false => Err("a number out of range".into()),
        }
    }

    fn size(&mut self) -> Result<f32, String> {
        let v = self.f32()?;
        match v >= 0.0 {
            true => Ok(v),
            false => Err("a size under zero".into()),
        }
    }

    fn vec(&mut self) -> Result<Vec3, String> {
        Ok(Vec3::new(self.f32()?, self.f32()?, self.f32()?))
    }

    /// `least`: the bytes an entry takes at least, so a bad count reserves nothing.
    fn list<T>(
        &mut self,
        least: usize,
        mut one: impl FnMut(&mut Self) -> Result<T, String>,
    ) -> Result<Vec<T>, String> {
        let count = self.u32()? as usize;
        if count > self.0.len() / least {
            return Err("truncated".into());
        }
        (0..count).map(|_| one(self)).collect()
    }

    fn end(&self) -> Result<(), String> {
        match self.0.is_empty() {
            true => Ok(()),
            false => Err("trailing bytes".into()),
        }
    }
}

#[cfg(test)]
#[path = "file_tests.rs"]
mod tests;
