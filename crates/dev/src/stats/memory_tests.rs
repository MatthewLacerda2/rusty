use super::super::{record_render, RenderedFrame};
use rusty_core::frame_stats::{CardMemory, FrameStats, MemoryPart, VideoMemory, MEMORY_PARTS};

fn table(card: Option<CardMemory>, wanted: Option<u64>) -> VideoMemory {
    let textures = MemoryPart {
        name: "textures",
        held: 30,
        limit: Some(20),
        wanted,
    };
    let meshes = MemoryPart {
        name: "meshes",
        held: 12,
        ..Default::default()
    };
    let mut parts = [MemoryPart::default(); MEMORY_PARTS];
    (parts[0], parts[1]) = (textures, meshes);
    VideoMemory { card, parts }
}

fn says(memory: VideoMemory, claim: &str) -> bool {
    let mut stats = FrameStats::default();
    let frame = RenderedFrame {
        video_memory: Some(memory),
        ..Default::default()
    };
    record_render(&mut stats, &frame);
    let lua = mlua::Lua::new();
    let window = stats.window(60);
    [stats, window].iter().all(|stats| {
        let table = super::super::to_lua(&lua, stats).unwrap();
        lua.globals()
            .set("m", table.get::<mlua::Table>("video_memory").unwrap())
            .unwrap();
        lua.load(claim).eval::<bool>().unwrap()
    })
}

#[test]
fn the_table_reaches_lua_with_the_card_its_rows_and_what_is_left() {
    let card = CardMemory {
        total: 100,
        free: Some(40),
        used: Some(50),
    };
    assert!(says(
        table(Some(card), Some(35)),
        "return m.total == 100 and m.free == 40 and m.used == 50
            and m.parts.textures.held == 30 and m.parts.textures.limit == 20
            and m.parts.textures.wanted == 35 and m.parts.meshes.limit == nil
            and m.parts.other.held == 8"
    ));
}

#[test]
fn a_card_that_cannot_say_gives_nil_and_the_rows_all_the_same() {
    assert!(says(
        table(None, None),
        "return m.total == nil and m.free == nil and m.used == nil and m.parts.other == nil
            and m.parts.textures.held == 30 and m.parts.textures.wanted == nil"
    ));
}

#[test]
fn a_run_s_results_leave_the_card_out() {
    let mut stats = FrameStats::default();
    stats.video_memory = Some(table(None, None));
    assert!(stats.to_json(true).get("video_memory").is_some());
    assert!(stats.to_json(false).get("video_memory").is_none());
}

#[test]
fn gpu_a_script_that_asks_has_what_each_part_wants_from_the_next_frame_on() {
    let out = rusty_test_support::temp::dir().join("video_memory_asked");
    let mut h = crate::harness::Harness::new(&out, "");
    h.step(1);
    if h.render_frame().is_none() {
        return;
    }
    let ask = |h: &crate::harness::Harness| {
        let world = h.world.borrow();
        let atlas = "local a = Debug.Stats().video_memory.parts.lamp_atlas
            return a.limit == nil and 'no limit' or a.wanted == nil and 'unasked' or 'worked out'";
        world.script_manager().eval(atlas).unwrap()
    };
    assert_eq!(ask(&h), "unasked");
    h.render_frame().unwrap();
    assert_eq!(ask(&h), "worked out");
}
