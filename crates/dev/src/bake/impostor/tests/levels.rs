use super::*;
use crate::bake::impostor::{level::Plan, subject::Subject};
use rusty_components::{LodGroupComponent, LodLevel};

fn grouped(scene: &mut Scene, heights: &[f32]) -> u32 {
    let root = tree(scene);
    let parts: Vec<u32> = scene.world.children(root).to_vec();
    let level = |(i, &screen_height): (usize, &f32)| LodLevel {
        screen_height,
        renderers: vec![parts[i.min(1)]],
        ..Default::default()
    };
    let group = LodGroupComponent {
        levels: heights.iter().enumerate().map(level).collect(),
        ..Default::default()
    };
    scene.world.set_lod_group(root, Some(group));
    root
}

/// The levels' heights once a picture is the last.
fn planned(heights: &[f32], height: Option<f32>) -> Result<Vec<f32>, String> {
    let mut scene = dark();
    let root = grouped(&mut scene, heights);
    let subject = Subject::of(&scene, root)?;
    assert_eq!(subject.drawn.len(), 1, "the finest level's mesh alone");
    let picture = scene.add_entity("Picture".into());
    Plan::of(&scene, root, &subject, height)?.apply(&mut scene, picture)?;
    assert_eq!(scene.world.parent_id(picture), Some(root));
    let group = scene.world.lod_group(root).unwrap();
    Ok(group.levels.iter().map(|l| l.screen_height).collect())
}

#[test]
fn the_picture_takes_over_where_the_last_level_ended() {
    let of = |heights: &[f32], height| planned(heights, height).unwrap();
    assert_eq!(of(&[0.5, 0.05], None), [0.5, 0.05, 0.0]);
    assert_eq!(of(&[0.5, 0.0], None), [0.5, DEFAULT_HEIGHT, 0.0]);
    assert_eq!(
        of(&[0.1, 0.0], None),
        [0.1, 0.05, 0.0],
        "under its neighbour"
    );
    assert_eq!(of(&[0.5, 0.05], Some(0.2)), [0.5, 0.2, 0.0]);
    assert!(planned(&[0.5, 0.05], Some(0.6))
        .unwrap_err()
        .contains("0.5"));
}

#[test]
fn what_has_no_picture_is_refused_and_nothing_changes() {
    let mut scene = dark();
    let empty = scene.add_entity("Empty".into());
    let whole = tree(&mut scene);
    let hidden = tree(&mut scene);
    scene.world.set_active(hidden, false);
    let before = scene.entity_count();
    let named = Named::new("refused");
    for (id, name, why) in [
        (empty, named.0.as_str(), "no mesh"),
        (hidden, &named.0, "no mesh"),
        (9999, &named.0, "no entity"),
        (whole, "", "name"),
        (whole, "../oak", "name"),
        (whole, "oak.tree", "name"),
    ] {
        let refused = bake_impostor(&mut scene, id, name, &Default::default()).unwrap_err();
        assert!(refused.contains(why), "{name:?}: {refused}");
    }
    scene.set_playing(true);
    let refused = bake_impostor(&mut scene, whole, &named.0, &Default::default());
    assert!(refused.unwrap_err().contains("Stop"));
    assert_eq!(scene.entity_count(), before);
    assert!(!scene.world.has_lod_group(whole));
    assert!(!Path::new(&named.files()[0]).exists());
}

#[test]
fn an_object_that_is_flat_or_one_sided_still_has_a_frame() {
    for (radius, bottom, top) in [(1.0, 0.0, 0.0), (0.0, -1.0, 4.0), (0.05, 0.0, 30.0)] {
        let frame = Frame::around(radius, bottom, top, 1024);
        assert!(frame.radius > radius && frame.bottom < bottom && frame.top > top);
        let (width, height) = frame.shot_size(1024);
        assert!((1..=2048).contains(&width) && (1..=2048).contains(&height));
    }
}
