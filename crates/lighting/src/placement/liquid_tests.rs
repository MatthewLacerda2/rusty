fn two_storeys() -> rusty_scene::lighting::floor::FloorGrid {
    let open = Some(rusty_scene::lighting::floor::FloorCell {
        floor: 0.0,
        ceiling: f32::INFINITY,
    });
    rusty_scene::lighting::floor::FloorGrid {
        origin: glam::Vec2::ZERO,
        cell: 1.0,
        width: 2,
        depth: 1,
        cells: vec![open, open],
        upper: vec![(0, 8.5)],
        inset: 0.0,
    }
}

fn water(surface: f32) -> super::Liquid {
    super::Liquid {
        min: glam::Vec2::splat(-0.5),
        max: glam::Vec2::new(1.5, 0.5),
        surface,
    }
}

#[test]
fn a_rooftop_pool_drops_only_the_floor_under_it() {
    let mut plan = two_storeys();
    super::liquid::drown(&mut plan, &[water(9.0)]);
    assert!(plan.upper.is_empty(), "the pool's bottom goes");
    assert!(plan.cells[0].is_some(), "the ground storey stays");
    assert!(
        plan.cells[1].is_none(),
        "the cell with no storey: its ground is the bottom"
    );
}

#[test]
fn a_puddle_drops_no_floor() {
    let mut plan = two_storeys();
    super::liquid::drown(&mut plan, &[water(0.01)]);
    assert_eq!(plan, two_storeys());
}
