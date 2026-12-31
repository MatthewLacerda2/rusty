//! An image's compressed copy ships, and a play-test on the export never re-makes it; an image
//! that does not decode ships uncompressed, never failing the export.

use super::{export, fixture, play, project, tree, CACHE};

#[test]
fn an_images_compressed_copy_ships_and_a_play_test_writes_none() {
    let game = project(&[], "");
    let textures = game.join("assets").join("textures");
    std::fs::create_dir_all(&textures).unwrap();
    std::fs::copy(fixture("textured_bricks.png"), textures.join("bricks.png")).unwrap();
    std::fs::write(textures.join("broken.png"), b"not a png").unwrap();
    let out = crate::temp::dir().join("out");
    let exported = export(&game, &out);
    assert!(exported.status.success(), "{exported:?}");
    let shipped = tree(&out);
    let cached = format!("{CACHE}/assets/textures/bricks.png.bctex");
    assert!(shipped.contains_key(&cached), "{:?}", shipped.keys());
    assert!(
        shipped.contains_key("assets/textures/broken.png"),
        "as it is"
    );
    // `play` is the headless play-test, which seeds as the editor does, not the read-only player.
    let (ran, _) = play(&out, &[]);
    assert!(ran.status.success());
    let after = tree(&out);
    let compressed = |t: &std::collections::BTreeMap<String, Vec<u8>>| -> Vec<(String, Vec<u8>)> {
        let copies = t.iter().filter(|(k, _)| k.ends_with(".bctex"));
        copies.map(|(k, b)| (k.clone(), b.clone())).collect()
    };
    // More than `bricks.png`: the export seeds the starter content, an image among it.
    assert!(
        compressed(&shipped).len() > 1,
        "the seeded image ships compressed"
    );
    assert_eq!(
        compressed(&after),
        compressed(&shipped),
        "the player compressed nothing"
    );
}
