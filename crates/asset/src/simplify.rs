//! `meshopt`'s topology-keeping simplifier, for one connected mesh: given many small ones it
//! turns each box into a spike.

use meshopt::{SimplifyOptions, VertexDataAdapter};

/// `indices` with edges collapsed down to `triangles`, or to as few more as keep the bounds
/// exactly as they were. What it cannot read (a loose index, a value that is not
/// finite) comes back unchanged.
pub fn simplify(positions: &[[f32; 3]], indices: &[u32], triangles: usize) -> Vec<u32> {
    let readable = indices.len().is_multiple_of(3)
        && indices.iter().all(|&i| (i as usize) < positions.len())
        && positions.iter().flatten().all(|c| c.is_finite());
    if !readable || indices.len() / 3 <= triangles {
        return indices.to_vec();
    }
    let Ok(vertices) = VertexDataAdapter::new(bytemuck::cast_slice(positions), 12, 0) else {
        return indices.to_vec();
    };
    let (low, high) = bounds(positions, indices);
    let mut locked = vec![false; positions.len()];
    for v in outermost(positions, indices) {
        locked[v as usize] = true;
    }
    // The mesh is often one part of a larger one, whose vertices it shares the buffer with.
    let options = SimplifyOptions::Sparse;
    let mut count = triangles;
    while count < indices.len() / 3 {
        let target = count * 3;
        let out = meshopt::simplify_with_locks(
            indices,
            &vertices,
            &locked,
            target,
            f32::MAX,
            options,
            None,
        );
        // A locked vertex stays put, but all its triangles may still go.
        if !out.is_empty() && bounds(positions, &out) == (low, high) {
            return out;
        }
        count = count.max(1) * 2;
    }
    indices.to_vec()
}

fn bounds(positions: &[[f32; 3]], indices: &[u32]) -> ([f32; 3], [f32; 3]) {
    let empty = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    indices.iter().fold(empty, |(low, high), &i| {
        let p = positions[i as usize];
        (
            std::array::from_fn(|k| low[k].min(p[k])),
            std::array::from_fn(|k| high[k].max(p[k])),
        )
    })
}

/// The lowest and the highest vertex on each axis.
fn outermost(positions: &[[f32; 3]], indices: &[u32]) -> impl Iterator<Item = u32> {
    let mut out = [indices[0]; 6];
    for &i in indices {
        let at = |v: u32, axis: usize| positions[v as usize][axis];
        for axis in 0..3 {
            if at(i, axis) < at(out[axis], axis) {
                out[axis] = i;
            }
            if at(i, axis) > at(out[axis + 3], axis) {
                out[axis + 3] = i;
            }
        }
    }
    out.into_iter()
}

#[cfg(test)]
#[path = "simplify_tests.rs"]
mod tests;
