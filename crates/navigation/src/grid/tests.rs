use super::*;

#[test]
fn flat_is_one_open_span_per_cell() {
    let g = SpanGrid::flat(0.0, 10.0, 0.0, 10.0, 1.0);
    assert_eq!((g.width, g.height), (11, 11));
    assert_eq!(g.spans.len(), 121);
    assert_eq!(g.span_count(), 121);
    assert!(g
        .spans
        .iter()
        .all(|s| s.y == 0.0 && s.ceiling.is_infinite()));
    assert_eq!(g.spans_at(3, 2).len(), 1);
    assert!(g.spans_at(-1, 0).is_empty(), "out of bounds holds nothing");
}

#[test]
fn new_is_polygons_over_a_flat_floor() {
    let g = NavigationGraph::new(0.0, 10.0, 0.0, 10.0, 1.0);
    assert_eq!(g.tile_count(), 1);
    assert!(g.polygon_count() > 0);
    assert!(g.poly_under(Vec3::new(5.0, 0.0, 5.0)).is_some());
    assert!(g.mesh_bytes() > 0, "the polygons are counted");
}

#[test]
fn span_world_carries_the_floor_height() {
    let mut g = SpanGrid::flat(0.0, 10.0, 0.0, 10.0, 1.0);
    let r = g.span_range(4, 5);
    g.spans[r.start].y = 2.5;
    let s = SpanRef {
        gx: 4,
        gz: 5,
        index: r.start as u32,
    };
    assert_eq!(g.span_world(s), Vec3::new(4.0, 2.5, 5.0));
}

#[test]
fn world_to_grid_rounds_to_nearest_cell() {
    let g = NavigationGraph::new(0.0, 10.0, 0.0, 10.0, 1.0);
    assert_eq!(g.world_to_grid(Vec3::new(3.0, 0.0, 5.0)), (3, 5));
    assert_eq!(g.world_to_grid(Vec3::new(3.6, 0.0, 5.4)), (4, 5));
    assert_eq!(g.world_to_grid(Vec3::new(3.4, 0.0, 4.6)), (3, 5));
    let g2 = NavigationGraph::new(2.0, 12.0, 2.0, 12.0, 1.0);
    assert_eq!(g2.world_to_grid(Vec3::new(5.0, 0.0, 7.0)), (3, 5));
}

#[test]
fn index_is_row_major() {
    let g = SpanGrid::flat(0.0, 10.0, 0.0, 10.0, 1.0);
    assert_eq!(g.index(0, 0), 0);
    assert_eq!(g.index(1, 0), 1);
    assert_eq!(g.index(0, 1), 11);
    assert_eq!(g.index(3, 2), 25);
}

#[test]
fn span_refs_walks_every_span_with_its_cell() {
    let g = SpanGrid::flat(0.0, 2.0, 0.0, 1.0, 1.0);
    let refs: Vec<_> = g.span_refs().collect();
    assert_eq!(refs.len(), 6);
    assert_eq!((refs[4].gx, refs[4].gz, refs[4].index), (1, 1, 4));
}

fn span(y: f32) -> NavSpan {
    NavSpan { y, ..NavSpan::FLAT }
}

/// Two 16-column tiles side by side, one span a column.
fn two_tiles() -> SpanGrid {
    let mut g = SpanGrid::flat(0.0, 31.0, 0.0, 0.0, 1.0);
    g.tiles = TileGrid::new(Lattice::new(g.tiles.origin, g.width, g.height, 16));
    g.spans.clear();
    (0..32).for_each(|gx| g.set_column(gx, 0, &[span(gx as f32)]));
    g
}

#[test]
fn a_tile_that_outgrows_its_range_moves_and_leaves_its_neighbour_be() {
    let mut g = two_tiles();
    assert_eq!((g.tiles.count(), g.span_count(), g.tiles.dead), (2, 32, 0));
    g.set_column(3, 0, &[span(3.0), span(9.0)]);
    assert_eq!(
        g.tiles.tile((0, 0)).unwrap().base,
        32,
        "moved past the other tile"
    );
    assert_eq!(
        g.tiles.tile((1, 0)).unwrap().base,
        16,
        "the other kept its ids"
    );
    assert_eq!((g.span_count(), g.tiles.dead as usize), (33, 16));
    assert_eq!(g.spans_at(3, 0), &[span(3.0), span(9.0)]);
    g.set_column(3, 0, &[]);
    assert_eq!(
        g.tiles.tile((0, 0)).unwrap().base,
        32,
        "a shrink stays in place"
    );
    assert_eq!((g.span_count(), g.tiles.dead as usize), (31, 18));
    assert_eq!(g.spans_at(4, 0), &[span(4.0)]);
    assert!(g.spans_at(3, 0).is_empty());
}

#[test]
fn a_tile_emptied_is_dropped() {
    let mut g = two_tiles();
    (16..32).for_each(|gx| g.set_column(gx, 0, &[]));
    assert_eq!(g.tile_keys(), vec![(0, 0)]);
    assert_eq!(
        (g.spans.len(), g.tiles.dead),
        (16, 0),
        "truncated, nothing dead"
    );
}

#[test]
fn a_tile_side_is_a_whole_number_of_cells_from_16() {
    assert_eq!(tile_side(32.0, 0.25), 128);
    assert_eq!(tile_side(1.0, 0.25), 16, "Unity's floor");
    assert_eq!(tile_side(f32::NAN, 0.25), 128, "the default");
    assert_eq!(tile_side(-3.0, 1.0), 32);
    assert_eq!(tile_side(1e9, 0.25), MAX_TILE_SIDE, "Unity's ceiling");
}

#[test]
fn a_column_s_tile_is_its_floored_quotient_on_any_side() {
    for side in [16_i32, 100, 128] {
        let l = Lattice::new((-300, -7), 600, 600, side);
        for gx in 0..600_i32 {
            let (x, z) = (gx - 300, gx - 7);
            let key = (x.div_euclid(side), z.div_euclid(side));
            assert_eq!(l.key_of(gx, gx), key, "side {side}, column {x}, {z}");
            let place = z.rem_euclid(side) * side + x.rem_euclid(side);
            assert_eq!(l.local(gx, gx), place as usize);
        }
    }
}
