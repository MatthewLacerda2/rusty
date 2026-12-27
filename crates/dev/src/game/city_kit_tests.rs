//! The city's `buildings = nolan`: the committed kit's size budget, and a city built from it.
//! Generating a game opens its project, which moves the working directory, so those tests run
//! alone (`alone!`).

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use flate2::{write::GzEncoder, Compression};

use super::{find, games_dir, generate, Params};
use rusty_core::project::Access;

const RAW_BUDGET: usize = 16_000_000;
const PACKED_BUDGET: usize = 2_500_000;

#[test]
fn the_city_kit_keeps_its_size_budget() {
    let dir = games_dir().join("city/assets/models/kit");
    let (mut files, mut raw, mut packed) = (0, 0, 0);
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        assert_eq!(path.extension().unwrap(), "glb", "{}", path.display());
        let bytes = std::fs::read(&path).unwrap();
        let mut gzip = GzEncoder::new(Vec::new(), Compression::best());
        gzip.write_all(&bytes).unwrap();
        files += 1;
        raw += bytes.len();
        packed += gzip.finish().unwrap().len();
    }
    assert!(files > 0, "{} holds no kit", dir.display());
    assert!(
        raw <= RAW_BUDGET && packed <= PACKED_BUDGET,
        "the city kit is {raw} B raw and {packed} B compressed, over {RAW_BUDGET} and \
         {PACKED_BUDGET}: make smaller buildings (games/city/README.md)"
    );
}

/// Every scene file of a generated city, by name.
fn scenes(out: &Path, args: &[&str]) -> BTreeMap<String, Vec<u8>> {
    let game = find(&games_dir(), "city").unwrap();
    let params = Params::parse(args.iter().copied()).unwrap();
    generate(&game, out, &params).unwrap();
    std::fs::read_dir(out.join("assets/scenes"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file())
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read(&p).unwrap())
        })
        .collect()
}

#[test]
fn every_building_of_the_kit_is_solid() {
    rusty_test_support::alone!(|| {
        let out = rusty_test_support::temp::dir().join("city_solid");
        scenes(&out, &["buildings=nolan"]);
        let opened = rusty_core::project::open(&out, Access::Run).unwrap();
        // lint: allow(test-user-workspace) the project is the one this test generates, in its temp dir
        let run = crate::scenario::run(
            &out.join("scenarios/solid.lua"),
            &out.join("cache/test/solid"),
            "assets/scenes/city.scene",
            opened.settings.clone(),
            Default::default(),
        )
        .unwrap();
        assert!(
            run.passed,
            "{}",
            std::fs::read_to_string(&run.results_path).unwrap()
        );
    });
}

#[test]
fn a_city_of_the_kit_is_the_same_twice_and_streams() {
    rusty_test_support::alone!(|| {
        let out = rusty_test_support::temp::dir().join("city_nolan");
        let args = ["size=200", "objects=900", "pieces=64", "buildings=nolan"];
        let first = scenes(&out, &args);
        let base = String::from_utf8_lossy(&first["city.scene"]).into_owned();
        assert!(
            base.contains("assets/models/kit/brownstone_"),
            "no kit part"
        );
        assert!(first.contains_key("city.world.json"), "no manifest");
        let second = scenes(&out, &args);
        let differ: Vec<&String> = first
            .iter()
            .filter(|(name, bytes)| second.get(*name) != Some(bytes))
            .map(|(name, _)| name)
            .collect();
        assert!(
            first.len() == second.len() && differ.is_empty(),
            "{differ:?}"
        );
    });
}
