//! Recast's `rcSimplifyContour`: only walls are refined, so both sides of any other edge keep the
//! same corners.

use super::contour::RawVert;

/// `nei` is the code of the edge leaving it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SVert {
    pub x: i32,
    pub z: i32,
    pub y: f32,
    pub nei: u32,
}

pub(super) fn simplify(raw: &[RawVert], max_error: f32) -> Vec<SVert> {
    let n = raw.len();
    if n < 3 {
        return Vec::new();
    }
    let mut keep: Vec<usize> = Vec::new();
    if raw.iter().any(|v| v.nei != 0) {
        keep.extend((0..n).filter(|&i| raw[i].nei != raw[(i + 1) % n].nei));
    }
    if keep.is_empty() {
        let key = |i: &usize| (raw[*i].x, raw[*i].z);
        let lo = (0..n).min_by_key(key).unwrap_or(0);
        let hi = (0..n).max_by_key(key).unwrap_or(0);
        keep = vec![lo.min(hi), lo.max(hi)];
    }
    let limit = max_error * max_error;
    let mut i = 0;
    while i < keep.len() {
        let (a, b) = (keep[i], keep[(i + 1) % keep.len()]);
        if raw[(a + 1) % n].nei == 0 {
            if let Some((far, d)) = farthest(raw, a, b) {
                if d > limit {
                    keep.insert(i + 1, far);
                    continue;
                }
            }
        }
        i += 1;
    }
    // A region thinner than the error still keeps an area.
    if keep.len() == 2 {
        let walls = [(keep[0], keep[1]), (keep[1], keep[0])];
        let far = walls
            .iter()
            .enumerate()
            .filter(|(_, (a, _))| raw[(a + 1) % n].nei == 0)
            .filter_map(|(at, &(a, b))| farthest(raw, a, b).map(|(f, d)| (d, at, f)))
            .max_by(|x, y| x.0.total_cmp(&y.0));
        if let Some((_, at, f)) = far {
            keep.insert(at + 1, f);
        }
    }
    corners(raw, &keep)
}

/// The kept corners, each with the edge leaving it, joined where two fall on one cell.
fn corners(raw: &[RawVert], keep: &[usize]) -> Vec<SVert> {
    let n = raw.len();
    let mut out: Vec<SVert> = keep
        .iter()
        .map(|&k| {
            let v = raw[k];
            let nei = raw[(k + 1) % n].nei;
            SVert {
                x: v.x,
                z: v.z,
                y: v.y,
                nei,
            }
        })
        .collect();
    out.dedup_by(|b, a| (a.x, a.z) == (b.x, b.z));
    while out.len() > 1 && (out[0].x, out[0].z) == (out[out.len() - 1].x, out[out.len() - 1].z) {
        out.pop();
    }
    if out.len() < 3 {
        out.clear();
    }
    out
}

/// Walked in one direction whichever way round the outline goes (Recast's consistent order).
fn farthest(raw: &[RawVert], a: usize, b: usize) -> Option<(usize, f32)> {
    let n = raw.len();
    let (pa, pb) = (raw[a], raw[b]);
    let forward = (pb.x, pb.z) > (pa.x, pa.z);
    let (mut ci, step, end, s0, s1) = match forward {
        true => ((a + 1) % n, 1, b, pa, pb),
        false => ((b + n - 1) % n, n - 1, a, pb, pa),
    };
    let mut best: Option<(usize, f32)> = None;
    while ci != end {
        let d = dist_pt_seg2(raw[ci], s0, s1);
        if best.is_none_or(|(_, bd)| d > bd) {
            best = Some((ci, d));
        }
        ci = (ci + step) % n;
    }
    best
}

fn dist_pt_seg2(p: RawVert, a: RawVert, b: RawVert) -> f32 {
    let (px, pz) = ((p.x - a.x) as f32, (p.z - a.z) as f32);
    let (dx, dz) = ((b.x - a.x) as f32, (b.z - a.z) as f32);
    let len = dx * dx + dz * dz;
    let t = match len > 0.0 {
        true => ((px * dx + pz * dz) / len).clamp(0.0, 1.0),
        false => 0.0,
    };
    let (ex, ez) = (px - t * dx, pz - t * dz);
    ex * ex + ez * ez
}
